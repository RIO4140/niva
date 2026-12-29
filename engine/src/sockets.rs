//! Sockets for the `شبكة` native module (catalog task 13, from
//! `net/`): TCP/UDP sockets under the same network gate as
//! `اجلب`. One implementation, shared by both engines
//! (interpreter + VM) through the stdlib native functions —
//! never implemented twice.
//!
//! Permission design (written before the code — see
//! `CATALOG-05-SOCKETS.md` §1): the gate is `اجلب`'s own gate
//! (`network_allowed`, off by default, `--اسمح-بالشبكة`); every
//! host is resolved once and checked with the same `ip_class`
//! rule as the fetch (§7) — a loopback / private / link-local /
//! multicast / unspecified address is refused with `اجلب`'s own
//! wording unless the host was explicitly allowed with
//! `--مضيف-محلي`; the timeout is the same 30 seconds and a
//! single read is one 64 KiB chunk (a stream read, not a
//! whole-body fetch); listeners bind 127.0.0.1 by default and
//! 0.0.0.0 only with an explicit host, exactly like `اخدم`.
//! Handles only, never a raw socket: `اتصل` / `مقبس` /
//! `استمع` return a numeric handle, and every other call takes
//! the handle only; at most 64 live sockets (the same cap as
//! the server's simultaneous connections); `أغلق` consumes the
//! handle. WASM refuses every socket call with the flat
//! builtins' own message. `شبكة.نزّل` is NOT here (task 22).

use crate::error::{RioError, RioResult};
use crate::network;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// One read is one stream chunk: 64 KiB. A peer that sends
/// more is read again — sockets are streams, not whole bodies.
pub const MAX_RECV_BYTES: usize = 64 * 1024;

/// At most 64 live sockets (the same cap as the server's
/// simultaneous connections): a loop that opens sockets
/// without closing them cannot exhaust the process's file
/// descriptors.
pub const MAX_LIVE_SOCKETS: usize = 64;

/// How long `اقبل` waits for a client, and the read/write
/// timeout on every connected stream: the same 30 seconds as
/// the fetch (§9).
const TIMEOUT: Duration = Duration::from_secs(network::TIMEOUT_SECS);

/// How often the accept poll loop wakes up while waiting.
const ACCEPT_POLL: Duration = Duration::from_millis(50);

/// The WASM refusal: the flat builtins' own message.
#[cfg(target_arch = "wasm32")]
const WASM_REFUSAL: &str = "هذه الدالة غير مدعومة في متصفح الويب";

/// A live socket. TCP starts unconnected (`مقبس("tcp")`)
/// until `اتصل` connects it; a listener never sends or
/// receives — `اقبل` makes a connected socket from it.
enum SocketEntry {
    TcpUnconnected,
    TcpConnected(TcpStream),
    Listener(TcpListener),
    Udp(UdpSocket),
}

/// Live sockets: handle -> entry. One table for the whole OS
/// process, shared by both engines (a Niva program is one OS
/// process, so it has one socket table).
static REGISTRY: LazyLock<Mutex<HashMap<u64, SocketEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Live TLS sockets (اتصل_مشفر): kept apart from the plain
/// registry because StreamOwned cannot be cloned — send/recv
/// take the entry out, do blocking I/O, and put it back.
#[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
static TLS_REGISTRY: LazyLock<Mutex<HashMap<u64, rustls::StreamOwned<rustls::ClientConnection, std::net::TcpStream>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[cfg(not(target_arch = "wasm32"))]
enum WsStream {
    Plain(TcpStream),
    #[cfg(feature = "https")]
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

#[cfg(not(target_arch = "wasm32"))]
impl WsStream {
    fn arm(&self) {
        match self {
            WsStream::Plain(stream) => arm_timeouts(stream),
            #[cfg(feature = "https")]
            WsStream::Tls(stream) => arm_timeouts(stream.get_ref()),
        }
    }

    fn local_port(&self) -> std::io::Result<u16> {
        match self {
            WsStream::Plain(stream) => stream.local_addr().map(|addr| addr.port()),
            #[cfg(feature = "https")]
            WsStream::Tls(stream) => stream.get_ref().local_addr().map(|addr| addr.port()),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Read for WsStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            WsStream::Plain(stream) => stream.read(buf),
            #[cfg(feature = "https")]
            WsStream::Tls(stream) => stream.read(buf),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Write for WsStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            WsStream::Plain(stream) => stream.write(buf),
            #[cfg(feature = "https")]
            WsStream::Tls(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            WsStream::Plain(stream) => stream.flush(),
            #[cfg(feature = "https")]
            WsStream::Tls(stream) => stream.flush(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct WsEntry {
    stream: WsStream,
    buf: Vec<u8>,
    frag_opcode: Option<u8>,
    frag: Vec<u8>,
    closed: bool,
}

#[cfg(not(target_arch = "wasm32"))]
static WS_REGISTRY: LazyLock<Mutex<HashMap<u64, WsEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));


/// Socket handles start at 1 and never repeat in one run.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Test-only serialization for the process-wide registry:
/// cargo runs tests in parallel threads, and the registry is
/// a single static. Every test that touches it locks this
/// first (same pattern as MEM_TEST_LOCK in memory.rs).
#[cfg(test)]
pub(crate) static SOCK_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Lock the test serialization lock, recovering from
/// poisoning: if an earlier test panicked while holding it,
/// the next test must still run and report its OWN result
/// instead of failing with PoisonError (CI 2026-11-06: one
/// macOS panic cascaded into four PoisonErrors that hid
/// every other test's verdict).
#[cfg(test)]
fn sock_test_lock() -> std::sync::MutexGuard<'static, ()> {
    SOCK_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Test-only: drop every live socket and reset nothing else.
/// The caller must hold SOCK_TEST_LOCK (via sock_test_lock),
/// so no other sockets test can hold a handle at the time.
#[cfg(test)]
pub(crate) fn test_clear() {
    if let Ok(mut reg) = REGISTRY.lock() {
        reg.clear();
    }
    #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
    if let Ok(mut reg) = TLS_REGISTRY.lock() {
        reg.clear();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(mut reg) = WS_REGISTRY.lock() {
        reg.clear();
    }
}

/// A port must be 1..=65535 — except for a bind (`استمع` /
/// `اربط`), where 0 asks the OS for a free port. The error
/// carries the caller's own display name (same wording style
/// as `اخدم`'s).
fn check_port(
    port: i64,
    display: &str,
    allow_zero: bool,
    line: usize,
    col: usize,
) -> RioResult<u16> {
    let low = if allow_zero { 0 } else { 1 };
    if !(low..=65535).contains(&port) {
        return Err(RioError::runtime(
            format!(
                "الدالة {} تتوقع منفذا بين {} و 65535",
                display, low
            ),
            line,
            col,
        ));
    }
    Ok(port as u16)
}

/// Insert a new entry, enforcing the live-socket cap.
fn insert_entry(entry: SocketEntry, line: usize, col: usize) -> RioResult<u64> {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    match REGISTRY.lock() {
        Ok(mut reg) => {
            #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
            let mut total = reg.len();
            #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
            {
                total += TLS_REGISTRY.lock().map(|r| r.len()).unwrap_or(0);
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                total += WS_REGISTRY.lock().map(|r| r.len()).unwrap_or(0);
            }
            if total >= MAX_LIVE_SOCKETS {
                return Err(RioError::runtime(
                    "تجاوز عدد المقابس الحية الحد (٦٤) — أغلق بعض المقابس",
                    line,
                    col,
                ));
            }
            reg.insert(id, entry);
        }
        Err(_) => {
            return Err(RioError::runtime(
                "تعذّر تسجيل المقبس الجديد",
                line,
                col,
            ));
        }
    }
    Ok(id)
}

/// Take a live entry out of the registry, or an Arabic error
/// if the handle is unknown (already closed, or never was).
fn take_entry(id: u64, line: usize, col: usize) -> RioResult<SocketEntry> {
    match REGISTRY.lock() {
        Ok(mut reg) => reg.remove(&id).ok_or_else(|| {
            RioError::runtime(format!("مقبس غير معروف: {}", id), line, col)
        }),
        Err(_) => Err(RioError::runtime(
            format!("مقبس غير معروف: {}", id),
            line,
            col,
        )),
    }
}

/// Put an entry back under its handle (used by `اقبل`: the
/// listener leaves the table while it waits, and returns to
/// it — under the same handle — whether a client arrived or
/// the wait timed out).
fn put_back_entry(id: u64, entry: SocketEntry) {
    if let Ok(mut reg) = REGISTRY.lock() {
        reg.insert(id, entry);
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
fn tls_take(id: u64) -> Option<rustls::StreamOwned<rustls::ClientConnection, std::net::TcpStream>> {
    TLS_REGISTRY.lock().ok()?.remove(&id)
}

#[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
fn tls_put_back(id: u64, stream: rustls::StreamOwned<rustls::ClientConnection, std::net::TcpStream>) {
    if let Ok(mut reg) = TLS_REGISTRY.lock() {
        reg.insert(id, stream);
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
fn tls_insert(stream: rustls::StreamOwned<rustls::ClientConnection, std::net::TcpStream>, line: usize, col: usize) -> RioResult<u64> {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let plain = REGISTRY.lock().map(|r| r.len()).unwrap_or(0);
    let ws = WS_REGISTRY.lock().map(|r| r.len()).unwrap_or(0);
    match TLS_REGISTRY.lock() {
        Ok(mut reg) => {
            if plain + ws + reg.len() >= MAX_LIVE_SOCKETS {
                return Err(RioError::runtime(
                    "تجاوز عدد المقابس الحية الحد (٦٤) — أغلق بعض المقابس",
                    line,
                    col,
                ));
            }
            reg.insert(id, stream);
        }
        Err(_) => {
            return Err(RioError::runtime(
                "تعذّر تسجيل المقبس الجديد",
                line,
                col,
            ));
        }
    }
    Ok(id)
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_take(id: u64) -> Option<WsEntry> {
    WS_REGISTRY.lock().ok()?.remove(&id)
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_put_back(id: u64, entry: WsEntry) {
    if let Ok(mut reg) = WS_REGISTRY.lock() {
        reg.insert(id, entry);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_insert(entry: WsEntry, line: usize, col: usize) -> RioResult<u64> {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let plain = REGISTRY.lock().map(|r| r.len()).unwrap_or(0);
    #[cfg(feature = "https")]
    let tls = TLS_REGISTRY.lock().map(|r| r.len()).unwrap_or(0);
    #[cfg(not(feature = "https"))]
    let tls = 0usize;
    match WS_REGISTRY.lock() {
        Ok(mut reg) => {
            if plain + tls + reg.len() >= MAX_LIVE_SOCKETS {
                return Err(RioError::runtime(
                    "تجاوز عدد المقابس الحية الحد (٦٤) — أغلق بعض المقابس",
                    line,
                    col,
                ));
            }
            reg.insert(id, entry);
        }
        Err(_) => {
            return Err(RioError::runtime(
                "تعذّر تسجيل المقبس الجديد",
                line,
                col,
            ));
        }
    }
    Ok(id)
}

/// A cloned TCP stream for I/O without holding the registry
/// lock while the call blocks (the clone shares the same
/// connection, timeouts included). Also used by the async
/// module (task 19), whose workers own the clone. Native
/// only: no caller exists on WASM, so it is compiled out
/// there (no dead-code warning).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn clone_tcp(id: u64, line: usize, col: usize) -> RioResult<TcpStream> {
    if WS_REGISTRY.lock().map(|reg| reg.contains_key(&id)).unwrap_or(false) {
        return Err(RioError::runtime(
            "مقبس websocket لا يستخدم غير_متزامن — استخدم أرسل واستقبل",
            line,
            col,
        ));
    }
    let cloned = match REGISTRY.lock() {
        Ok(reg) => match reg.get(&id) {
            Some(SocketEntry::TcpConnected(s)) => s.try_clone().ok(),
            Some(SocketEntry::TcpUnconnected) => {
                return Err(RioError::runtime(
                    "المقبس غير متصل — اتصل أولا",
                    line,
                    col,
                ))
            }
            Some(SocketEntry::Listener(_)) => {
                return Err(RioError::runtime(
                    "المستمع لا يرسل ولا يستقبل — اقبل اتصالا أولا",
                    line,
                    col,
                ))
            }
            Some(SocketEntry::Udp(_)) => {
                return Err(RioError::runtime(
                    "مقبس UDP لا يستخدم أرسل واستقبل — استخدم أرسل_إلى واستقبل_من",
                    line,
                    col,
                ))
            }
            None => {
                return Err(RioError::runtime(
                    format!("مقبس غير معروف: {}", id),
                    line,
                    col,
                ))
            }
        },
        Err(_) => {
            return Err(RioError::runtime(
                format!("مقبس غير معروف: {}", id),
                line,
                col,
            ))
        }
    };
    cloned.ok_or_else(|| {
        RioError::runtime("تعذّر نسخ المقبس للقراءة أو الكتابة", line, col)
    })
}

/// A cloned UDP socket for I/O without holding the registry
/// lock while the call blocks.
fn clone_udp(id: u64, line: usize, col: usize) -> RioResult<UdpSocket> {
    let cloned = match REGISTRY.lock() {
        Ok(reg) => match reg.get(&id) {
            Some(SocketEntry::Udp(s)) => s.try_clone().ok(),
            Some(SocketEntry::TcpConnected(_)) | Some(SocketEntry::TcpUnconnected) => {
                return Err(RioError::runtime(
                    "مقبس TCP لا يستخدم أرسل_إلى واستقبل_من — استخدم أرسل واستقبل",
                    line,
                    col,
                ))
            }
            Some(SocketEntry::Listener(_)) => {
                return Err(RioError::runtime(
                    "المستمع لا يرسل ولا يستقبل — اقبل اتصالا أولا",
                    line,
                    col,
                ))
            }
            None => {
                return Err(RioError::runtime(
                    format!("مقبس غير معروف: {}", id),
                    line,
                    col,
                ))
            }
        },
        Err(_) => {
            return Err(RioError::runtime(
                format!("مقبس غير معروف: {}", id),
                line,
                col,
            ))
        }
    };
    cloned.ok_or_else(|| {
        RioError::runtime("تعذّر نسخ المقبس للقراءة أو الكتابة", line, col)
    })
}

/// Arm the 30-second read/write timeouts on a connected
/// stream (same timeout as the fetch).
fn arm_timeouts(stream: &TcpStream) {
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
}

/// Translate a connect failure the way the fetch does:
/// timeout first, then the plain refusal — no English OS
/// text ever reaches the user.
fn connect_error(host: &str, e: &std::io::Error, line: usize, col: usize) -> RioError {
    if e.kind() == std::io::ErrorKind::TimedOut {
        RioError::runtime("انتهت مهلة الاتصال (30 ثانية)", line, col)
    } else {
        RioError::runtime(format!("تعذر الاتصال بالمضيف {}", host), line, col)
    }
}

/// Translate a bind failure the way the server does:
/// permission first, then address-in-use, then generic.
fn bind_error_message(what: &str, host: &str, port: u16, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => format!(
            "تعذر ربط {} على {}:{} — المنفذ يحتاج صلاحيات مرتفعة",
            what, host, port
        ),
        std::io::ErrorKind::AddrInUse => {
            format!("تعذر ربط {} على {}:{} — المنفذ مستخدم بالفعل", what, host, port)
        }
        _ => format!("تعذر ربط {} على {}:{}", what, host, port),
    }
}

/// Create a socket: `شبكة.مقبس("tcp")` or `شبكة.مقبس("udp")`
/// — returns the socket handle. A TCP socket starts
/// unconnected (connect it with `اتصل`); a UDP socket is
/// bound at once to an ephemeral loopback port, so
/// `أرسل_إلى` works immediately and `اربط` rebinds it to a
/// chosen port. The kind strings are protocol identifiers,
/// like the `http` in a URL.
pub fn create_socket(kind: &str, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = kind;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        create_socket_native(kind, line, col)
    }
}

fn create_socket_native(kind: &str, line: usize, col: usize) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    match kind {
        "tcp" => insert_entry(SocketEntry::TcpUnconnected, line, col),
        "udp" => {
            let sock = UdpSocket::bind("127.0.0.1:0").map_err(|e| {
                RioError::runtime(
                    bind_error_message("المقبس", "127.0.0.1", 0, &e),
                    line,
                    col,
                )
            })?;
            let _ = sock.set_read_timeout(Some(TIMEOUT));
            let _ = sock.set_write_timeout(Some(TIMEOUT));
            insert_entry(SocketEntry::Udp(sock), line, col)
        }
        _ => Err(RioError::runtime(
            "نوع المقبس يجب أن يكون tcp أو udp",
            line,
            col,
        )),
    }
}

/// Open a TCP connection: `شبكة.اتصل(مضيف، منفذ)` —
/// creates and connects a socket, returns its handle.
pub fn connect_new(host: &str, port: i64, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (host, port);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        connect_new_native(host, port, line, col)
    }
}

fn connect_new_native(host: &str, port: i64, line: usize, col: usize) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    let port = check_port(port, "شبكة.اتصل", false, line, col)?;
    let addr = network::resolve_checked(host, port, line, col)?;
    let stream = TcpStream::connect_timeout(&addr, TIMEOUT)
        .map_err(|e| connect_error(host, &e, line, col))?;
    arm_timeouts(&stream);
    insert_entry(SocketEntry::TcpConnected(stream), line, col)
}

/// Connect a UDP socket: `شبكة.اتصل_udp(مضيف، منفذ)` — creates
/// a connected UDP socket (loopback bind) and returns its handle.
/// `أرسل` works on it directly; `أرسل_إلى`/`استقبل_من` stay for
/// unconnected UDP sockets.
pub fn connect_udp_new(host: &str, port: i64, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (host, port);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        network::require_network_allowed(line, col)?;
        let port = check_port(port, "شبكة.اتصل_udp", false, line, col)?;
        let addr = network::resolve_checked(host, port, line, col)?;
        let sock = std::net::UdpSocket::bind("127.0.0.1:0").map_err(|e| {
            RioError::runtime(bind_error_message("المقبس", "127.0.0.1", 0, &e), line, col)
        })?;
        sock.connect(addr).map_err(|_| {
            RioError::runtime(format!("تعذر الاتصال بالمضيف {}", host), line, col)
        })?;
        let _ = sock.set_read_timeout(Some(TIMEOUT));
        let _ = sock.set_write_timeout(Some(TIMEOUT));
        insert_entry(SocketEntry::Udp(sock), line, col)
    }
}

/// Listen on UDP: `شبكة.استمع_udp(منفذ)` — binds a UDP socket
/// to 127.0.0.1:port and returns its handle for `استقبل_من`.
pub fn listen_udp_new(port: i64, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = port;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        network::require_network_allowed(line, col)?;
        let port = check_port(port, "شبكة.استمع_udp", true, line, col)?;
        let sock = std::net::UdpSocket::bind(("127.0.0.1", port)).map_err(|e| {
            RioError::runtime(bind_error_message("المقبس", "127.0.0.1", port, &e), line, col)
        })?;
        let _ = sock.set_read_timeout(Some(TIMEOUT));
        let _ = sock.set_write_timeout(Some(TIMEOUT));
        insert_entry(SocketEntry::Udp(sock), line, col)
    }
}

/// Connect through an HTTP proxy: `شبكة.اتصل_عبر_وكيل(مضيف،
/// منفذ، وكيل)` — وكيل بصيغة «مضيف:منفذ»؛ يرسل CONNECT
/// ويرجع معرف المقبس المتصل عند 200، وإلا خطأ عربي.
pub fn connect_via_proxy(
    host: &str,
    port: i64,
    proxy: &str,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (host, port, proxy);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::{Read, Write};
        network::require_network_allowed(line, col)?;
        let port = check_port(port, "شبكة.اتصل_عبر_وكيل", false, line, col)?;
        let (phost, pport) = match proxy.rsplit_once(':') {
            Some((h, p)) if !h.is_empty() => {
                let pn: i64 = p.parse().map_err(|_| {
                    RioError::runtime(format!("عنوان الوكيل غير صالح: {}", proxy), line, col)
                })?;
                (h.to_string(), pn)
            }
            _ => {
                return Err(RioError::runtime(
                    format!("عنوان الوكيل غير صالح: {}", proxy),
                    line,
                    col,
                ));
            }
        };
        let pport = check_port(pport, "شبكة.اتصل_عبر_وكيل", false, line, col)?;
        let paddr = network::resolve_checked(&phost, pport, line, col)?;
        let mut stream = std::net::TcpStream::connect_timeout(&paddr, TIMEOUT)
            .map_err(|e| connect_error(&phost, &e, line, col))?;
        arm_timeouts(&stream);
        let req = format!(
            "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\n\r\n",
            host, port, host, port
        );
        stream.write_all(req.as_bytes()).map_err(|_| {
            RioError::runtime(format!("تعذر الاتصال بالوكيل {}", phost), line, col)
        })?;
        let mut buf = [0u8; 4096];
        let mut got: Vec<u8> = Vec::new();
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    got.extend_from_slice(&buf[..n]);
                    if got.windows(4).any(|w| w == b"\r\n\r\n") || got.len() >= 4096 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let head = String::from_utf8_lossy(&got).into_owned();
        let code = head
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse::<u32>().ok())
            .unwrap_or(0);
        if code != 200 {
            return Err(RioError::runtime(
                format!("رفض الوكيل الاتصال: {}", code),
                line,
                col,
            ));
        }
        insert_entry(SocketEntry::TcpConnected(stream), line, col)
    }
}

/// Connect an existing socket: `شبكة.اتصل(معرف، مضيف،
/// منفذ)` — connects a socket made by `مقبس("tcp")` and
/// returns the same handle. An already-connected socket, a
/// listener, or a UDP socket is an Arabic error.
pub fn connect_existing(
    id: u64,
    host: &str,
    port: i64,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (id, host, port);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        connect_existing_native(id, host, port, line, col)
    }
}

fn connect_existing_native(
    id: u64,
    host: &str,
    port: i64,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    // The socket must exist and be an unconnected TCP socket
    // before any address is resolved: an unknown handle is
    // reported as such, not as a connection failure.
    let is_unconnected = match REGISTRY.lock() {
        Ok(reg) => match reg.get(&id) {
            Some(SocketEntry::TcpUnconnected) => true,
            Some(SocketEntry::TcpConnected(_)) => {
                return Err(RioError::runtime(
                    "المقبس متصل بالفعل",
                    line,
                    col,
                ))
            }
            Some(SocketEntry::Listener(_)) => {
                return Err(RioError::runtime(
                    "المستمع لا يتصل — اقبل اتصالا أولا",
                    line,
                    col,
                ))
            }
            Some(SocketEntry::Udp(_)) => {
                return Err(RioError::runtime(
                    "مقبس UDP لا يتصل — استخدم أرسل_إلى",
                    line,
                    col,
                ))
            }
            None => {
                return Err(RioError::runtime(
                    format!("مقبس غير معروف: {}", id),
                    line,
                    col,
                ))
            }
        },
        Err(_) => {
            return Err(RioError::runtime(
                format!("مقبس غير معروف: {}", id),
                line,
                col,
            ))
        }
    };
    debug_assert!(is_unconnected);
    let port = check_port(port, "شبكة.اتصل", false, line, col)?;
    let addr = network::resolve_checked(host, port, line, col)?;
    let stream = TcpStream::connect_timeout(&addr, TIMEOUT)
        .map_err(|e| connect_error(host, &e, line, col))?;
    arm_timeouts(&stream);
    if let Ok(mut reg) = REGISTRY.lock() {
        reg.insert(id, SocketEntry::TcpConnected(stream));
    }
    Ok(id)
}


/// TLS connect: `شبكة.اتصل_مشفر(مضيف، منفذ)` — returns a
/// handle in the TLS registry; send/recv work on it through
/// the same names. The handshake happens lazily on first I/O.
pub fn connect_tls(host: &str, port: i64, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (host, port);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(all(not(target_arch = "wasm32"), not(feature = "https")))]
    {
        let _ = (host, port);
        Err(RioError::runtime("اتصل_مشفر غير مدعوم في هذا البناء", line, col))
    }
    #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
    {
        connect_tls_native(host, port, line, col)
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
fn connect_tls_native(host: &str, port: i64, line: usize, col: usize) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    let port = check_port(port, "شبكة.اتصل_مشفر", false, line, col)?;
    let addr = network::resolve_checked(host, port, line, col)?;
    let stream = TcpStream::connect_timeout(&addr, TIMEOUT)
        .map_err(|e| connect_error(host, &e, line, col))?;
    arm_timeouts(&stream);
    let deadline = std::time::Instant::now() + TIMEOUT;
    let tls = network::tls_wrap_stream(stream, host, deadline, line, col)?;
    tls_insert(tls, line, col)
}

/// TCP connect with a caller timeout: `شبكة.اتصل_بمهلة(مضيف، منفذ، ثوان)`.
pub fn connect_timeout_new(host: &str, port: i64, secs: i64, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (host, port, secs);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        network::require_network_allowed(line, col)?;
        let port = check_port(port, "شبكة.اتصل_بمهلة", false, line, col)?;
        let addr = network::resolve_checked(host, port, line, col)?;
        let dur = std::time::Duration::from_secs(secs as u64);
        let stream = TcpStream::connect_timeout(&addr, dur)
            .map_err(|e| connect_error(host, &e, line, col))?;
        arm_timeouts(&stream);
        insert_entry(SocketEntry::TcpConnected(stream), line, col)
    }
}

/// Listen for TCP connections: `شبكة.استمع(منفذ)` binds
/// 127.0.0.1; `شبكة.استمع(منفذ، مضيف)` binds the given
/// host, which must be 127.0.0.1 or 0.0.0.0 (the server's
/// own rule). Port 0 asks the OS for a free port — read it
/// back with `المنفذ`. Returns the listener handle.
pub fn listen(
    port: i64,
    host: Option<&str>,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (port, host);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        listen_native(port, host, line, col)
    }
}

fn listen_native(
    port: i64,
    host: Option<&str>,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    let port = check_port(port, "شبكة.استمع", true, line, col)?;
    let host = match host {
        None => "127.0.0.1",
        Some(h) if h == "127.0.0.1" || h == "0.0.0.0" => h,
        Some(_) => {
            return Err(RioError::runtime(
                "الخادم يربط محليا فقط: المضيف 127.0.0.1 أو 0.0.0.0",
                line,
                col,
            ))
        }
    };
    let listener = TcpListener::bind((host, port)).map_err(|e| {
        RioError::runtime(
            bind_error_message("المستمع", host, port, &e),
            line,
            col,
        )
    })?;
    insert_entry(SocketEntry::Listener(listener), line, col)
}

/// Accept one client: `شبكة.اقبل(معرف_مستمع)` — waits up
/// to 30 seconds for a client, then returns the new
/// connected socket's handle. The listener stays live under
/// its own handle either way.
pub fn accept(id: u64, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = id;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        accept_native(id, line, col)
    }
}

fn accept_native(id: u64, line: usize, col: usize) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    let entry = take_entry(id, line, col)?;
    let listener = match entry {
        SocketEntry::Listener(l) => l,
        SocketEntry::TcpConnected(_) | SocketEntry::TcpUnconnected => {
            put_back_entry(id, entry);
            return Err(RioError::runtime(
                "اقبل يعمل على مستمع فقط — استخدم استمع أولا",
                line,
                col,
            ));
        }
        SocketEntry::Udp(_) => {
            put_back_entry(id, entry);
            return Err(RioError::runtime(
                "اقبل يعمل على مستمع TCP فقط — مقبس UDP لا يقبل اتصالات",
                line,
                col,
            ));
        }
    };
    // Non-blocking poll with a 30-second deadline: a plain
    // blocking accept would hang the program with no way
    // back when no client ever arrives.
    let _ = listener.set_nonblocking(true);
    let deadline = Instant::now() + TIMEOUT;
    let outcome: RioResult<TcpStream> = loop {
        match listener.accept() {
            Ok((stream, _)) => break Ok(stream),
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    break Err(RioError::runtime(
                        "انتهت مهلة القبول (30 ثانية) — لم يصل أي عميل",
                        line,
                        col,
                    ));
                }
                std::thread::sleep(ACCEPT_POLL);
            }
            Err(_) => {
                break Err(RioError::runtime(
                    "تعذر قبول الاتصال",
                    line,
                    col,
                ))
            }
        }
    };
    let _ = listener.set_nonblocking(false);
    put_back_entry(id, SocketEntry::Listener(listener));
    let stream = outcome?;
    arm_timeouts(&stream);
    insert_entry(SocketEntry::TcpConnected(stream), line, col)
}

/// Bind a UDP socket: `شبكة.اربط(معرف، منفذ)` — binds the
/// socket to 127.0.0.1 on the given port (a UDP server's
/// fixed port). A UDP socket made by `مقبس("udp")` already
/// has an ephemeral port; rebinding replaces it.
pub fn bind_udp(id: u64, port: i64, line: usize, col: usize) -> RioResult<()> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (id, port);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        bind_udp_native(id, port, line, col)
    }
}

fn bind_udp_native(id: u64, port: i64, line: usize, col: usize) -> RioResult<()> {
    network::require_network_allowed(line, col)?;
    let port = check_port(port, "شبكة.اربط", true, line, col)?;
    let is_udp = match REGISTRY.lock() {
        Ok(reg) => match reg.get(&id) {
            Some(SocketEntry::Udp(_)) => true,
            Some(_) => {
                return Err(RioError::runtime(
                    "اربط يعمل على مقبس UDP فقط",
                    line,
                    col,
                ))
            }
            None => {
                return Err(RioError::runtime(
                    format!("مقبس غير معروف: {}", id),
                    line,
                    col,
                ))
            }
        },
        Err(_) => {
            return Err(RioError::runtime(
                format!("مقبس غير معروف: {}", id),
                line,
                col,
            ))
        }
    };
    debug_assert!(is_udp);
    let sock = UdpSocket::bind(("127.0.0.1", port)).map_err(|e| {
        RioError::runtime(
            bind_error_message("المقبس", "127.0.0.1", port, &e),
            line,
            col,
        )
    })?;
    let _ = sock.set_read_timeout(Some(TIMEOUT));
    let _ = sock.set_write_timeout(Some(TIMEOUT));
    if let Ok(mut reg) = REGISTRY.lock() {
        reg.insert(id, SocketEntry::Udp(sock));
    }
    Ok(())
}

/// Send text on a connected TCP socket: `شبكة.أرسل(معرف،
/// نص)` — returns the bytes sent.
pub fn send(id: u64, text: &str, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (id, text);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        send_native(id, text, line, col)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn send_native(id: u64, text: &str, line: usize, col: usize) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    if let Some(mut entry) = ws_take(id) {
        let result = ws_send_entry(&mut entry, text, line, col);
        ws_put_back(id, entry);
        return result;
    }
    #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
    {
        if let Some(mut tls) = tls_take(id) {
            let result = (|| -> RioResult<u64> {
                tls.write_all(text.as_bytes()).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::TimedOut {
                        RioError::runtime("انتهت مهلة الإرسال (30 ثانية)", line, col)
                    } else {
                        RioError::runtime("تعذر الإرسال على المقبس", line, col)
                    }
                })?;
                Ok(text.len() as u64)
            })();
            tls_put_back(id, tls);
            return result;
        }
    }
    let mut stream = clone_tcp(id, line, col)?;
    stream.write_all(text.as_bytes()).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            RioError::runtime("انتهت مهلة الإرسال (30 ثانية)", line, col)
        } else {
            RioError::runtime("تعذر الإرسال على المقبس", line, col)
        }
    })?;
    Ok(text.len() as u64)
}

/// Receive text on a connected TCP socket:
/// `شبكة.استقبل(معرف)` — one stream read, up to 64 KiB.
/// A clean close from the peer is an Arabic error, not an
/// empty string (the two must never be confused).
pub fn recv(id: u64, line: usize, col: usize) -> RioResult<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = id;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        recv_native(id, line, col)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn recv_native(id: u64, line: usize, col: usize) -> RioResult<String> {
    network::require_network_allowed(line, col)?;
    if let Some(mut entry) = ws_take(id) {
        let result = ws_recv_entry(&mut entry, line, col);
        ws_put_back(id, entry);
        return result;
    }
    #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
    {
        if let Some(mut tls) = tls_take(id) {
            let result = (|| -> RioResult<String> {
                let mut buf = vec![0u8; MAX_RECV_BYTES];
                let n = tls.read(&mut buf).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::TimedOut {
                        RioError::runtime("انتهت مهلة الاستقبال (30 ثانية)", line, col)
                    } else {
                        RioError::runtime("تعذر الاستقبال من المقبس", line, col)
                    }
                })?;
                if n == 0 {
                    return Err(RioError::runtime(
                        "أغلق الطرف الآخر الاتصال",
                        line,
                        col,
                    ));
                }
                buf.truncate(n);
                String::from_utf8(buf).map_err(|_| {
                    RioError::runtime(
                        "البيانات المستقبلة ليست نصا صالحا (UTF-8)",
                        line,
                        col,
                    )
                })
            })();
            tls_put_back(id, tls);
            return result;
        }
    }
    let mut stream = clone_tcp(id, line, col)?;
    let mut buf = vec![0u8; MAX_RECV_BYTES];
    let n = stream.read(&mut buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            RioError::runtime("انتهت مهلة الاستقبال (30 ثانية)", line, col)
        } else {
            RioError::runtime("تعذر الاستقبال من المقبس", line, col)
        }
    })?;
    if n == 0 {
        return Err(RioError::runtime(
            "أغلق الطرف الآخر الاتصال",
            line,
            col,
        ));
    }
    buf.truncate(n);
    String::from_utf8(buf).map_err(|_| {
        RioError::runtime(
            "البيانات المستقبلة ليست نصا صالحا (UTF-8)",
            line,
            col,
        )
    })
}

/// Send a UDP datagram: `شبكة.أرسل_إلى(معرف، مضيف، منفذ،
/// نص)` — returns the bytes sent.
pub fn send_to(
    id: u64,
    host: &str,
    port: i64,
    text: &str,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (id, host, port, text);
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        send_to_native(id, host, port, text, line, col)
    }
}

fn send_to_native(
    id: u64,
    host: &str,
    port: i64,
    text: &str,
    line: usize,
    col: usize,
) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    let port = check_port(port, "شبكة.أرسل_إلى", false, line, col)?;
    let addr = network::resolve_checked(host, port, line, col)?;
    let sock = clone_udp(id, line, col)?;
    let n = sock.send_to(text.as_bytes(), addr).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            RioError::runtime("انتهت مهلة الإرسال (30 ثانية)", line, col)
        } else {
            RioError::runtime("تعذر الإرسال على المقبس", line, col)
        }
    })?;
    Ok(n as u64)
}

/// Receive a UDP datagram: `شبكة.استقبل_من(معرف)` —
/// returns (text, sender host, sender port). A socket made
/// by `مقبس("udp")` already has an ephemeral port, so a
/// reply arrives without `اربط`; `اربط` is only for a
/// server that wants a fixed port.
pub fn recv_from(id: u64, line: usize, col: usize) -> RioResult<(String, String, u16)> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = id;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        recv_from_native(id, line, col)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn recv_from_native(id: u64, line: usize, col: usize) -> RioResult<(String, String, u16)> {
    network::require_network_allowed(line, col)?;
    let sock = clone_udp(id, line, col)?;
    let mut buf = vec![0u8; MAX_RECV_BYTES];
    let (n, src) = sock.recv_from(&mut buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            RioError::runtime("انتهت مهلة الاستقبال (30 ثانية)", line, col)
        } else {
            RioError::runtime("تعذر الاستقبال من المقبس", line, col)
        }
    })?;
    buf.truncate(n);
    let text = String::from_utf8(buf).map_err(|_| {
        RioError::runtime(
            "البيانات المستقبلة ليست نصا صالحا (UTF-8)",
            line,
            col,
        )
    })?;
    Ok((text, src.ip().to_string(), src.port()))
}

/// The socket's local port: `شبكة.المنفذ(معرف)` — the
/// port a listener bound (read it back after `استمع(0)`)
/// or the ephemeral port of a connected socket.
pub fn local_port(id: u64, line: usize, col: usize) -> RioResult<u16> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = id;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        local_port_native(id, line, col)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn local_port_native(id: u64, line: usize, col: usize) -> RioResult<u16> {
    network::require_network_allowed(line, col)?;
    if let Ok(reg) = WS_REGISTRY.lock() {
        if let Some(entry) = reg.get(&id) {
            return entry
                .stream
                .local_port()
                .map_err(|_| RioError::runtime("تعذّر قراءة منفذ المقبس", line, col));
        }
    }
    #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
    {
        if let Ok(reg) = TLS_REGISTRY.lock() {
            if let Some(tls) = reg.get(&id) {
                return tls
                    .get_ref()
                    .local_addr()
                    .map(|a| a.port())
                    .map_err(|_| RioError::runtime("تعذّر قراءة منفذ المقبس", line, col));
            }
        }
    }
    match REGISTRY.lock() {
        Ok(reg) => match reg.get(&id) {
            Some(SocketEntry::TcpConnected(s)) => s
                .local_addr()
                .map(|a| a.port())
                .map_err(|_| RioError::runtime("تعذّر قراءة منفذ المقبس", line, col)),
            Some(SocketEntry::TcpUnconnected) => Err(RioError::runtime(
                "المقبس غير متصل — اتصل أولا",
                line,
                col,
            )),
            Some(SocketEntry::Listener(l)) => l
                .local_addr()
                .map(|a| a.port())
                .map_err(|_| RioError::runtime("تعذّر قراءة منفذ المقبس", line, col)),
            Some(SocketEntry::Udp(s)) => s
                .local_addr()
                .map(|a| a.port())
                .map_err(|_| RioError::runtime("تعذّر قراءة منفذ المقبس", line, col)),
            None => Err(RioError::runtime(
                format!("مقبس غير معروف: {}", id),
                line,
                col,
            )),
        },
        Err(_) => Err(RioError::runtime(
            format!("مقبس غير معروف: {}", id),
            line,
            col,
        )),
    }
}

/// Close a socket: `شبكة.أغلق(معرف)` — the handle is
/// consumed, so closing twice is an error.
pub fn close_socket(id: u64, line: usize, col: usize) -> RioResult<()> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = id;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        close_socket_native(id, line, col)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn close_socket_native(id: u64, line: usize, col: usize) -> RioResult<()> {
    network::require_network_allowed(line, col)?;
    if let Some(mut entry) = ws_take(id) {
        ws_send_close(&mut entry, 1000);
        return Ok(());
    }
    #[cfg(all(not(target_arch = "wasm32"), feature = "https"))]
    {
        if tls_take(id).is_some() {
            return Ok(());
        }
    }
    take_entry(id, line, col)?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
struct WsUrl {
    secure: bool,
    host: String,
    port: u16,
    path: String,
    authority: String,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_ws_url(url: &str, line: usize, col: usize) -> RioResult<WsUrl> {
    let url = url.trim();
    if url.is_empty() {
        return Err(RioError::runtime("رابط فارغ", line, col));
    }
    if !url.is_ascii() || url.chars().any(|c| c.is_control() || c == ' ') {
        return Err(RioError::runtime(
            format!("رابط غير صالح: {}", url),
            line,
            col,
        ));
    }
    let (scheme, rest) = match url.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => {
            return Err(RioError::runtime(
                "الرابط يجب أن يبدأ بـ ws:// أو wss://",
                line,
                col,
            ))
        }
    };
    if scheme != "ws" && scheme != "wss" {
        return Err(RioError::runtime(
            "الرابط يجب أن يبدأ بـ ws:// أو wss://",
            line,
            col,
        ));
    }
    let secure = scheme == "wss";
    let auth_end = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    let raw_path = &rest[auth_end..];
    let raw_path = raw_path.split('#').next().unwrap_or("");
    let path = if raw_path.is_empty() {
        "/".to_string()
    } else if let Some(query) = raw_path.strip_prefix('?') {
        format!("/?{}", query)
    } else {
        raw_path.to_string()
    };
    if authority.is_empty() || authority.contains('@') {
        return Err(RioError::runtime(
            format!("رابط غير صالح: {}", url),
            line,
            col,
        ));
    }
    let default_port = if secure { 443 } else { 80 };
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (host, after) = match bracketed.split_once(']') {
            Some((h, a)) => (h, a),
            None => {
                return Err(RioError::runtime(
                    format!("رابط غير صالح: {}", url),
                    line,
                    col,
                ))
            }
        };
        if host.is_empty() {
            return Err(RioError::runtime(
                format!("رابط غير صالح: {}", url),
                line,
                col,
            ));
        }
        let port = if let Some(p) = after.strip_prefix(':') {
            match p.parse::<u16>() {
                Ok(p) if p != 0 => p,
                _ => {
                    return Err(RioError::runtime(
                        format!("رابط غير صالح: {}", url),
                        line,
                        col,
                    ))
                }
            }
        } else if !after.is_empty() {
            return Err(RioError::runtime(
                format!("رابط غير صالح: {}", url),
                line,
                col,
            ));
        } else {
            default_port
        };
        (host.to_string(), port)
    } else {
        match authority.split_once(':') {
            Some((h, p)) => {
                if h.is_empty() {
                    return Err(RioError::runtime(
                        format!("رابط غير صالح: {}", url),
                        line,
                        col,
                    ));
                }
                let port = match p.parse::<u16>() {
                    Ok(p) if p != 0 => p,
                    _ => {
                        return Err(RioError::runtime(
                            format!("رابط غير صالح: {}", url),
                            line,
                            col,
                        ))
                    }
                };
                (h.to_string(), port)
            }
            None => (authority.to_string(), default_port),
        }
    };
    Ok(WsUrl {
        secure,
        host,
        port,
        path,
        authority: authority.to_string(),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_accept_key(key: &str) -> String {
    let mut material = String::with_capacity(key.len() + 36);
    material.push_str(key);
    material.push_str("258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    network::b64_encode(&crate::crypto::sha1(material.as_bytes()))
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_encode_frame(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(payload.len() + 14);
    frame.push(0x80 | opcode);
    if payload.len() < 126 {
        frame.push(0x80 | payload.len() as u8);
    } else if payload.len() <= 0xffff {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        frame.push(0x80 | 127);
        frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    frame.extend_from_slice(&mask);
    frame.extend(
        payload
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ mask[i % 4]),
    );
    frame
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_write_frame(
    stream: &mut WsStream,
    opcode: u8,
    payload: &[u8],
    line: usize,
    col: usize,
) -> RioResult<()> {
    let random = crate::crypto::secure_random(4, line, col)?;
    let mask = [random[0], random[1], random[2], random[3]];
    let frame = ws_encode_frame(opcode, payload, mask);
    stream.write_all(&frame).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut
            || e.kind() == std::io::ErrorKind::WouldBlock
        {
            RioError::runtime("انتهت مهلة الإرسال (30 ثانية)", line, col)
        } else {
            RioError::runtime("تعذر الإرسال على المقبس", line, col)
        }
    })?;
    stream.flush().map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut
            || e.kind() == std::io::ErrorKind::WouldBlock
        {
            RioError::runtime("انتهت مهلة الإرسال (30 ثانية)", line, col)
        } else {
            RioError::runtime("تعذر الإرسال على المقبس", line, col)
        }
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_send_close(entry: &mut WsEntry, code: u16) {
    if !entry.closed {
        let _ = ws_write_frame(&mut entry.stream, 8, &code.to_be_bytes(), 0, 0);
        entry.closed = true;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_fail(entry: &mut WsEntry, code: u16, message: &str, line: usize, col: usize) -> RioError {
    ws_send_close(entry, code);
    RioError::runtime(message, line, col)
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_fill(entry: &mut WsEntry, need: usize, line: usize, col: usize) -> RioResult<bool> {
    while entry.buf.len() < need {
        let mut chunk = [0u8; 8192];
        let n = entry.stream.read(&mut chunk).map_err(|e| {
            if e.kind() == std::io::ErrorKind::TimedOut
                || e.kind() == std::io::ErrorKind::WouldBlock
            {
                RioError::runtime("انتهت مهلة الاستقبال (30 ثانية)", line, col)
            } else {
                RioError::runtime("تعذر الاستقبال من المقبس", line, col)
            }
        })?;
        if n == 0 {
            return Ok(false);
        }
        entry.buf.extend_from_slice(&chunk[..n]);
    }
    Ok(true)
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_send_entry(entry: &mut WsEntry, text: &str, line: usize, col: usize) -> RioResult<u64> {
    if entry.closed {
        return Err(RioError::runtime("أغلق الطرف الآخر الاتصال", line, col));
    }
    ws_write_frame(&mut entry.stream, 1, text.as_bytes(), line, col)?;
    Ok(text.len() as u64)
}

#[cfg(not(target_arch = "wasm32"))]
fn ws_recv_entry(entry: &mut WsEntry, line: usize, col: usize) -> RioResult<String> {
    if entry.closed {
        return Err(RioError::runtime("أغلق الطرف الآخر الاتصال", line, col));
    }
    loop {
        if !ws_fill(entry, 2, line, col)? {
            entry.closed = true;
            return Err(RioError::runtime("أغلق الطرف الآخر الاتصال", line, col));
        }
        let b0 = entry.buf[0];
        let b1 = entry.buf[1];
        let fin = b0 & 0x80 != 0;
        let rsv = b0 & 0x70;
        let opcode = b0 & 0x0f;
        let masked = b1 & 0x80 != 0;
        let len7 = b1 & 0x7f;
        let ext = match len7 {
            126 => 2usize,
            127 => 8usize,
            _ => 0usize,
        };
        if !ws_fill(entry, 2 + ext, line, col)? {
            entry.closed = true;
            return Err(RioError::runtime("أغلق الطرف الآخر الاتصال", line, col));
        }
        let payload_len: u64 = match len7 {
            126 => u16::from_be_bytes([entry.buf[2], entry.buf[3]]) as u64,
            127 => u64::from_be_bytes([
                entry.buf[2],
                entry.buf[3],
                entry.buf[4],
                entry.buf[5],
                entry.buf[6],
                entry.buf[7],
                entry.buf[8],
                entry.buf[9],
            ]),
            _ => len7 as u64,
        };
        let known = matches!(opcode, 0 | 1 | 2 | 8 | 9 | 10);
        let minimal = match len7 {
            126 => payload_len >= 126,
            127 => payload_len >= 65536 && payload_len >> 63 == 0,
            _ => true,
        };
        if rsv != 0 || masked || !known || !minimal {
            return Err(ws_fail(entry, 1002, "إطار websocket غير صالح", line, col));
        }
        if opcode >= 8 && (!fin || payload_len > 125) {
            return Err(ws_fail(entry, 1002, "إطار websocket غير صالح", line, col));
        }
        if opcode == 0 && entry.frag_opcode.is_none() {
            return Err(ws_fail(entry, 1002, "إطار websocket غير صالح", line, col));
        }
        if (opcode == 1 || opcode == 2) && entry.frag_opcode.is_some() {
            return Err(ws_fail(entry, 1002, "إطار websocket غير صالح", line, col));
        }
        if opcode == 2 {
            return Err(ws_fail(
                entry,
                1003,
                "رسالة websocket ثنائية غير مدعومة",
                line,
                col,
            ));
        }
        if opcode < 8 && entry.frag.len() as u64 + payload_len > MAX_RECV_BYTES as u64 {
            return Err(ws_fail(
                entry,
                1009,
                "رسالة websocket تجاوزت الحد (64 كيبيبايت)",
                line,
                col,
            ));
        }
        let header_len = 2 + ext;
        let total = header_len + payload_len as usize;
        if !ws_fill(entry, total, line, col)? {
            entry.closed = true;
            return Err(RioError::runtime("أغلق الطرف الآخر الاتصال", line, col));
        }
        let payload: Vec<u8> = entry.buf.drain(header_len..total).collect();
        entry.buf.drain(..header_len);
        match opcode {
            9 => {
                ws_write_frame(&mut entry.stream, 10, &payload, line, col)?;
            }
            10 => {}
            8 => {
                let valid = if payload.len() == 1 {
                    false
                } else if payload.len() >= 2 {
                    let code = u16::from_be_bytes([payload[0], payload[1]]);
                    let code_ok = (1000..=1014).contains(&code)
                        && !matches!(code, 1004 | 1005 | 1006)
                        || (3000..=4999).contains(&code);
                    code_ok && std::str::from_utf8(&payload[2..]).is_ok()
                } else {
                    true
                };
                if !valid {
                    return Err(ws_fail(entry, 1002, "إطار websocket غير صالح", line, col));
                }
                let _ = ws_write_frame(&mut entry.stream, 8, &payload, line, col);
                entry.closed = true;
                return Err(RioError::runtime("أغلق الطرف الآخر الاتصال", line, col));
            }
            1 | 0 => {
                if opcode == 1 {
                    entry.frag_opcode = Some(1);
                }
                entry.frag.extend_from_slice(&payload);
                if fin {
                    let assembled = std::mem::take(&mut entry.frag);
                    entry.frag_opcode = None;
                    match String::from_utf8(assembled) {
                        Ok(text) => return Ok(text),
                        Err(_) => {
                            return Err(ws_fail(
                                entry,
                                1007,
                                "البيانات المستقبلة ليست نصا صالحا (UTF-8)",
                                line,
                                col,
                            ));
                        }
                    }
                }
            }
            _ => {
                return Err(ws_fail(entry, 1002, "إطار websocket غير صالح", line, col));
            }
        }
    }
}

pub fn connect_websocket(url: &str, line: usize, col: usize) -> RioResult<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = url;
        Err(RioError::runtime(WASM_REFUSAL, line, col))
    }
    #[cfg(all(not(target_arch = "wasm32"), not(unix)))]
    {
        let _ = url;
        Err(RioError::runtime(
            "شبكة.اتصل_websocket غير مدعوم على هذه المنصة",
            line,
            col,
        ))
    }
    #[cfg(all(not(target_arch = "wasm32"), unix))]
    {
        connect_websocket_native(url, line, col)
    }
}

#[cfg(all(not(target_arch = "wasm32"), unix))]
fn connect_websocket_native(url: &str, line: usize, col: usize) -> RioResult<u64> {
    network::require_network_allowed(line, col)?;
    let parsed = parse_ws_url(url, line, col)?;
    #[cfg(not(feature = "https"))]
    if parsed.secure {
        return Err(RioError::runtime(
            "اتصل_websocket غير مدعوم في هذا البناء",
            line,
            col,
        ));
    }
    let nonce = crate::crypto::secure_random(16, line, col)?;
    let key = network::b64_encode(&nonce);
    let expected_accept = ws_accept_key(&key);
    let addr = network::resolve_checked(&parsed.host, parsed.port, line, col)?;
    let stream = TcpStream::connect_timeout(&addr, TIMEOUT)
        .map_err(|e| connect_error(&parsed.host, &e, line, col))?;
    arm_timeouts(&stream);
    let mut stream = if parsed.secure {
        #[cfg(feature = "https")]
        {
            WsStream::Tls(Box::new(network::tls_wrap_stream_http1(
                stream,
                &parsed.host,
                Instant::now() + TIMEOUT,
                line,
                col,
            )?))
        }
        #[cfg(not(feature = "https"))]
        {
            return Err(RioError::runtime(
                "اتصل_websocket غير مدعوم في هذا البناء",
                line,
                col,
            ))
        }
    } else {
        WsStream::Plain(stream)
    };
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        parsed.path, parsed.authority, key
    );
    stream.write_all(request.as_bytes()).map_err(|e| {
        network::io_timeout_or(
            e,
            "انتهت مهلة الاتصال (30 ثانية)",
            "تعذر إتمام مصافحة websocket",
            line,
            col,
        )
    })?;
    stream.flush().map_err(|e| {
        network::io_timeout_or(
            e,
            "انتهت مهلة الاتصال (30 ثانية)",
            "تعذر إتمام مصافحة websocket",
            line,
            col,
        )
    })?;
    let mut buf: Vec<u8> = Vec::new();
    let header_end = loop {
        if let Some(pos) = buf
            .windows(4)
            .position(|window| matches!(window, b"\r\n\r\n"))
        {
            break pos;
        }
        if buf.len() > MAX_RECV_BYTES {
            return Err(RioError::runtime("تعذر إتمام مصافحة websocket", line, col));
        }
        let mut chunk = [0u8; 4096];
        let n = stream.read(&mut chunk).map_err(|e| {
            network::io_timeout_or(
                e,
                "انتهت مهلة الاتصال (30 ثانية)",
                "تعذر إتمام مصافحة websocket",
                line,
                col,
            )
        })?;
        if n == 0 {
            return Err(RioError::runtime("تعذر إتمام مصافحة websocket", line, col));
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let leftover = buf.split_off(header_end + 4);
    let header_text = String::from_utf8(buf).map_err(|_| {
        RioError::runtime("تعذر إتمام مصافحة websocket", line, col)
    })?;
    let mut lines = header_text.split("\r\n");
    let status = lines.next().unwrap_or("");
    let status_ok = status == "HTTP/1.1 101"
        || status
            .strip_prefix("HTTP/1.1 101 ")
            .map(|rest| !rest.is_empty())
            .unwrap_or(false);
    if !status_ok {
        return Err(RioError::runtime("تعذر إتمام مصافحة websocket", line, col));
    }
    let mut upgrade_ok = false;
    let mut connection_ok = false;
    let mut accept_values: Vec<String> = Vec::new();
    let mut extension_seen = false;
    let mut protocol_seen = false;
    for header_line in lines {
        if header_line.is_empty() {
            continue;
        }
        let (name, value) = match header_line.split_once(':') {
            Some((name, value)) => (name.trim().to_ascii_lowercase(), value.trim()),
            None => {
                return Err(RioError::runtime(
                    "تعذر إتمام مصافحة websocket",
                    line,
                    col,
                ));
            }
        };
        let has_token = |token: &str| {
            value
                .split(',')
                .any(|part| part.trim().eq_ignore_ascii_case(token))
        };
        match name.as_str() {
            "upgrade" => upgrade_ok = upgrade_ok || has_token("websocket"),
            "connection" => connection_ok = connection_ok || has_token("upgrade"),
            "sec-websocket-accept" => accept_values.push(value.to_string()),
            "sec-websocket-extensions" => extension_seen = true,
            "sec-websocket-protocol" => protocol_seen = true,
            _ => {}
        }
    }
    if !upgrade_ok
        || !connection_ok
        || accept_values.len() != 1
        || accept_values[0] != expected_accept
        || extension_seen
        || protocol_seen
    {
        return Err(RioError::runtime("تعذر إتمام مصافحة websocket", line, col));
    }
    stream.arm();
    ws_insert(
        WsEntry {
            stream,
            buf: leftover,
            frag_opcode: None,
            frag: Vec::new(),
            closed: false,
        },
        line,
        col,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Does this machine allow a UDP loopback send? This VM's
    /// sandbox blocks UDP sendto with EPERM (proven 2026-11-06
    /// with a plain Python socket: bind ok, sendto EPERM) —
    /// GitHub CI runners allow it. Tests that need a UDP send
    /// probe first and skip honestly here instead of failing
    /// on a sandbox rule that has nothing to do with Niva.
    fn udp_loopback_works() -> bool {
        let Ok(sock) = UdpSocket::bind("127.0.0.1:0") else {
            return false;
        };
        let Ok(port) = sock.local_addr().map(|a| a.port()) else {
            return false;
        };
        sock.send_to(b"p", ("127.0.0.1", port)).is_ok()
    }

    /// Open the gate and allow loopback for the test, holding
    /// both the network-policy lock and the registry lock (in
    /// that order, everywhere) so no other test can move the
    /// gate or the registry mid-test. The caller holds the
    /// guards for the whole test; the registry is cleared.
    fn gate_open() -> (
        std::sync::MutexGuard<'static, ()>,
        std::sync::MutexGuard<'static, ()>,
    ) {
        let net = crate::network::NET_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::network::set_network_allowed(true);
        crate::network::allow_local_host("127.0.0.1");
        let sock = sock_test_lock();
        test_clear();
        (net, sock)
    }

    /// Close the gate (the registry is cleared too). The
    /// loopback allow-list is NOT cleared — it only grows —
    /// so a test that needs a loopback refusal must use an
    /// address no other test ever allowed (127.0.0.3 below).
    fn gate_closed() -> (
        std::sync::MutexGuard<'static, ()>,
        std::sync::MutexGuard<'static, ()>,
    ) {
        let net = crate::network::NET_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::network::set_network_allowed(false);
        let sock = sock_test_lock();
        test_clear();
        (net, sock)
    }

    /// A one-shot TCP echo server on the given loopback
    /// address: accepts one client, echoes one message back,
    /// closes. Returns the port it bound.
    fn tcp_echo_server(addr: &str) -> (u16, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind((addr, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                if let Ok(n) = stream.read(&mut buf) {
                    if n > 0 {
                        let _ = stream.write_all(&buf[..n]);
                    }
                }
            }
        });
        (port, handle)
    }

    /// A one-shot UDP echo server: echoes one datagram back.
    fn udp_echo_server() -> (u16, std::thread::JoinHandle<()>) {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = sock.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            if let Ok((n, src)) = sock.recv_from(&mut buf) {
                let _ = sock.send_to(&buf[..n], src);
            }
        });
        (port, handle)
    }

    fn create_close_roundtrip() {
        let _g = gate_open();
        let tcp = create_socket("tcp", 1, 1).unwrap();
        assert!(tcp > 0);
        let udp = create_socket("udp", 1, 1).unwrap();
        assert_ne!(udp, tcp);
        // A UDP socket already has an ephemeral local port.
        assert!(local_port(udp, 1, 1).unwrap() > 0);
        // An unconnected TCP socket has no local port yet.
        let err = local_port(tcp, 1, 1).unwrap_err().to_string();
        assert!(err.contains("غير متصل"), "got: {}", err);
        close_socket(tcp, 1, 1).unwrap();
        close_socket(udp, 1, 1).unwrap();
    }

    fn bad_kind_is_arabic() {
        let _g = gate_open();
        for bad in ["", "TCP", "tcps", "خيط"] {
            let err = create_socket(bad, 1, 1).unwrap_err().to_string();
            assert!(err.contains("tcp أو udp"), "got: {}", err);
        }
    }

    fn unknown_and_double_close_error() {
        let _g = gate_open();
        let err = close_socket(999_999, 1, 1).unwrap_err().to_string();
        assert!(err.contains("مقبس غير معروف"), "got: {}", err);
        let id = create_socket("udp", 1, 1).unwrap();
        close_socket(id, 1, 1).unwrap();
        let err = close_socket(id, 1, 1).unwrap_err().to_string();
        assert!(err.contains("مقبس غير معروف"), "got: {}", err);
        let err = send(id, "x", 1, 1).unwrap_err().to_string();
        assert!(err.contains("مقبس غير معروف"), "got: {}", err);
    }

    #[test]
    fn t0651() {
        let _g = gate_closed();
        let err = create_socket("tcp", 1, 1).unwrap_err().to_string();
        assert!(err.contains("الشبكة مغلقة افتراضيا"), "got: {}", err);
        let err = connect_new("127.0.0.1", 9, 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("الشبكة مغلقة افتراضيا"), "got: {}", err);
        let err = listen(0, None, 1, 1).unwrap_err().to_string();
        assert!(err.contains("الشبكة مغلقة افتراضيا"), "got: {}", err);
    }

    #[test]
    fn t0652() {
        let _g = gate_open();
        let err = connect_new("10.1.2.3", 80, 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("مرفوض"), "got: {}", err);
        assert!(err.contains("خاص"), "got: {}", err);
        let id = create_socket("udp", 1, 1).unwrap();
        let err = send_to(id, "192.168.1.1", 9, "x", 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("مرفوض"), "got: {}", err);
        assert!(err.contains("خاص"), "got: {}", err);
        close_socket(id, 1, 1).unwrap();
    }

    #[test]
    fn t0653() {
        // 127.0.0.3: loopback, and no test ever allows it —
        // the refusal must not depend on test order.
        let _g = gate_open();
        let err = connect_new("127.0.0.3", 9, 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("مرفوض"), "got: {}", err);
        assert!(err.contains("حلقي"), "got: {}", err);
    }

    #[test]
    fn t0654() {
        let _g = gate_open();
        let (port, server) = tcp_echo_server("127.0.0.1");
        let id = connect_new("127.0.0.1", port as i64, 1, 1).unwrap();
        // The 30-second read timeout is armed on the stream.
        {
            let reg = REGISTRY.lock().unwrap();
            match reg.get(&id) {
                Some(SocketEntry::TcpConnected(s)) => {
                    assert_eq!(
                        s.read_timeout().unwrap(),
                        Some(Duration::from_secs(30))
                    );
                }
                _ => panic!("expected a connected TCP socket"),
            }
        }
        let sent = send(id, "مرحبا", 1, 1).unwrap();
        assert_eq!(sent, "مرحبا".len() as u64);
        assert_eq!(recv(id, 1, 1).unwrap(), "مرحبا");
        assert!(local_port(id, 1, 1).unwrap() > 0);
        close_socket(id, 1, 1).unwrap();
        server.join().unwrap();
    }


    /// اتصل_مشفر على منفذ مغلق: يجب أن يفشل بخطأ عربي لا بانهيار.
    /// (لا خادم TLS محليا — هذا الاختبار يغطي مسار الفشل فقط.)
    #[test]
    fn t0655() {
        let _g = gate_open();
        let r = connect_tls("127.0.0.1", 1, 1, 1);
        assert!(r.is_err());
    }

    fn connect_existing_roundtrip() {
        let _g = gate_open();
        let (port, server) = tcp_echo_server("127.0.0.1");
        let id = create_socket("tcp", 1, 1).unwrap();
        // An unconnected socket refuses to send first.
        let err = send(id, "x", 1, 1).unwrap_err().to_string();
        assert!(err.contains("غير متصل"), "got: {}", err);
        let back = connect_existing(id, "127.0.0.1", port as i64, 1, 1).unwrap();
        assert_eq!(back, id);
        // Already connected: a second connect is an error.
        let err = connect_existing(id, "127.0.0.1", port as i64, 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("متصل بالفعل"), "got: {}", err);
        send(id, "سلام", 1, 1).unwrap();
        assert_eq!(recv(id, 1, 1).unwrap(), "سلام");
        close_socket(id, 1, 1).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn t0656() {
        let _g = gate_open();
        let listener = listen(0, None, 1, 1).unwrap();
        let port = local_port(listener, 1, 1).unwrap();
        assert!(port > 0);
        // A client thread connects, asks, and reads the reply.
        let client = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream.write_all("سؤال".as_bytes()).unwrap();
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap();
            String::from_utf8(buf[..n].to_vec()).unwrap()
        });
        let conn = accept(listener, 1, 1).unwrap();
        assert_ne!(conn, listener);
        assert_eq!(recv(conn, 1, 1).unwrap(), "سؤال");
        send(conn, "جواب", 1, 1).unwrap();
        assert_eq!(client.join().unwrap(), "جواب");
        close_socket(conn, 1, 1).unwrap();
        close_socket(listener, 1, 1).unwrap();
    }

    #[test]
    fn t0657() {
        if !udp_loopback_works() {
            eprintln!("تخطَّى: UDP loopback محظور في هذا الصندوق (EPERM) — يعمل في CI");
            return;
        }
        let _g = gate_open();
        let (port, server) = udp_echo_server();
        let id = create_socket("udp", 1, 1).unwrap();
        let sent = send_to(id, "127.0.0.1", port as i64, "حزمة", 1, 1).unwrap();
        assert_eq!(sent, "حزمة".len() as u64);
        let (text, host, from_port) = recv_from(id, 1, 1).unwrap();
        assert_eq!(text, "حزمة");
        assert_eq!(host, "127.0.0.1");
        assert_eq!(from_port, port);
        close_socket(id, 1, 1).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn t0658() {
        let _g = gate_open();
        // Pick a free port, then bind the Niva socket to it.
        let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        let id = create_socket("udp", 1, 1).unwrap();
        bind_udp(id, port as i64, 1, 1).unwrap();
        assert_eq!(local_port(id, 1, 1).unwrap(), port);
        // A datagram sent to the fixed port arrives — needs a
        // UDP send, which this sandbox blocks (see
        // udp_loopback_works): skip that half honestly here.
        if !udp_loopback_works() {
            eprintln!("تخطَّى: UDP loopback محظور في هذا الصندوق (EPERM) — يعمل في CI");
            close_socket(id, 1, 1).unwrap();
            return;
        }
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender
            .send_to("نداء".as_bytes(), ("127.0.0.1", port))
            .unwrap();
        let (text, _, _) = recv_from(id, 1, 1).unwrap();
        assert_eq!(text, "نداء");
        close_socket(id, 1, 1).unwrap();
    }

    #[test]
    fn t0659() {
        let _g = gate_open();
        let listener = listen(0, None, 1, 1).unwrap();
        let err = send(listener, "x", 1, 1).unwrap_err().to_string();
        assert!(err.contains("المستمع لا يرسل"), "got: {}", err);
        // NOTE: accept() on a real listener waits up to 30
        // seconds for a client, so it is NOT called here —
        // the non-listener kind check below covers the error
        // path, and listen_accept_roundtrip covers success.
        let udp = create_socket("udp", 1, 1).unwrap();
        let err = send(udp, "x", 1, 1).unwrap_err().to_string();
        assert!(err.contains("أرسل_إلى"), "got: {}", err);
        let err = send_to(listener, "127.0.0.1", 9, "x", 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("المستمع لا يرسل"), "got: {}", err);
        let err = bind_udp(listener, 9, 1, 1).unwrap_err().to_string();
        assert!(err.contains("UDP فقط"), "got: {}", err);
        let tcp = create_socket("tcp", 1, 1).unwrap();
        let err = accept(tcp, 1, 1).unwrap_err().to_string();
        assert!(err.contains("مستمع فقط"), "got: {}", err);
        let err = connect_existing(udp, "127.0.0.1", 9, 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("UDP لا يتصل"), "got: {}", err);
        close_socket(listener, 1, 1).unwrap();
        close_socket(udp, 1, 1).unwrap();
        close_socket(tcp, 1, 1).unwrap();
    }

    #[test]
    fn t0660() {
        let _g = gate_open();
        for bad in [0, -1, 65536, 100000] {
            let err = connect_new("127.0.0.1", bad, 1, 1)
                .unwrap_err()
                .to_string();
            assert!(err.contains("منفذا بين 1 و 65535"), "got: {}", err);
        }
        let err = listen(70000, None, 1, 1).unwrap_err().to_string();
        assert!(err.contains("منفذا بين 0 و 65535"), "got: {}", err);
        let id = create_socket("udp", 1, 1).unwrap();
        // Port 0 is valid for a bind (ephemeral) — -1 is not.
        bind_udp(id, 0, 1, 1).unwrap();
        let err = bind_udp(id, -1, 1, 1).unwrap_err().to_string();
        assert!(err.contains("منفذا بين 0 و 65535"), "got: {}", err);
        close_socket(id, 1, 1).unwrap();
    }

    #[test]
    fn t0661() {
        let _g = gate_open();
        let err = listen(0, Some("8.8.8.8"), 1, 1)
            .unwrap_err()
            .to_string();
        assert!(err.contains("يربط محليا فقط"), "got: {}", err);
        // 0.0.0.0 with an explicit host is allowed.
        let id = listen(0, Some("0.0.0.0"), 1, 1).unwrap();
        assert!(local_port(id, 1, 1).unwrap() > 0);
        close_socket(id, 1, 1).unwrap();
    }

    #[test]
    fn t0662() {
        let _g = gate_open();
        let mut ids = Vec::new();
        for _ in 0..MAX_LIVE_SOCKETS {
            ids.push(create_socket("udp", 1, 1).unwrap());
        }
        let err = create_socket("udp", 1, 1).unwrap_err().to_string();
        assert!(err.contains("تجاوز عدد المقابس"), "got: {}", err);
        // After closing one, creating works again.
        close_socket(ids.pop().unwrap(), 1, 1).unwrap();
        let id = create_socket("udp", 1, 1).unwrap();
        ids.push(id);
        for id in ids {
            close_socket(id, 1, 1).unwrap();
        }
    }

    #[cfg(unix)]
    fn ws_pair() -> (WsEntry, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let (server, _) = listener.accept().unwrap();
        arm_timeouts(&client);
        arm_timeouts(&server);
        (
            WsEntry {
                stream: WsStream::Plain(client),
                buf: Vec::new(),
                frag_opcode: None,
                frag: Vec::new(),
                closed: false,
            },
            server,
        )
    }

    #[cfg(unix)]
    #[test]
    fn t0663() {
        let parsed = parse_ws_url("ws://127.0.0.1:8080/chat?room=1#frag", 1, 1).unwrap();
        assert!(!parsed.secure);
        assert_eq!(parsed.host, "127.0.0.1");
        assert_eq!(parsed.port, 8080);
        assert_eq!(parsed.path, "/chat?room=1");
        let parsed = parse_ws_url("wss://example.com", 1, 1).unwrap();
        assert!(parsed.secure);
        assert_eq!(parsed.port, 443);
        assert_eq!(parsed.path, "/");
        assert!(parse_ws_url("http://example.com", 1, 1).is_err());
        assert!(parse_ws_url("ws://user@example.com", 1, 1).is_err());
        assert_eq!(
            ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
        let frame = ws_encode_frame(1, b"Hi", [1, 2, 3, 4]);
        assert_eq!(frame, vec![0x81, 0x82, 1, 2, 3, 4, b'H' ^ 1, b'i' ^ 2]);
        let frame = ws_encode_frame(1, &vec![b'x'; 126], [0, 0, 0, 0]);
        assert_eq!(frame[..4], [0x81, 0xfe, 0, 126]);
    }

    #[cfg(unix)]
    #[test]
    fn t0664() {
        let (mut entry, mut server) = ws_pair();
        server
            .write_all(&[0x89, 0x02, b'h', b'i', 0x01, 0x03, b'h', b'e', b'l', 0x80, 0x02, b'l', b'o'])
            .unwrap();
        assert_eq!(ws_recv_entry(&mut entry, 1, 1).unwrap(), "hello");
        let mut pong = [0u8; 8];
        server.read_exact(&mut pong).unwrap();
        assert_eq!(pong[0], 0x8a);
        assert_eq!(pong[1], 0x82);
        assert_eq!(pong[6] ^ pong[2], b'h');
        assert_eq!(pong[7] ^ pong[3], b'i');
        assert_eq!(ws_send_entry(&mut entry, "abc", 1, 1).unwrap(), 3);
        let mut sent = [0u8; 9];
        server.read_exact(&mut sent).unwrap();
        assert_eq!(sent[0], 0x81);
        assert_eq!(sent[1], 0x83);
        assert_eq!(sent[6] ^ sent[2], b'a');
        assert_eq!(sent[7] ^ sent[3], b'b');
        assert_eq!(sent[8] ^ sent[4], b'c');
    }

    #[cfg(unix)]
    #[test]
    fn t0665() {
        let cases: Vec<(Vec<u8>, &str)> = vec![
            (vec![0x81, 0x81, 1, 2, 3, 4, b'x' ^ 1], "إطار websocket"),
            (vec![0xc1, 0x00], "إطار websocket"),
            (vec![0x83, 0x00], "إطار websocket"),
            (vec![0x80, 0x00], "إطار websocket"),
            (vec![0x82, 0x01, b'x'], "ثنائية"),
            (vec![0x81, 0x01, 0xff], "UTF-8"),
            (
                vec![0x81, 0x7f, 0, 0, 0, 0, 0, 1, 0, 1],
                "تجاوزت الحد",
            ),
            (vec![0x88, 0x02, 0x03, 0xe8], "أغلق الطرف الآخر"),
        ];
        for (bytes, expected) in cases {
            let (mut entry, mut server) = ws_pair();
            server.write_all(&bytes).unwrap();
            let err = ws_recv_entry(&mut entry, 1, 1).unwrap_err().to_string();
            assert!(err.contains(expected), "got: {}", err);
            assert!(entry.closed);
        }
    }

    #[test]
    fn t0666() {
        // Compiled on the host, executed only on wasm32.
        #[cfg(target_arch = "wasm32")]
        {
            let _g = gate_open();
            for err in [
                create_socket("tcp", 1, 1).unwrap_err(),
                connect_new("127.0.0.1", 9, 1, 1).unwrap_err(),
                listen(0, None, 1, 1).unwrap_err(),
                accept(1, 1, 1).unwrap_err(),
                bind_udp(1, 9, 1, 1).unwrap_err(),
                send(1, "x", 1, 1).unwrap_err(),
                recv(1, 1, 1).unwrap_err(),
                send_to(1, "127.0.0.1", 9, "x", 1, 1).unwrap_err(),
                recv_from(1, 1, 1).unwrap_err(),
                local_port(1, 1, 1).unwrap_err(),
                close_socket(1, 1, 1).unwrap_err(),
                connect_websocket("ws://127.0.0.1", 1, 1).unwrap_err(),
            ] {
                assert!(
                    err.to_string().contains("غير مدعومة في متصفح الويب"),
                    "got: {}",
                    err
                );
            }
        }
    }
}
