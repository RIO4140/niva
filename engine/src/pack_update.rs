use crate::device::{parse_json, Json};
use std::path::{Path, PathBuf};

pub const REGISTRY_URL: &str = "https://niva-downloads.pages.dev/registry/manifest.json";
pub const REGISTRY_MANIFEST_SHA256: &str = "87d324d46da4cf5aea3cb9ee4286fd1da69983e16fb65d74edad529293520a95";
const MAX_PACK_BYTES: u64 = 262_144;
const KNOWN_TARGETS: &[&str] = &["أدوات", "حدث أدوات", "حدث أوامر", "ارجع أوامر", "حدث حزم", "معلومات", "محفوظات", "مستعارات", "وظائف"];

fn arabic_number(value: &str) -> String {
    value.chars().map(|c| match c {
        '0' => '٠', '1' => '١', '2' => '٢', '3' => '٣', '4' => '٤',
        '5' => '٥', '6' => '٦', '7' => '٧', '8' => '٨', '9' => '٩',
        '.' => '٫', _ => c,
    }).collect()
}

fn elapsed_text(start: std::time::Instant) -> String {
    let secs = start.elapsed().as_secs_f64();
    if secs < 1.0 {
        format!("{} مللي ثانية", arabic_number(&format!("{}", (secs * 1000.0).round() as u64)))
    } else {
        format!("{} ثانية", arabic_number(&format!("{:.2}", secs)))
    }
}

fn stage_start(emit: &mut dyn FnMut(&str), number: usize, title: &str) -> std::time::Instant {
    stage_start_total(emit, number, 11, title)
}

fn stage_start_total(emit: &mut dyn FnMut(&str), number: usize, total: usize, title: &str) -> std::time::Instant {
    emit(&format!("[{}/{}] {}: جارٍ… ", arabic_number(&number.to_string()), arabic_number(&total.to_string()), title));
    std::time::Instant::now()
}

fn stage_done(emit: &mut dyn FnMut(&str), start: std::time::Instant, detail: &str) {
    if detail.is_empty() {
        emit(&format!("تم ({})\n", elapsed_text(start)));
    } else {
        emit(&format!("تم ({}، {})\n", detail, elapsed_text(start)));
    }
}

fn bytes_text(bytes: u64) -> String {
    format!("{} بايت", arabic_number(&bytes.to_string()))
}

fn home_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        std::env::var_os("NIVA_HOME").map(PathBuf::from)
    } else {
        None
    }
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".niva")))
        .unwrap_or_else(|| PathBuf::from(".niva"))
}

fn packs_dir() -> PathBuf { home_dir().join("packs") }
fn active_path() -> PathBuf { packs_dir().join("commands-active.json") }
fn previous_path() -> PathBuf { packs_dir().join("commands-previous.json") }
fn record_path() -> PathBuf { packs_dir().join("registry-record.json") }

fn registry_url_from(env_value: Option<String>, allow_override: bool) -> String {
    if allow_override {
        if let Some(value) = env_value.filter(|value| !value.trim().is_empty()) {
            return value;
        }
    }
    REGISTRY_URL.to_string()
}

fn registry_url() -> String {
    registry_url_from(std::env::var("NIVA_REGISTRY_URL").ok(), cfg!(debug_assertions))
}

#[derive(Clone, Debug)]
pub struct RegistryPackage {
    pub name: String,
    pub kind: String,
    pub version: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
    pub license: String,
    pub signature: Option<String>,
    pub executable: bool,
    pub library: bool,
}

fn field<'a>(pairs: &'a [(String, Json)], name: &str) -> Option<&'a Json> {
    pairs.iter().find(|(key, _)| key == name).map(|(_, value)| value)
}

fn text_field(pairs: &[(String, Json)], name: &str) -> Option<String> {
    match field(pairs, name) {
        Some(Json::Str(value)) if !value.trim().is_empty() => Some(value.clone()),
        _ => None,
    }
}

fn bool_field(pairs: &[(String, Json)], name: &str) -> bool {
    matches!(field(pairs, name), Some(Json::Bool(true)))
}

fn cancelled_error() -> String {
    "أُلغي تحديث بيانات الأوامر، وتُراجع عن الملفات الجزئية، ولم يتغير شيء.".to_string()
}

#[cfg(target_arch = "wasm32")]
fn wasm_unsupported() -> String {
    "تحديث الحزم غير مدعوم في متصفح الويب، ولم يتغير شيء".to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn progress_line(emit: &mut dyn FnMut(&str), downloaded: u64, total: Option<u64>, started: std::time::Instant) {
    if total.map(|value| value <= 65_536).unwrap_or(downloaded <= 65_536) { return; }
    let secs = started.elapsed().as_secs_f64();
    let speed = if secs > 0.05 {
        format!("، {} بايت/ثانية", arabic_number(&format!("{}", (downloaded as f64 / secs).round() as u64)))
    } else { String::new() };
    match total {
        Some(total) if total > 0 => {
            let percent = (downloaded as f64 * 100.0 / total as f64).min(100.0);
            let eta = if downloaded > 0 && downloaded < total && secs > 0.05 {
                format!("، المتبقي تقريبا {} ثانية", arabic_number(&format!("{:.1}", (total - downloaded) as f64 * secs / downloaded as f64)))
            } else { String::new() };
            emit(&format!("الحالة: جلب الحزم {}/{} ({}٪{}{})\n", bytes_text(downloaded), bytes_text(total), arabic_number(&format!("{:.1}", percent)), speed, eta));
        }
        _ => emit(&format!("الحالة: جلب الحزم {} (الحجم الكلي غير معروف{})\n", bytes_text(downloaded), speed)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_to_file(url: &str, dest: &Path, total_hint: Option<u64>, emit: &mut dyn FnMut(&str)) -> Result<u64, String> {
    let started = std::time::Instant::now();
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("تعذر تجهيز مجلد الحزم: {}", crate::error::io_error_arabic(&error)))?;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let progress = crate::network::PackageProgress::new();
        let worker_progress = progress.clone();
        let owned_url = url.to_string();
        let owned_dest = dest.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = crate::network::download_package(&owned_url, &owned_dest, worker_progress, 1, 1).map_err(|error| error.message);
            let _ = tx.send(result);
        });
        let mut last_shown = u64::MAX;
        let mut last_at = std::time::Instant::now() - std::time::Duration::from_secs(1);
        loop {
            match rx.try_recv() {
                Ok(result) => {
                    let downloaded = progress.downloaded.load(std::sync::atomic::Ordering::SeqCst);
                    if downloaded != last_shown {
                        let total = progress.total.load(std::sync::atomic::Ordering::SeqCst);
                        progress_line(emit, downloaded, if total >= 0 { Some(total as u64) } else { total_hint }, started);
                    }
                    return result.map_err(|_error| "تعذر الوصول إلى سجل الحزم أو تنزيل الحزمة، ولم يتغير شيء".to_string());
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Err("تعذر تنزيل الحزمة".to_string()),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            if crate::stdin_pump::take_interrupt() {
                crate::network::request_fetch_cancel();
                let _ = rx.recv();
                let _ = std::fs::remove_file(dest);
                return Err(cancelled_error());
            }
            match crate::stdin_pump::next_channel_line_timeout(std::time::Duration::from_millis(50)) {
                crate::stdin_pump::RawLine::Line(line) => {
                    if crate::stdin_pump::is_cancel_line(&line) {
                        crate::network::request_fetch_cancel();
                        let _ = rx.recv();
                        let _ = std::fs::remove_file(dest);
                        return Err(cancelled_error());
                    }
                    crate::stdin_pump::push_pending(line);
                }
                crate::stdin_pump::RawLine::Timeout | crate::stdin_pump::RawLine::Eof => {}
            }
            let downloaded = progress.downloaded.load(std::sync::atomic::Ordering::SeqCst);
            if downloaded != last_shown && last_at.elapsed() >= std::time::Duration::from_millis(100) {
                let total = progress.total.load(std::sync::atomic::Ordering::SeqCst);
                progress_line(emit, downloaded, if total >= 0 { Some(total as u64) } else { total_hint }, started);
                last_shown = downloaded;
                last_at = std::time::Instant::now();
            }
        }
    }
    let local = url.strip_prefix("file://").unwrap_or(url);
    let mut input = std::fs::File::open(local).map_err(|error| format!("تعذر الوصول إلى سجل الحزم: {}", crate::error::io_error_arabic(&error)))?;
    let total = input.metadata().map(|meta| meta.len()).ok().or(total_hint);
    let mut output = std::fs::File::create(dest).map_err(|error| format!("تعذر كتابة ملف الحزمة: {}", crate::error::io_error_arabic(&error)))?;
    use std::io::{Read, Write};
    let mut downloaded: u64 = 0;
    let mut buffer = [0u8; 65536];
    let mut last_at = std::time::Instant::now() - std::time::Duration::from_secs(1);
    loop {
        if crate::stdin_pump::take_interrupt() {
            drop(output);
            let _ = std::fs::remove_file(dest);
            return Err(cancelled_error());
        }
        let read = input.read(&mut buffer).map_err(|error| format!("تعذر قراءة الحزمة: {}", crate::error::io_error_arabic(&error)))?;
        if read == 0 { break; }
        output.write_all(&buffer[..read]).map_err(|error| format!("تعذر كتابة ملف الحزمة: {}", crate::error::io_error_arabic(&error)))?;
        downloaded += read as u64;
        if last_at.elapsed() >= std::time::Duration::from_millis(100) {
            progress_line(emit, downloaded, total, started);
            last_at = std::time::Instant::now();
        }
    }
    progress_line(emit, downloaded, total, started);
    Ok(downloaded)
}

pub fn verify_registry_manifest(bytes: &[u8]) -> Result<(), String> {
    if crate::crypto::sha256_hex(bytes) != REGISTRY_MANIFEST_SHA256 {
        return Err("✗ تعذر تحديث الحزم، حاول لاحقا".to_string());
    }
    Ok(())
}

fn registry_requires_checksum(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_registry(emit: &mut dyn FnMut(&str)) -> Result<Vec<RegistryPackage>, String> {
    fetch_registry_from(&registry_url(), &packs_dir(), emit)
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_registry_from(url: &str, dir: &Path, emit: &mut dyn FnMut(&str)) -> Result<Vec<RegistryPackage>, String> {
    let staging = dir.join(format!("registry-{}.json", std::process::id()));
    let result = fetch_to_file(url, &staging, None, emit);
    let bytes = match result {
        Ok(_) => std::fs::read(&staging).map_err(|error| format!("تعذر قراءة سجل الحزم: {}", crate::error::io_error_arabic(&error))),
        Err(error) => Err(error),
    };
    let _ = std::fs::remove_file(&staging);
    let bytes = bytes?;
    if registry_requires_checksum(url) {
        verify_registry_manifest(&bytes)?;
    }
    parse_registry(&bytes)
}

fn parse_registry(bytes: &[u8]) -> Result<Vec<RegistryPackage>, String> {
    let text = String::from_utf8_lossy(bytes);
    let parsed = parse_json(text.trim()).map_err(|_| "سجل الحزم غير صالح".to_string())?;
    let pairs = match parsed { Json::Obj(pairs) => pairs, _ => return Err("سجل الحزم غير صالح".to_string()) };
    match field(&pairs, "schema") {
        Some(Json::Num(value)) if *value == 1.0 => {}
        _ => return Err("سجل الحزم غير صالح: مخطط غير مدعوم".to_string()),
    }
    let items = match field(&pairs, "packages") {
        Some(Json::Arr(items)) => items,
        _ => return Err("سجل الحزم غير صالح: لا حزم فيه".to_string()),
    };
    let mut packages = Vec::new();
    for item in items {
        let item_pairs = match item { Json::Obj(pairs) => pairs, _ => return Err("سجل الحزم غير صالح: حزمة غير مقروءة".to_string()) };
        let size = match field(item_pairs, "size") {
            Some(Json::Num(value)) if *value >= 0.0 => *value as u64,
            _ => return Err("سجل الحزم غير صالح: حجم حزمة مفقود".to_string()),
        };
        let kind = text_field(item_pairs, "kind").ok_or_else(|| "سجل الحزم غير صالح: نوع حزمة مفقود".to_string())?;
        if !matches!(kind.as_str(), "commands" | "tool" | "data" | "code") {
            return Err(format!("سجل الحزم غير صالح: نوع حزمة مرفوض {}", kind));
        }
        let license = match text_field(item_pairs, "license") {
            Some(value) => value,
            None if matches!(kind.as_str(), "data" | "code") => {
                return Err("سجل الحزم غير صالح: ترخيص حزمة جديدة مفقود".to_string());
            }
            None => "غير معروف".to_string(),
        };
        let name = text_field(item_pairs, "name").ok_or_else(|| "سجل الحزم غير صالح: اسم حزمة مفقود".to_string())?;
        if packages.iter().any(|package: &RegistryPackage| package.name == name && package.kind == kind) {
            return Err(format!("سجل الحزم غير صالح: حزمة مكررة {}", name));
        }
        packages.push(RegistryPackage {
            name,
            kind,
            version: text_field(item_pairs, "version").ok_or_else(|| "سجل الحزم غير صالح: نسخة حزمة مفقودة".to_string())?,
            size,
            sha256: text_field(item_pairs, "sha256").ok_or_else(|| "سجل الحزم غير صالح: بصمة حزمة مفقودة".to_string())?.to_ascii_lowercase(),
            url: text_field(item_pairs, "url").ok_or_else(|| "سجل الحزم غير صالح: رابط حزمة مفقود".to_string())?,
            license,
            signature: text_field(item_pairs, "signature"),
            executable: bool_field(item_pairs, "executable"),
            library: bool_field(item_pairs, "library"),
        });
    }
    if packages.is_empty() { return Err("سجل الحزم غير صالح: لا حزم فيه".to_string()); }
    Ok(packages)
}

pub fn code_carrying(package: &RegistryPackage) -> bool {
    package.kind == "code" || package.executable || package.library
}

pub fn signature_gate(package: &RegistryPackage) -> Result<(), String> {
    if !code_carrying(package) {
        return Ok(());
    }
    match &package.signature {
        None => Err(format!("حزمة {} تحمل كودا تنفيذيا ولا توقيع لها، فرُفضت قبل أي تنزيل أو تأكيد حتى يتوفر التوقيع والتحقق منه، ولم يتغير شيء", package.name)),
        Some(_) => Err(format!("حزمة {} تحمل كودا تنفيذيا وتوقيعها موجود، لكن التحقق من التوقيع غير متاح بعد، فرُفضت قبل أي تنزيل أو تأكيد حتى يتوفر التحقق، ولم يتغير شيء", package.name)),
    }
}

pub fn registry_counts(packages: &[RegistryPackage]) -> (usize, usize, usize) {
    let mut distinct: Vec<(&str, &str)> = Vec::new();
    for package in packages {
        let key = (package.sha256.as_str(), package.url.as_str());
        if !distinct.contains(&key) {
            distinct.push(key);
        }
    }
    (packages.len(), distinct.len(), packages.len())
}

fn registry_counts_text(packages: &[RegistryPackage]) -> String {
    let (entries, packs, names) = registry_counts(packages);
    format!("{} مدخلات: {} حزم و{} أسماء في السجل", arabic_number(&entries.to_string()), arabic_number(&packs.to_string()), arabic_number(&names.to_string()))
}

fn code_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".so", ".dll", ".dylib", ".exe", ".com", ".elf", ".o", ".a", ".dex", ".class", ".wasm", ".bin"]
        .iter().any(|ext| lower.ends_with(ext) || lower.contains(&format!("{}.", ext)))
}

fn code_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x7f, b'E', b'L', b'F'])
        || bytes.starts_with(b"MZ")
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xce])
        || bytes.starts_with(&[0xce, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xcf])
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
        || bytes.starts_with(b"\0asm")
}

fn read_u16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]) as usize)
}

fn read_u32(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?, *bytes.get(at + 2)?, *bytes.get(at + 3)?]) as usize)
}

pub fn scan_archive_content(bytes: &[u8]) -> Result<(), String> {
    scan_archive_content_depth(bytes, 0)
}

fn scan_archive_content_depth(bytes: &[u8], depth: usize) -> Result<(), String> {
    if code_magic(bytes) {
        return Err("رُفضت الحزمة: محتواها كود تنفيذي بلا توقيع متحقق منه، مهما قال حقل النوع، ولم يتغير شيء".to_string());
    }
    if depth > 2 || bytes.len() < 22 {
        return Ok(());
    }
    let mut eocd = None;
    for at in (0..=bytes.len() - 22).rev() {
        if bytes[at..].starts_with(b"PK\x05\x06") {
            eocd = Some(at);
            break;
        }
    }
    let Some(eocd) = eocd else { return Ok(()) };
    let Some(count) = read_u16(bytes, eocd + 10) else { return Ok(()) };
    let Some(mut at) = read_u32(bytes, eocd + 16) else { return Ok(()) };
    for _ in 0..count {
        if !bytes.get(at..).map(|rest| rest.starts_with(b"PK\x01\x02")).unwrap_or(false) {
            return Err("رُفضت الحزمة: أرشيفها غير مقروء للفحص، ولم يتغير شيء".to_string());
        }
        let method = read_u16(bytes, at + 10).unwrap_or(0);
        let compressed = read_u32(bytes, at + 20).unwrap_or(0);
        let name_len = read_u16(bytes, at + 28).unwrap_or(0);
        let extra_len = read_u16(bytes, at + 30).unwrap_or(0);
        let comment_len = read_u16(bytes, at + 32).unwrap_or(0);
        let local = read_u32(bytes, at + 42).unwrap_or(0);
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name_len).unwrap_or(&[])).into_owned();
        if code_extension(&name) {
            return Err(format!("رُفضت الحزمة: فيها ملف كود {} بلا توقيع متحقق منه، مهما قال حقل النوع، ولم يتغير شيء", name));
        }
        if bytes.get(local..).map(|rest| rest.starts_with(b"PK\x03\x04")).unwrap_or(false) {
            let local_name = read_u16(bytes, local + 26).unwrap_or(0);
            let local_extra = read_u16(bytes, local + 28).unwrap_or(0);
            let start = local + 30 + local_name + local_extra;
            if let Some(data) = bytes.get(start..start + compressed) {
                let plain = match method {
                    0 => Some(data.to_vec()),
                    8 => crate::network::inflate(data).ok(),
                    _ => None,
                };
                match plain {
                    Some(plain) => scan_archive_content_depth(&plain, depth + 1)?,
                    None => return Err(format!("رُفضت الحزمة: تعذر فحص محتوى {}، ولم يتغير شيء", name)),
                }
            }
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    Ok(())
}

fn json_escape(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn serialize_registry(packages: &[RegistryPackage]) -> String {
    let items = packages.iter().map(|package| {
        let signature = match &package.signature {
            Some(value) => format!(",\"signature\":\"{}\"", json_escape(value)),
            None => String::new(),
        };
        format!("{{\"name\":\"{}\",\"kind\":\"{}\",\"version\":\"{}\",\"size\":{},\"sha256\":\"{}\",\"url\":\"{}\",\"license\":\"{}\",\"executable\":{},\"library\":{}{}}}",
            json_escape(&package.name), json_escape(&package.kind), json_escape(&package.version),
            package.size, json_escape(&package.sha256), json_escape(&package.url),
            json_escape(&package.license), package.executable, package.library, signature)
    }).collect::<Vec<_>>().join(",");
    format!("{{\"schema\":1,\"packages\":[{}]}}\n", items)
}

fn recorded_packages_from(path: &Path) -> Vec<RegistryPackage> {
    std::fs::read(path).ok().and_then(|bytes| parse_registry(&bytes).ok()).unwrap_or_default()
}

pub fn recorded_packages() -> Vec<RegistryPackage> {
    recorded_packages_from(&record_path())
}

pub fn recorded_tool_package(name: &str) -> Option<RegistryPackage> {
    recorded_packages().into_iter().find(|package| package.kind == "tool" && package.name == name)
}

pub fn tool_availability_text(name: &str, recorded: &[RegistryPackage]) -> String {
    if let Some(package) = recorded.iter().find(|package| package.kind == "tool" && package.name == name) {
        return match signature_gate(package) {
            Ok(()) => format!("حزمة قابلة للتنزيل في سجل الحزم: نسخة {}، {}، الترخيص: {}، اكتب: ثبت {}", package.version, bytes_text(package.size), package.license, name),
            Err(error) => format!("حزمة في سجل الحزم لكنها مرفوضة: {}", error),
        };
    }
    if name == "بايثون" {
        return format!("حزمة قابلة للتنزيل في سجل الحزم: نسخة {}، {}، الترخيص: PSF-2.0، اكتب: ثبت بايثون", crate::python::PYTHON_PACKAGE_VERSION, bytes_text(crate::python::PYTHON_PACKAGE_SIZE));
    }
    "غير متاحة للتنزيل: لا حزمة arm64 مشروعة بعد في سجل الحزم لهذه الأداة".to_string()
}

#[derive(Clone, Debug, Default)]
pub struct RegistryDiff {
    pub added: Vec<RegistryPackage>,
    pub changed: Vec<(RegistryPackage, RegistryPackage)>,
    pub removed: Vec<RegistryPackage>,
}

pub fn diff_registry(old: &[RegistryPackage], new: &[RegistryPackage]) -> RegistryDiff {
    let mut diff = RegistryDiff::default();
    for package in new {
        match old.iter().find(|item| item.name == package.name && item.kind == package.kind) {
            None => diff.added.push(package.clone()),
            Some(previous) if previous.version != package.version || previous.size != package.size
                || previous.sha256 != package.sha256 || previous.url != package.url
                || previous.license != package.license || previous.signature != package.signature
                || previous.executable != package.executable || previous.library != package.library => {
                diff.changed.push((previous.clone(), package.clone()));
            }
            Some(_) => {}
        }
    }
    for package in old {
        if !new.iter().any(|item| item.name == package.name && item.kind == package.kind) {
            diff.removed.push(package.clone());
        }
    }
    diff
}

fn package_line(prefix: &str, package: &RegistryPackage) -> String {
    let gate = match signature_gate(package) {
        Ok(()) => String::new(),
        Err(error) => format!("، مرفوضة عند التثبيت: {}", error),
    };
    format!("{}: {} ({}) نسخة {}، {}، الترخيص: {}{}\n", prefix, package.name, package.kind, package.version, bytes_text(package.size), package.license, gate)
}

fn save_registry_record_to(path: &Path, packages: &[RegistryPackage]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("تعذر تجهيز مجلد الحزم: {}", crate::error::io_error_arabic(&error)))?;
    }
    let previous = std::fs::read(path).ok();
    let restore = |path: &Path, previous: &Option<Vec<u8>>| {
        match previous {
            Some(bytes) => { let _ = crate::install::write_atomic(path, bytes); }
            None => { let _ = std::fs::remove_file(path); }
        }
    };
    if let Err(error) = crate::install::write_atomic(path, serialize_registry(packages).as_bytes()) {
        restore(path, &previous);
        return Err(format!("تعذر حفظ سجل الحزم، وتُراجع عن السجل السابق: {}", crate::error::io_error_arabic(&error)));
    }
    let verified = std::fs::read(path).ok().and_then(|bytes| parse_registry(&bytes).ok());
    match verified {
        Some(saved) if saved.len() == packages.len() => Ok(()),
        _ => {
            restore(path, &previous);
            Err("فشل التحقق من سجل الحزم المحفوظ، وتُراجع عن السجل السابق ولم يتغير شيء".to_string())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn update_registry_from(url: &str, path: &Path, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let dir = path.parent().map(|parent| parent.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let stage = stage_start_total(emit, 1, 3, "قراءة سجل الحزم");
    emit("\n");
    let packages = fetch_registry_from(url, &dir, emit)?;
    stage_done(emit, stage, &registry_counts_text(&packages));
    let stage = stage_start_total(emit, 2, 3, "مقارنة سجل الحزم بالسجل المحلي");
    emit("\n");
    let recorded = recorded_packages_from(path);
    let diff = diff_registry(&recorded, &packages);
    for package in &diff.added { emit(&package_line("حزمة جديدة", package)); }
    for (previous, package) in &diff.changed {
        emit(&format!("حزمة متغيرة: {} ({}) من نسخة {} إلى نسخة {}، {}، الترخيص: {}\n", package.name, package.kind, previous.version, package.version, bytes_text(package.size), package.license));
    }
    for package in &diff.removed { emit(&package_line("حزمة محذوفة من السجل", package)); }
    if diff.added.is_empty() && diff.changed.is_empty() && diff.removed.is_empty() {
        emit("لا حزم جديدة أو متغيرة أو محذوفة في سجل الحزم.\n");
    }
    stage_done(emit, stage, &format!("{} جديدة، {} متغيرة، {} محذوفة", arabic_number(&diff.added.len().to_string()), arabic_number(&diff.changed.len().to_string()), arabic_number(&diff.removed.len().to_string())));
    let stage = stage_start_total(emit, 3, 3, "حفظ سجل الحزم المحلي");
    save_registry_record_to(path, &packages)?;
    stage_done(emit, stage, "حُفظ السجل المحلي وتحقق منه، والرجوع محفوظ عند الفشل");
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn update_registry_staged(_emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    Err(wasm_unsupported())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn update_registry_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    update_registry_from(&registry_url(), &record_path(), emit)
}

#[cfg(not(target_arch = "wasm32"))]
fn registry_package_named(name: &str, emit: &mut dyn FnMut(&str)) -> Result<RegistryPackage, String> {
    let packages = fetch_registry(emit)?;
    packages.into_iter().find(|package| package.name == name)
        .ok_or_else(|| format!("لا حزمة باسم {} في سجل الحزم، ولم يتغير شيء", name))
}

#[cfg(target_arch = "wasm32")]
pub fn registry_package_plan_staged(_name: &str, _emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    Err(wasm_unsupported())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn registry_package_plan_staged(name: &str, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    registry_package_plan_from(name, &registry_url(), &packs_dir(), emit)
}

#[cfg(not(target_arch = "wasm32"))]
fn registry_package_plan_from(name: &str, url: &str, dir: &Path, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let stage = stage_start(emit, 1, "قراءة قوائم الحزم");
    emit("\n");
    let packages = fetch_registry_from(url, dir, emit)?;
    let package = packages.into_iter().find(|package| package.name == name)
        .ok_or_else(|| format!("لا حزمة باسم {} في سجل الحزم، ولم يتغير شيء", name))?;
    stage_done(emit, stage, &format!("حزمة {} ({}) في السجل", package.name, package.kind));
    if package.kind == "commands" {
        return Err("بيانات الأوامر تُحدَّث بأمر: حدث أوامر، ولم يتغير شيء".to_string());
    }
    signature_gate(&package)?;
    let stage = stage_start(emit, 2, "بناء شجرة التبعيات");
    stage_done(emit, stage, "لا تبعيات مسجلة لهذه الحزمة");
    let stage = stage_start(emit, 3, "قراءة معلومات الحالة");
    stage_done(emit, stage, &format!("الترخيص: {}", package.license));
    let stage = stage_start(emit, 4, "الخطة والحجم");
    stage_done(emit, stage, &format!("حزمة جديدة: {} نسخة {}، حجم التنزيل: {}، والتثبيت تنزيل وتسجيل فقط لا تشغيل حتى يثبت التشغيل على الجهاز", package.name, package.version, bytes_text(package.size)));
    emit(&format!("[{}/{}] التأكيد: هل تريد الاستمرار؟ [ن/ل] ", arabic_number("5"), arabic_number("11")));
    Ok(())
}

fn safe_file_stem(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect()
}

#[cfg(target_arch = "wasm32")]
pub fn registry_package_install_staged(_name: &str, _emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    Err(wasm_unsupported())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn registry_package_install_staged(name: &str, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let total = std::time::Instant::now();
    let package = registry_package_named(name, &mut |_| {})?;
    if package.kind == "commands" {
        return Err("بيانات الأوامر تُحدَّث بأمر: حدث أوامر، ولم يتغير شيء".to_string());
    }
    signature_gate(&package)?;
    std::fs::create_dir_all(packs_dir()).map_err(|error| format!("تعذر تجهيز مجلد الحزم: {}", crate::error::io_error_arabic(&error)))?;
    let staging = packs_dir().join(format!("package-staging-{}.bin", std::process::id()));
    let result = install_registry_package(&package, &staging, total, emit);
    if result.is_err() { let _ = std::fs::remove_file(&staging); }
    result
}

#[cfg(not(target_arch = "wasm32"))]
fn install_registry_package(package: &RegistryPackage, staging: &Path, total: std::time::Instant, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let stage = stage_start(emit, 6, "جلب الحزم");
    emit("\n");
    let downloaded = fetch_to_file(&package.url, staging, Some(package.size), emit)?;
    if downloaded != package.size {
        return Err(format!("حجم الحزمة المنزلة {} لا يطابق الحجم المعلن {}، وتُراجع عن التثبيت", bytes_text(downloaded), bytes_text(package.size)));
    }
    stage_done(emit, stage, &format!("نُزّلت {}", bytes_text(downloaded)));
    let stage = stage_start(emit, 7, "التحقق من البصمة");
    let bytes = std::fs::read(staging).map_err(|error| format!("تعذر قراءة الحزمة للتحقق: {}", crate::error::io_error_arabic(&error)))?;
    if crate::crypto::sha256_hex(&bytes) != package.sha256 {
        return Err("فشل التحقق من بصمة الحزمة، وتُراجع عن التثبيت ولم يتغير شيء".to_string());
    }
    stage_done(emit, stage, "البصمة مطابقة");
    let stage = stage_start(emit, 8, "فحص محتوى الحزمة");
    scan_archive_content(&bytes)?;
    stage_done(emit, stage, "المحتوى نفسه بلا كود تنفيذي، لا حقل النوع وحده");
    let stage = stage_start(emit, 9, "تجهيز الحزم");
    let target = packs_dir().join(format!("{}-{}.pack", safe_file_stem(&package.name), safe_file_stem(&package.version)));
    stage_done(emit, stage, &format!("الهدف: {}", target.display()));
    let stage = stage_start(emit, 10, "التسجيل والتحقق");
    crate::install::write_atomic(&target, &bytes).map_err(|error| format!("تعذر تسجيل الحزمة: {}", crate::error::io_error_arabic(&error)))?;
    let saved = std::fs::read(&target).map_err(|error| format!("تعذر قراءة الحزمة المسجلة: {}", crate::error::io_error_arabic(&error)))?;
    if crate::crypto::sha256_hex(&saved) != package.sha256 {
        let _ = std::fs::remove_file(&target);
        return Err("فشل اختبار الحزمة المسجلة، وتُراجع عن التثبيت".to_string());
    }
    let record = packs_dir().join(format!("{}.record.json", safe_file_stem(&package.name)));
    crate::install::write_atomic(&record, serialize_registry(std::slice::from_ref(package)).as_bytes())
        .map_err(|error| format!("تعذر تسجيل بيانات الحزمة: {}", crate::error::io_error_arabic(&error)))?;
    let _ = std::fs::remove_file(staging);
    stage_done(emit, stage, "سُجلت الحزمة وتحقق من بصمتها");
    let stage = stage_start(emit, 11, "الاكتمال");
    stage_done(emit, stage, &format!("زمن التثبيت الكلي {}", elapsed_text(total)));
    emit(&format!("نُزّلت وسُجلت حزمة {} نسخة {} في {}، الترخيص: {}. التسجيل تنزيل وحفظ فقط، ولا تُشغَّل الحزمة حتى يثبت تشغيلها على الجهاز.\n", package.name, package.version, target.display(), package.license));
    Ok(())
}

#[derive(Clone, Debug)]
pub struct PackAlias { pub name: String, pub target: String }

#[derive(Clone, Debug)]
pub struct CommandPack { pub version: u64, pub aliases: Vec<PackAlias> }

fn known_target(target: &str) -> bool {
    KNOWN_TARGETS.contains(&target) || crate::python::TOOL_NAMES.contains(&target) || crate::features::is_feature(target)
}

fn parse_pack(bytes: &[u8]) -> Result<CommandPack, String> {
    let text = String::from_utf8_lossy(bytes);
    let parsed = parse_json(text.trim()).map_err(|_| "حزمة الأوامر غير صالحة".to_string())?;
    let pairs = match parsed { Json::Obj(pairs) => pairs, _ => return Err("حزمة الأوامر غير صالحة".to_string()) };
    for (key, _) in &pairs {
        if !matches!(key.as_str(), "schema" | "pack_version" | "commands") {
            return Err(format!("حزمة الأوامر غير صالحة: حقل مرفوض {}", key));
        }
    }
    match field(&pairs, "schema") {
        Some(Json::Num(value)) if *value == 1.0 => {}
        _ => return Err("حزمة الأوامر غير صالحة: مخطط غير مدعوم".to_string()),
    }
    let version = match field(&pairs, "pack_version") {
        Some(Json::Num(value)) if *value >= 1.0 => *value as u64,
        _ => return Err("حزمة الأوامر غير صالحة: نسخة مفقودة".to_string()),
    };
    let items = match field(&pairs, "commands") {
        Some(Json::Arr(items)) => items,
        _ => return Err("حزمة الأوامر غير صالحة: لا أوامر فيها".to_string()),
    };
    if items.len() > 2000 { return Err("حزمة الأوامر غير صالحة: أوامر أكثر من الحد".to_string()); }
    let mut aliases = Vec::new();
    for item in items {
        let item_pairs = match item { Json::Obj(pairs) => pairs, _ => return Err("حزمة الأوامر غير صالحة: أمر غير مقروء".to_string()) };
        for (key, _) in item_pairs {
            if !matches!(key.as_str(), "kind" | "name" | "target" | "help_ar" | "help_en") {
                return Err(format!("حزمة الأوامر غير صالحة: حقل مرفوض {}", key));
            }
        }
        let kind = text_field(item_pairs, "kind").ok_or_else(|| "حزمة الأوامر غير صالحة: نوع أمر مفقود".to_string())?;
        if !matches!(kind.as_str(), "tool" | "repl" | "phrase" | "alias") {
            return Err(format!("حزمة الأوامر غير صالحة: نوع مرفوض {}", kind));
        }
        let name = text_field(item_pairs, "name").ok_or_else(|| "حزمة الأوامر غير صالحة: اسم أمر مفقود".to_string())?;
        let target = text_field(item_pairs, "target").ok_or_else(|| "حزمة الأوامر غير صالحة: هدف أمر مفقود".to_string())?;
        if aliases.iter().any(|alias: &PackAlias| alias.name == name) {
            return Err(format!("حزمة الأوامر غير صالحة: اسم مكرر {}", name));
        }
        if kind == "alias" && !known_target(&target) {
            return Err(format!("حزمة الأوامر غير صالحة: هدف غير معروف {}", target));
        }
        if kind == "alias" { aliases.push(PackAlias { name, target }); }
    }
    Ok(CommandPack { version, aliases })
}

pub fn active_pack() -> Option<CommandPack> {
    parse_pack(&std::fs::read(active_path()).ok()?).ok()
}

pub fn resolve_alias(line: &str) -> Option<String> {
    let pack = active_pack()?;
    let mut current = line.trim().to_string();
    for _ in 0..4 {
        let mut matched: Option<&PackAlias> = None;
        for alias in &pack.aliases {
            if current == alias.name || current.strip_prefix(&alias.name).map(|rest| rest.starts_with(char::is_whitespace)).unwrap_or(false) {
                if matched.map(|best| alias.name.len() > best.name.len()).unwrap_or(true) {
                    matched = Some(alias);
                }
            }
        }
        let alias = matched?;
        let rest = current[alias.name.len()..].trim_start();
        let rewritten = if rest.is_empty() { alias.target.clone() } else { format!("{} {}", alias.target, rest) };
        if rewritten == current { return None; }
        current = rewritten;
        let two = current.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        if known_target(&two) || known_target(current.split_whitespace().next().unwrap_or("")) {
            return Some(current);
        }
    }
    Some(current)
}

fn version_number(version: &str) -> u64 {
    version.trim().trim_start_matches('v').parse::<u64>().unwrap_or(0)
}

#[cfg(not(target_arch = "wasm32"))]
fn commands_package(packages: &[RegistryPackage]) -> Result<RegistryPackage, String> {
    packages.iter().find(|package| package.kind == "commands").cloned()
        .ok_or_else(|| "سجل الحزم لا يحتوي حزمة أوامر".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn update_plan_staged(_emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    Err(wasm_unsupported())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn update_plan_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let stage = stage_start(emit, 1, "قراءة قوائم الحزم");
    emit("\n");
    let packages = fetch_registry(emit)?;
    stage_done(emit, stage, &registry_counts_text(&packages));
    let package = commands_package(&packages)?;
    let stage = stage_start(emit, 2, "بناء شجرة التبعيات");
    stage_done(emit, stage, "لا تبعيات، حزمة بيانات أوامر واحدة لا تحمل كودا");
    let stage = stage_start(emit, 3, "قراءة معلومات الحالة");
    let active_version = active_pack().map(|pack| pack.version).unwrap_or(1);
    stage_done(emit, stage, &format!("بيانات الأوامر الحالية نسخة {}، نسخة الترمنال لا تتغير", arabic_number(&active_version.to_string())));
    let stage = stage_start(emit, 4, "الخطة والحجم");
    let new_version = version_number(&package.version);
    if new_version <= active_version {
        stage_done(emit, stage, &format!("لا تحديث أحدث: السجل نسخة {}", arabic_number(&new_version.to_string())));
        return Err("بيانات الأوامر محدثة بالفعل، ولم يتغير شيء.".to_string());
    }
    stage_done(emit, stage, &format!("حزمة بيانات جديدة: أسماء على أوامر مدمجة، نسخة {}، حجم التنزيل: {}، بلا كود وبلا ميزات جديدة وبلا تحديث الترمنال كله", arabic_number(&new_version.to_string()), bytes_text(package.size)));
    emit(&format!("[{}/{}] التأكيد: هل تريد الاستمرار؟ [ن/ل] ", arabic_number("5"), arabic_number("11")));
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn update_install_staged(_emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    Err(wasm_unsupported())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn update_install_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let total = std::time::Instant::now();
    let packages = fetch_registry(&mut |_| {})?;
    let package = commands_package(&packages)?;
    let active_version = active_pack().map(|pack| pack.version).unwrap_or(1);
    if version_number(&package.version) <= active_version {
        return Err("بيانات الأوامر محدثة بالفعل، ولم يتغير شيء.".to_string());
    }
    if package.size > MAX_PACK_BYTES {
        return Err("حزمة الأوامر أكبر من الحد، ولم يتغير شيء.".to_string());
    }
    std::fs::create_dir_all(packs_dir()).map_err(|error| format!("تعذر تجهيز مجلد الحزم: {}", crate::error::io_error_arabic(&error)))?;
    let staging = packs_dir().join(format!("commands-staging-{}.json", std::process::id()));
    let result = install_pack(&package, &staging, total, emit);
    if result.is_err() { let _ = std::fs::remove_file(&staging); }
    result
}

#[cfg(not(target_arch = "wasm32"))]
fn install_pack(package: &RegistryPackage, staging: &Path, total: std::time::Instant, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    std::fs::create_dir_all(packs_dir()).map_err(|error| format!("تعذر تجهيز مجلد الحزم: {}", crate::error::io_error_arabic(&error)))?;
    let stage = stage_start(emit, 6, "جلب الحزم");
    emit("\n");
    let downloaded = fetch_to_file(&package.url, staging, Some(package.size), emit)?;
    if downloaded != package.size {
        return Err(format!("حجم الحزمة المنزلة {} لا يطابق الحجم المعلن {}، وتُراجع عن التحديث", bytes_text(downloaded), bytes_text(package.size)));
    }
    stage_done(emit, stage, &format!("نُزّلت {}", bytes_text(downloaded)));
    let stage = stage_start(emit, 7, "التحقق من البصمة");
    let bytes = std::fs::read(staging).map_err(|error| format!("تعذر قراءة الحزمة للتحقق: {}", crate::error::io_error_arabic(&error)))?;
    if crate::crypto::sha256_hex(&bytes) != package.sha256 {
        return Err("فشل التحقق من بصمة الحزمة، وتُراجع عن التحديث ولم يتغير شيء".to_string());
    }
    stage_done(emit, stage, "البصمة مطابقة");
    let stage = stage_start(emit, 8, "فحص محتوى الحزمة");
    scan_archive_content(&bytes)?;
    let pack = parse_pack(&bytes)?;
    if pack.version != version_number(&package.version) {
        return Err("نسخة الحزمة لا تطابق السجل، وتُراجع عن التحديث".to_string());
    }
    stage_done(emit, stage, &format!("{} أسماء جديدة على أوامر مدمجة، الحزمة بيانات فقط بلا كود، {} على القرص", arabic_number(&pack.aliases.len().to_string()), bytes_text(bytes.len() as u64)));
    let stage = stage_start(emit, 9, "تجهيز الحزم");
    let active = active_path();
    let previous = previous_path();
    let had_previous = active.exists();
    if had_previous {
        let old = std::fs::read(&active).map_err(|error| format!("تعذر حفظ الحزمة السابقة: {}", crate::error::io_error_arabic(&error)))?;
        crate::install::write_atomic(&previous, &old).map_err(|error| format!("تعذر حفظ الحزمة السابقة: {}", crate::error::io_error_arabic(&error)))?;
    }
    stage_done(emit, stage, if had_previous { "الحزمة السابقة محفوظة للرجوع" } else { "لا حزمة سابقة، الأوامر المدمجة هي الرجوع" });
    let stage = stage_start(emit, 10, "التسجيل والتحقق");
    crate::install::write_atomic(&active, &bytes).map_err(|error| format!("تعذر تسجيل حزمة الأوامر: {}", crate::error::io_error_arabic(&error)))?;
    let saved = std::fs::read(&active).map_err(|error| format!("تعذر قراءة حزمة الأوامر المسجلة: {}", crate::error::io_error_arabic(&error)))?;
    if crate::crypto::sha256_hex(&saved) != package.sha256 || parse_pack(&saved).is_err() {
        if had_previous {
            if let Ok(old) = std::fs::read(&previous) { let _ = crate::install::write_atomic(&active, &old); }
        } else {
            let _ = std::fs::remove_file(&active);
        }
        return Err("فشل اختبار حزمة الأوامر المسجلة، وتُراجع عن التحديث".to_string());
    }
    let _ = std::fs::remove_file(staging);
    stage_done(emit, stage, "سُجلت وتحقق منها، الأسماء الجديدة متاحة من الموجه التالي");
    let stage = stage_start(emit, 11, "الاكتمال");
    stage_done(emit, stage, &format!("زمن التحديث الكلي {}", elapsed_text(total)));
    emit(&format!("حُدّثت بيانات الأوامر إلى نسخة {} بتنزيل {} فقط: أسماء على أوامر مدمجة، بلا كود وبلا ميزات جديدة، ونسخة الترمنال لم تتغير ولم يُستبدل التطبيق.\n", arabic_number(&pack.version.to_string()), bytes_text(package.size)));
    Ok(())
}

pub fn rollback_commands() -> Result<String, String> {
    let active = active_path();
    let previous = previous_path();
    if previous.exists() {
        let bytes = std::fs::read(&previous).map_err(|error| format!("تعذر قراءة الحزمة السابقة: {}", crate::error::io_error_arabic(&error)))?;
        let pack = parse_pack(&bytes)?;
        crate::install::write_atomic(&active, &bytes).map_err(|error| format!("تعذر الرجوع بالحزمة: {}", crate::error::io_error_arabic(&error)))?;
        let _ = std::fs::remove_file(&previous);
        return Ok(format!("رجعت بيانات الأوامر إلى نسخة {}، ونسخة الترمنال لم تتغير.\n", arabic_number(&pack.version.to_string())));
    }
    if active.exists() {
        std::fs::remove_file(&active).map_err(|error| format!("تعذر حذف حزمة الأوامر: {}", crate::error::io_error_arabic(&error)))?;
        return Ok("رجعت بيانات الأوامر إلى المدمجة في الترمنال، ونسخة الترمنال لم تتغير.\n".to_string());
    }
    Ok("لا حزمة بيانات أوامر منزلة، الأسماء المدمجة هي الحالية.\n".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn registry_list_staged(_emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    Err(wasm_unsupported())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn registry_list_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let stage = stage_start(emit, 1, "قراءة قوائم الحزم");
    emit("\n");
    let packages = fetch_registry(emit)?;
    stage_done(emit, stage, &registry_counts_text(&packages));
    for package in &packages {
        emit(&package_line(&format!("{} — {}", package.name, package.kind), package));
    }
    emit("ثبّت أداة بأمر: ثبت <اسم الأداة>، وحدّث بيانات الأوامر بأمر: حدث أوامر (أسماء على أوامر مدمجة، بلا كود)\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_json(version: u64) -> Vec<u8> {
        format!("{{\"schema\":1,\"pack_version\":{},\"commands\":[{{\"kind\":\"alias\",\"name\":\"قائمة أدوات\",\"target\":\"أدوات\"}}]}}", version).into_bytes()
    }

    #[test]
    fn pack_validation_rejects_code_and_unknown_target() {
        assert!(parse_pack(&pack_json(2)).is_ok());
        let code = br#"{"schema":1,"pack_version":2,"commands":[{"kind":"alias","name":"x","target":"tools","code":"rm"}]}"#;
        assert!(parse_pack(code).is_err());
        let unknown = "{\"schema\":1,\"pack_version\":2,\"commands\":[{\"kind\":\"alias\",\"name\":\"جديد\",\"target\":\"غير_موجود\"}]}";
        assert!(parse_pack(unknown.as_bytes()).is_err());
    }

    #[test]
    fn registry_parse_requires_checksum() {
        let good = br#"{"schema":1,"packages":[{"name":"commands","kind":"commands","version":"2","size":10,"sha256":"abc","url":"https://example.invalid/c.json"}]}"#;
        assert_eq!(parse_registry(good).unwrap().len(), 1);
        let bad = br#"{"schema":1,"packages":[{"name":"commands","kind":"commands","version":"2","size":10,"url":"https://example.invalid/c.json"}]}"#;
        assert!(parse_registry(bad).is_err());
    }

    fn registry_package(name: &str, kind: &str, version: &str) -> RegistryPackage {
        RegistryPackage {
            name: name.to_string(), kind: kind.to_string(), version: version.to_string(),
            size: 10, sha256: "a".repeat(64), url: "https://example.invalid/p.bin".to_string(),
            license: "MIT".to_string(), signature: None, executable: false, library: false,
        }
    }

    #[test]
    fn registry_diff_new_changed_removed() {
        let old = vec![registry_package("أوامر", "commands", "2"), registry_package("قديمة", "data", "1")];
        let mut changed = registry_package("أوامر", "commands", "3");
        changed.size = 20;
        let new = vec![changed, registry_package("بايثون", "tool", "3.13.16")];
        let diff = diff_registry(&old, &new);
        assert_eq!(diff.added.len(), 1);
        assert_eq!(diff.added[0].name, "بايثون");
        assert_eq!(diff.changed.len(), 1);
        assert_eq!(diff.changed[0].0.version, "2");
        assert_eq!(diff.changed[0].1.version, "3");
        assert_eq!(diff.removed.len(), 1);
        assert_eq!(diff.removed[0].name, "قديمة");
    }

    #[test]
    fn license_parse_present_missing_and_required_for_new_kinds() {
        let with_license = br#"{"schema":1,"packages":[{"name":"data-pack","kind":"data","version":"1","size":10,"sha256":"abc","url":"https://example.invalid/d.bin","license":"CC0-1.0"}]}"#;
        assert_eq!(parse_registry(with_license).unwrap()[0].license, "CC0-1.0");
        let old_manifest = br#"{"schema":1,"packages":[{"name":"commands","kind":"commands","version":"2","size":10,"sha256":"abc","url":"https://example.invalid/c.json"}]}"#;
        assert_eq!(parse_registry(old_manifest).unwrap()[0].license, "غير معروف");
        let new_kind_without_license = br#"{"schema":1,"packages":[{"name":"data-pack","kind":"data","version":"1","size":10,"sha256":"abc","url":"https://example.invalid/d.bin"}]}"#;
        assert!(parse_registry(new_kind_without_license).is_err());
    }

    #[test]
    fn embedded_manifest_checksum_rejects_tamper() {
        let live = r#"{"packages": [{"kind": "commands", "name": "أوامر", "sha256": "a301b5301d08857e3c88a2dc8654c6b3c53c3643b10689d1a18a1dde10c999dd", "size": 4744, "url": "https://niva-downloads.pages.dev/command-pack/commands-v2.json", "version": "2"}, {"kind": "tool", "name": "بايثون", "sha256": "ef112c1bcbb09b1d894e9b37e100631941b2b48e11eaa1b3ace860ce2359f4e3", "size": 8733568, "url": "https://niva-downloads.pages.dev/tools/python-3.13.16-android-arm64.zip", "version": "3.13.16"}, {"kind": "tool", "license": "MIT", "name": "لوا", "sha256": "5bb769b64e1837d9419e40f0808180afe277e066c798c6aa43d5e6b398c96b6c", "size": 120193, "url": "https://niva-downloads.pages.dev/tools/lua-5.4.7-android-arm64.zip", "version": "5.4.7"}, {"kind": "tool", "license": "public-domain", "name": "إس-كيو-إل", "sha256": "8b581d611c9d1f7e962df10103e792844347c502bf32cb006f0ec975396eba5e", "size": 730968, "url": "https://niva-downloads.pages.dev/tools/sqlite-3.50.4-android-arm64.zip", "version": "3.50.4"}, {"kind": "tool", "license": "MIT", "name": "ج-ك-يو", "sha256": "b5fae4f9111f781b810d0992880ce1962f74a3dc7c3dc9d4375f3a28d618af32", "size": 363343, "url": "https://niva-downloads.pages.dev/tools/jq-1.8.1-android-arm64.zip", "version": "1.8.1"}, {"kind": "tool", "license": "BSD-2-Clause", "name": "زيب", "sha256": "e75f4fb669df2bbf42f8842355fabd3665b464c8c51a6f67d1e20060a07fd18c", "size": 362881, "url": "https://niva-downloads.pages.dev/tools/libarchive-3.8.4-android-arm64.zip", "version": "3.8.4"}, {"kind": "tool", "license": "BSD-2-Clause", "name": "فك-زيب", "sha256": "e75f4fb669df2bbf42f8842355fabd3665b464c8c51a6f67d1e20060a07fd18c", "size": 362881, "url": "https://niva-downloads.pages.dev/tools/libarchive-3.8.4-android-arm64.zip", "version": "3.8.4"}, {"kind": "tool", "license": "BSD-2-Clause", "name": "تار", "sha256": "e75f4fb669df2bbf42f8842355fabd3665b464c8c51a6f67d1e20060a07fd18c", "size": 362881, "url": "https://niva-downloads.pages.dev/tools/libarchive-3.8.4-android-arm64.zip", "version": "3.8.4"}], "schema": 1}"#.as_bytes();
        assert!(verify_registry_manifest(live).is_ok());
        let mut tampered = live.to_vec();
        tampered[20] ^= 1;
        assert!(verify_registry_manifest(&tampered).is_err());
        assert_eq!(REGISTRY_MANIFEST_SHA256.len(), 64);
    }

    #[test]
    fn registry_env_override_ignored_in_release_and_remote_checksum_always_applies() {
        assert_eq!(registry_url_from(Some("https://example.invalid/manifest.json".to_string()), false), REGISTRY_URL);
        assert_eq!(registry_url_from(Some("https://example.invalid/manifest.json".to_string()), true), "https://example.invalid/manifest.json");
        assert!(registry_requires_checksum(REGISTRY_URL));
        assert!(registry_requires_checksum("https://example.invalid/manifest.json"));
        assert!(registry_requires_checksum("http://example.invalid/manifest.json"));
        assert!(!registry_requires_checksum("/tmp/manifest.json"));
    }

    #[test]
    fn signature_gate_rejects_unsigned_and_unverifiable_code_packs() {
        assert!(signature_gate(&registry_package("أوامر", "commands", "2")).is_ok());
        assert!(signature_gate(&registry_package("بيانات", "data", "1")).is_ok());
        let code = registry_package("كود", "code", "1");
        assert!(signature_gate(&code).unwrap_err().contains("لا توقيع"));
        let mut tool = registry_package("أداة", "tool", "1");
        tool.executable = true;
        assert!(signature_gate(&tool).unwrap_err().contains("رُفضت قبل أي تنزيل أو تأكيد"));
        tool.signature = Some("sig".to_string());
        assert!(signature_gate(&tool).unwrap_err().contains("التحقق من التوقيع غير متاح بعد"));
        let mut data = registry_package("بيانات", "data", "1");
        data.library = true;
        assert!(signature_gate(&data).is_err());
    }

    #[test]
    fn registry_counts_entries_packages_names() {
        let mut a = registry_package("زيب", "tool", "1");
        a.sha256 = "x".to_string();
        let mut b = registry_package("فك-زيب", "tool", "1");
        b.sha256 = "x".to_string();
        let mut c = registry_package("تار", "tool", "1");
        c.sha256 = "x".to_string();
        let mut d = registry_package("لوا", "tool", "1");
        d.sha256 = "y".to_string();
        d.url = "https://example.invalid/lua.zip".to_string();
        assert_eq!(registry_counts(&[a, b, c, d]), (4, 2, 4));
    }

    #[test]
    fn content_gate_rejects_code_regardless_of_kind() {
        assert!(scan_archive_content(b"plain data").is_ok());
        assert!(scan_archive_content(&[0x7f, b'E', b'L', b'F', 2, 1]).is_err());
        fn stored_zip(name: &str, data: &[u8]) -> Vec<u8> {
            let mut out = Vec::new();
            let local_at = 0u32;
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);
            let central_at = out.len() as u32;
            out.extend_from_slice(b"PK\x01\x02");
            out.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&local_at.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            let central_len = out.len() as u32 - central_at;
            out.extend_from_slice(b"PK\x05\x06");
            out.extend_from_slice(&[0, 0, 0, 0, 1, 0, 1, 0]);
            out.extend_from_slice(&central_len.to_le_bytes());
            out.extend_from_slice(&central_at.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out
        }
        assert!(scan_archive_content(&stored_zip("notes.txt", b"hello")).is_ok());
        assert!(scan_archive_content(&stored_zip("libx.so", b"hello")).is_err());
        assert!(scan_archive_content(&stored_zip("data.bin.txt", &[0x7f, b'E', b'L', b'F'])).is_err());
        let data = registry_package("بيانات", "data", "1");
        assert!(signature_gate(&data).is_ok());
        assert!(scan_archive_content(&stored_zip("hidden", &[0x7f, b'E', b'L', b'F'])).is_err());
    }

    #[test]
    fn unavailable_tool_marking_and_downloadable_python() {
        let recorded = vec![registry_package("بايثون", "tool", "3.13.16")];
        assert!(tool_availability_text("بايثون", &recorded).contains("قابلة للتنزيل"));
        assert!(tool_availability_text("بايثون", &[]).contains("قابلة للتنزيل"));
        let unavailable = tool_availability_text("بات", &recorded);
        assert!(unavailable.contains("غير متاحة للتنزيل"), "got: {}", unavailable);
        assert!(unavailable.contains("لا حزمة arm64 مشروعة بعد"), "got: {}", unavailable);
    }

    #[test]
    fn registry_update_saves_record_and_reports_diff() {
        let dir = std::env::temp_dir().join(format!("niva-registry-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = dir.join("manifest.json");
        let record = dir.join("registry-record.json");
        std::fs::write(&manifest, r#"{"schema":1,"packages":[{"name":"commands","kind":"commands","version":"2","size":10,"sha256":"abc","url":"https://example.invalid/c.json","license":"Apache-2.0"}]}"#).unwrap();
        let mut out = String::new();
        update_registry_from(&manifest.to_string_lossy(), &record, &mut |chunk| out.push_str(chunk)).unwrap();
        assert!(out.contains("حزمة جديدة"), "got: {}", out);
        assert!(out.contains("Apache-2.0"), "got: {}", out);
        assert_eq!(recorded_packages_from(&record).len(), 1);
        std::fs::write(&manifest, r#"{"schema":1,"packages":[{"name":"commands","kind":"commands","version":"3","size":12,"sha256":"def","url":"https://example.invalid/c.json","license":"Apache-2.0"}]}"#).unwrap();
        let mut out = String::new();
        update_registry_from(&manifest.to_string_lossy(), &record, &mut |chunk| out.push_str(chunk)).unwrap();
        assert!(out.contains("حزمة متغيرة"), "got: {}", out);
        assert_eq!(recorded_packages_from(&record)[0].version, "3");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn registry_package_plan_refuses_unsigned_code_before_confirmation() {
        let dir = std::env::temp_dir().join(format!("niva-registry-plan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = dir.join("manifest.json");
        std::fs::write(&manifest, r#"{"schema":1,"packages":[{"name":"code-pack","kind":"code","version":"1","size":10,"sha256":"abc","url":"https://example.invalid/x.bin","license":"MIT","executable":true}]}"#).unwrap();
        let mut out = String::new();
        let result = registry_package_plan_from("code-pack", &manifest.to_string_lossy(), &dir, &mut |chunk| out.push_str(chunk));
        assert!(result.unwrap_err().contains("لا توقيع"));
        assert!(!out.contains("هل تريد الاستمرار"), "got: {}", out);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_rollback_and_checksum_failure() {
        let dir = std::env::temp_dir().join(format!("niva-pack-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("NIVA_HOME", &dir);
        let pack_path = dir.join("commands-v2.json");
        std::fs::write(&pack_path, pack_json(2)).unwrap();
        let bytes = std::fs::read(&pack_path).unwrap();
        let package = RegistryPackage {
            name: "أوامر".to_string(), kind: "commands".to_string(), version: "2".to_string(),
            size: bytes.len() as u64, sha256: crate::crypto::sha256_hex(&bytes),
            url: pack_path.to_string_lossy().into_owned(),
            license: "غير معروف".to_string(), signature: None, executable: false, library: false,
        };
        let staging = dir.join("staging.json");
        let mut out = String::new();
        install_pack(&package, &staging, std::time::Instant::now(), &mut |chunk| out.push_str(chunk)).unwrap();
        assert!(out.contains("[١١/١١]"), "got: {}", out);
        assert_eq!(resolve_alias("قائمة أدوات").as_deref(), Some("أدوات"));
        let mut bad = package.clone();
        bad.sha256 = "0".repeat(64);
        let mut out = String::new();
        assert!(install_pack(&bad, &staging, std::time::Instant::now(), &mut |chunk| out.push_str(chunk)).is_err());
        assert_eq!(active_pack().unwrap().version, 2);
        assert!(rollback_commands().unwrap().contains("المدمجة"));
        assert!(active_pack().is_none());
        std::env::remove_var("NIVA_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
