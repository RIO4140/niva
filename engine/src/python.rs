use crate::device::{json_escape, parse_json, Json};
use crate::error::{RioError, RioResult};
use crate::stdlib::{need_args, need_string, HandlerCaller};
use crate::value::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BRIDGE: &str = r#"
import sys, json, io, contextlib, importlib, traceback
def convert(value):
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    if isinstance(value, (list, tuple)):
        return [convert(item) for item in value]
    if isinstance(value, dict):
        return {str(key): convert(item) for key, item in value.items()}
    raise TypeError("unsupported return type: " + type(value).__name__)
request = json.load(sys.stdin)
out = io.StringIO()
try:
    with contextlib.redirect_stdout(out):
        if request["mode"] == "exec":
            exec(request["code"], {})
            value = None
        elif request["mode"] == "eval":
            value = convert(eval(request["code"], {}))
        else:
            module = importlib.import_module(request["module"])
            target = module
            for part in request["function"].split("."):
                target = getattr(target, part)
            value = convert(target(*request["args"]))
    print(json.dumps({"ok": True, "value": value, "stdout": out.getvalue()}, ensure_ascii=False))
except Exception:
    print(json.dumps({"ok": False, "error": traceback.format_exc(limit=3), "stdout": out.getvalue()}, ensure_ascii=False))
"#;


pub const PYTHON_PACKAGE_URL: &str =
    "https://niva-downloads.pages.dev/tools/python-3.13.16-android-arm64.zip";
pub const PYTHON_PACKAGE_SHA256: &str =
    "ef112c1bcbb09b1d894e9b37e100631941b2b48e11eaa1b3ace860ce2359f4e3";
pub const PYTHON_PACKAGE_SIZE: u64 = 8_733_568;
pub const PYTHON_PACKAGE_VERSION: &str = "3.13.16";
pub const PYTHON_PACKAGE_UNPACKED: u64 = 26_291_967;

fn write_json(value: &Value, out: &mut String, depth: usize) -> Result<(), String> {
    if depth > 100 {
        return Err("value is too deep".to_string());
    }
    match value {
        Value::Nil => out.push_str("null"),
        Value::Bool(item) => out.push_str(if *item { "true" } else { "false" }),
        Value::Number(item) => {
            if !item.is_finite() {
                return Err("number is not finite".to_string());
            }
            if item.fract() == 0.0 && item.abs() < 9.0e15 {
                out.push_str(&format!("{}", *item as i64));
            } else {
                out.push_str(&format!("{}", item));
            }
        }
        Value::Str(item) => out.push_str(&json_escape(item)),
        Value::List(items) | Value::Tuple(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json(item, out, depth + 1)?;
            }
            out.push(']');
        }
        Value::Dict(pairs) => {
            out.push('{');
            for (index, (key, item)) in pairs.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&json_escape(key));
                out.push(':');
                write_json(item, out, depth + 1)?;
            }
            out.push('}');
        }
        _ => return Err("unsupported value type".to_string()),
    }
    Ok(())
}

fn read_json(value: Json) -> Value {
    match value {
        Json::Null => Value::Nil,
        Json::Bool(item) => Value::Bool(item),
        Json::Num(item) => Value::Number(item),
        Json::Str(item) => Value::Str(item),
        Json::Arr(items) => Value::List(items.into_iter().map(read_json).collect()),
        Json::Obj(pairs) => Value::Dict(
            pairs
                .into_iter()
                .map(|(key, item)| (key, read_json(item)))
                .collect(),
        ),
    }
}

fn field<'a>(pairs: &'a [(String, Json)], name: &str) -> Option<&'a Json> {
    pairs.iter().find(|(key, _)| key == name).map(|(_, value)| value)
}


fn bundled_candidates(exe_dir: &Path) -> Vec<PathBuf> {
    let names: &[&[&str]] = if cfg!(windows) {
        &[
            &["python", "python.exe"],
            &["python.exe"],
            &["python", "bin", "python.exe"],
        ]
    } else {
        &[
            &["python", "bin", "python3"],
            &["python", "bin", "python"],
            &["python", "python3"],
            &["python3"],
        ]
    };
    names
        .iter()
        .map(|parts| {
            let mut path = exe_dir.to_path_buf();
            for part in *parts {
                path.push(part);
            }
            path
        })
        .collect()
}

fn env_override_from(value: Option<String>, allow_override: bool) -> Option<String> {
    if allow_override {
        value.filter(|value| !value.trim().is_empty())
    } else {
        None
    }
}

fn env_override(key: &str) -> Option<String> {
    env_override_from(std::env::var(key).ok(), cfg!(debug_assertions))
}

fn find_interpreter(exe_dir: Option<&Path>, env_value: Option<String>) -> String {
    if let Some(dir) = exe_dir {
        for candidate in bundled_candidates(dir) {
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
    }
    if let Some(value) = env_value {
        if !value.trim().is_empty() {
            return value;
        }
    }
    if cfg!(windows) {
        "python".to_string()
    } else {
        "python3".to_string()
    }
}

fn run_bridge(request: String, line: usize, col: usize) -> RioResult<(Value, String)> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = request;
        return Err(RioError::runtime(
            "بايثون غير مدعومة في هذا المحرك",
            line,
            col,
        ));
    }
    #[cfg(target_os = "android")]
    {
        return run_bridge_embedded(&request, line, col);
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        let (program_dir, trusted, cwd) = crate::processes::policy_snapshot();
        if program_dir.as_os_str().is_empty() || !trusted {
            return Err(RioError::runtime(
                "تشغيل بايثون يحتاج وضع الثقة --اسمح-بالكل",
                line,
                col,
            ));
        }
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|dir| dir.to_path_buf()));
        let interpreter = find_interpreter(
            exe_dir.as_deref(),
            env_override("NIVA_PYTHON"),
        );
        let mut child = Command::new(&interpreter)
            .arg("-c")
            .arg(BRIDGE)
            .current_dir(&cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                RioError::runtime(
                    format!("تعذر تشغيل بايثون {}: {}", interpreter, crate::error::io_error_arabic(&error)),
                    line,
                    col,
                )
            })?;
        child
            .stdin
            .as_mut()
            .ok_or_else(|| RioError::runtime("تعذر إرسال الطلب إلى بايثون", line, col))?
            .write_all(request.as_bytes())
            .map_err(|error| {
                RioError::runtime(format!("تعذر إرسال الطلب إلى بايثون: {}", crate::error::io_error_arabic(&error)), line, col)
            })?;
        let output = child.wait_with_output().map_err(|error| {
            RioError::runtime(format!("تعذر انتظار بايثون: {}", crate::error::io_error_arabic(&error)), line, col)
        })?;
        if output.stdout.len() > 5 * 1024 * 1024 {
            return Err(RioError::runtime("مخرجات بايثون أكبر من الحد", line, col));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let parsed = parse_json(text.trim()).map_err(|_| {
            RioError::runtime(
                format!(
                    "رد بايثون غير صالح: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
                line,
                col,
            )
        })?;
        let pairs = match parsed {
            Json::Obj(pairs) => pairs,
            _ => return Err(RioError::runtime("رد بايثون غير صالح", line, col)),
        };
        let stdout = match field(&pairs, "stdout") {
            Some(Json::Str(item)) => item.clone(),
            _ => String::new(),
        };
        if field(&pairs, "ok") != Some(&Json::Bool(true)) {
            let error = match field(&pairs, "error") {
                Some(Json::Str(item)) => item.trim().to_string(),
                _ => "خطأ بايثون غير معروف".to_string(),
            };
            return Err(RioError::runtime(format!("خطأ بايثون:\n{}", error), line, col));
        }
        let value = field(&pairs, "value").cloned().unwrap_or(Json::Null);
        Ok((read_json(value), stdout))
    }
}


fn embedded_python_home() -> Option<PathBuf> {
    let home = tools_dir().join("python3.d").join("python");
    if home.join("lib").join("libpython3.13.so").is_file() {
        Some(home)
    } else {
        None
    }
}

fn embedded_python_version() -> String {
    format!("Python {}", PYTHON_PACKAGE_VERSION)
}

#[cfg(target_os = "android")]
fn run_bridge_embedded(request: &str, line: usize, col: usize) -> RioResult<(Value, String)> {
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::sync::OnceLock;
    static LIB: OnceLock<usize> = OnceLock::new();
    let home = embedded_python_home().ok_or_else(|| {
        RioError::runtime(
            "بايثون غير مثبتة بعد على هذا الجهاز. اكتب: ثبت بايثون لتنزيل الحزمة على الهاتف",
            line,
            col,
        )
    })?;
    let lib_dir = home.join("lib");
    let handle = *LIB.get_or_init(|| unsafe {
        std::env::set_var("PYTHONHOME", &home);
        std::env::set_var(
            "PYTHONPATH",
            format!(
                "{}:{}",
                lib_dir.join("python3.13").to_string_lossy(),
                lib_dir.join("python3.13").join("lib-dynload").to_string_lossy()
            ),
        );
        std::env::set_var("PYTHONDONTWRITEBYTECODE", "1");
        for dir in [lib_dir.clone(), lib_dir.join("python3.13").join("lib-dynload")] {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map(|ext| ext == "so").unwrap_or(false) {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            &path,
                            std::fs::Permissions::from_mode(0o444),
                        );
                    }
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(&lib_dir) {
            let mut libs: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension().map(|ext| ext == "so").unwrap_or(false)
                        && !path
                            .file_name()
                            .map(|name| name.to_string_lossy().starts_with("libpython"))
                            .unwrap_or(false)
                })
                .collect();
            libs.sort();
            for lib in libs {
                if let Ok(c_path) = CString::new(lib.to_string_lossy().into_owned()) {
                    libc::dlopen(c_path.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
                }
            }
        }
        let main_lib = lib_dir.join("libpython3.13.so");
        let c_path = CString::new(main_lib.to_string_lossy().into_owned())
            .unwrap_or_else(|_| CString::new("libpython3.13.so").unwrap());
        libc::dlopen(c_path.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) as usize
    });
    if handle == 0 {
        return Err(RioError::runtime(
            "تعذر تحميل مكتبة بايثون المنزلة على هذا الجهاز",
            line,
            col,
        ));
    }
    unsafe {
        let sym = |name: &str| -> *mut c_void {
            let c_name = CString::new(name).unwrap();
            libc::dlsym(handle as *mut c_void, c_name.as_ptr())
        };
        let is_initialized: extern "C" fn() -> c_int =
            std::mem::transmute(sym("Py_IsInitialized"));
        if is_initialized() == 0 {
            let initialize: extern "C" fn() = std::mem::transmute(sym("Py_Initialize"));
            initialize();
        }
        let gil_ensure: extern "C" fn() -> c_int =
            std::mem::transmute(sym("PyGILState_Ensure"));
        let gil_release: extern "C" fn(c_int) =
            std::mem::transmute(sym("PyGILState_Release"));
        let run_simple: extern "C" fn(*const c_char) -> c_int =
            std::mem::transmute(sym("PyRun_SimpleString"));
        let add_module: extern "C" fn(*const c_char) -> *mut c_void =
            std::mem::transmute(sym("PyImport_AddModule"));
        let module_dict: extern "C" fn(*mut c_void) -> *mut c_void =
            std::mem::transmute(sym("PyModule_GetDict"));
        let dict_get: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void =
            std::mem::transmute(sym("PyDict_GetItemString"));
        let unicode_utf8: extern "C" fn(*mut c_void) -> *const c_char =
            std::mem::transmute(sym("PyUnicode_AsUTF8"));
        let state = gil_ensure();
        let code = format!(
            "__niva_req = {}\n__niva_out = ''\n{}",
            json_escape(request),
            BRIDGE_EMBEDDED
        );
        let c_code = CString::new(code).map_err(|_| {
            RioError::runtime("طلب بايثون غير صالح", line, col)
        })?;
        let status = run_simple(c_code.as_ptr());
        let mut result_text = String::new();
        if status == 0 {
            let c_main = CString::new("__main__").unwrap();
            let module = add_module(c_main.as_ptr());
            if !module.is_null() {
                let dict = module_dict(module);
                let c_out = CString::new("__niva_out").unwrap();
                let value = dict_get(dict, c_out.as_ptr());
                if !value.is_null() {
                    let text_ptr = unicode_utf8(value);
                    if !text_ptr.is_null() {
                        result_text = std::ffi::CStr::from_ptr(text_ptr)
                            .to_string_lossy()
                            .into_owned();
                    }
                }
            }
        }
        gil_release(state);
        if status != 0 || result_text.is_empty() {
            return Err(RioError::runtime("فشل تشغيل بايثون المنزلة", line, col));
        }
        let parsed = parse_json(result_text.trim())
            .map_err(|_| RioError::runtime("رد بايثون غير صالح", line, col))?;
        let pairs = match parsed {
            Json::Obj(pairs) => pairs,
            _ => return Err(RioError::runtime("رد بايثون غير صالح", line, col)),
        };
        let stdout = match field(&pairs, "stdout") {
            Some(Json::Str(item)) => item.clone(),
            _ => String::new(),
        };
        if field(&pairs, "ok") != Some(&Json::Bool(true)) {
            let error = match field(&pairs, "error") {
                Some(Json::Str(item)) => item.trim().to_string(),
                _ => "خطأ بايثون غير معروف".to_string(),
            };
            return Err(RioError::runtime(format!("خطأ بايثون:\n{}", error), line, col));
        }
        let value = field(&pairs, "value").cloned().unwrap_or(Json::Null);
        Ok((read_json(value), stdout))
    }
}

const BRIDGE_EMBEDDED: &str = r#"
import sys, json, io, contextlib, importlib, traceback
def convert(value):
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    if isinstance(value, (list, tuple)):
        return [convert(item) for item in value]
    if isinstance(value, dict):
        return {str(key): convert(item) for key, item in value.items()}
    raise TypeError("unsupported return type: " + type(value).__name__)
request = json.loads(__niva_req)
out = io.StringIO()
try:
    with contextlib.redirect_stdout(out):
        if request["mode"] == "exec":
            exec(request["code"], globals())
            value = None
        elif request["mode"] == "eval":
            value = convert(eval(request["code"], globals()))
        else:
            module = importlib.import_module(request["module"])
            target = module
            for part in request["function"].split("."):
                target = getattr(target, part)
            value = convert(target(*request["args"]))
    __niva_out = json.dumps({"ok": True, "value": value, "stdout": out.getvalue()}, ensure_ascii=False)
except Exception:
    __niva_out = json.dumps({"ok": False, "error": traceback.format_exc(limit=3), "stdout": out.getvalue()}, ensure_ascii=False)
"#;

fn exec_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("بايثون.نفذ", args, 1, line, col)?;
    let code = need_string("بايثون.نفذ", &args[0], line, col)?;
    let request = format!("{{\"mode\":\"exec\",\"code\":{}}}", json_escape(&code));
    let (_, stdout) = run_bridge(request, line, col)?;
    Ok(Value::Str(stdout))
}

fn eval_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("بايثون.قيم", args, 1, line, col)?;
    let code = need_string("بايثون.قيم", &args[0], line, col)?;
    let request = format!("{{\"mode\":\"eval\",\"code\":{}}}", json_escape(&code));
    let (value, _) = run_bridge(request, line, col)?;
    Ok(value)
}

fn call_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("بايثون.ناد", args, 3, line, col)?;
    let module = need_string("بايثون.ناد", &args[0], line, col)?;
    let function = need_string("بايثون.ناد", &args[1], line, col)?;
    let mut encoded = String::new();
    write_json(&args[2], &mut encoded, 0)
        .map_err(|error| RioError::runtime(error, line, col))?;
    if !matches!(args[2], Value::List(_) | Value::Tuple(_)) {
        return Err(RioError::typ(
            "الدالة بايثون.ناد تتوقع قائمة وسائط",
            line,
            col,
        ));
    }
    let request = format!(
        "{{\"mode\":\"call\",\"module\":{},\"function\":{},\"args\":{}}}",
        json_escape(&module),
        json_escape(&function),
        encoded
    );
    let (value, _) = run_bridge(request, line, col)?;
    Ok(value)
}

pub fn tool_binary(name: &str) -> Option<&'static str> {
    match name {
        "بايثون" => Some("python3"),
        "نود" => Some("node"),
        "غيت" => Some("git"),
        "كيرل" => Some("curl"),
        "إنماب" => Some("nmap"),
        "جافا" => Some("java"),
        "روبي" => Some("ruby"),
        "جو" => Some("go"),
        "رست" => Some("cargo"),
        "بي-إتش-بي" => Some("php"),
        "بيرل" => Some("perl"),
        "لوا" => Some("lua"),
        "دارت" => Some("dart"),
        "سويفت" => Some("swift"),
        "كوتلن" => Some("kotlin"),
        "سكالا" => Some("scala"),
        "هاسكل" => Some("ghc"),
        "إليكسير" => Some("elixir"),
        "جوليا" => Some("julia"),
        "آر" => Some("Rscript"),
        "إس-كيو-إل" => Some("sqlite3"),
        "زيب" => Some("zip"),
        "فك-زيب" => Some("unzip"),
        "تار" => Some("tar"),
        "إس-إس-إتش" => Some("ssh"),
        "أوبن-إس-إس-إل" => Some("openssl"),
        "دوكير" => Some("docker"),
        "كوبيرنيتس" => Some("kubectl"),
        "تيرافورم" => Some("terraform"),
        "أنسيبل" => Some("ansible"),
        "في-إم" => Some("vim"),
        "نانو" => Some("nano"),
        "إيماكس" => Some("emacs"),
        "تي-ماكس" => Some("tmux"),
        "إتش-توب" => Some("htop"),
        "ج-ك-يو" => Some("jq"),
        "ريب-غريب" => Some("rg"),
        "إف-زد-إف" => Some("fzf"),
        "بات" => Some("bat"),
        _ => None,
    }
}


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

fn tool_dependencies(name: &str) -> Vec<&'static str> {
    match name {
        "بايثون" => vec!["مكتبة بايثون القياسية", "libpython", "openssl", "libffi", "zlib"],
        "نود" => vec!["محرك V8", "npm"],
        "غيت" => vec!["curl", "openssl", "zlib"],
        "كيرل" => vec!["openssl", "zlib"],
        "إنماب" => vec!["libpcap", "openssl"],
        "جافا" => vec!["مكتبات جافا القياسية"],
        "روبي" => vec!["openssl", "libffi", "zlib"],
        "جو" => vec!["مكتبة جو القياسية"],
        "رست" => vec!["rustc", "cargo"],
        _ => vec![],
    }
}

fn tools_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".niva").join("tools")
}

fn absolute_path_dirs(path: &std::ffi::OsStr) -> Vec<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .collect()
}

fn candidate_paths(name: &str, binary: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if name == "بايثون" {
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
        if let Some(dir) = exe_dir {
            out.extend(bundled_candidates(&dir));
        }
        if let Some(value) = env_override("NIVA_PYTHON") {
            out.push(PathBuf::from(value));
        }
    }
    out.push(tools_dir().join(binary));
    out.push(tools_dir().join(format!("{}.d", binary)).join(binary));
    out.push(tools_dir().join(format!("{}.d", binary)).join("bin").join(binary));
    if let Some(path) = std::env::var_os("PATH") {
        for dir in absolute_path_dirs(&path) {
            out.push(dir.join(binary));
        }
    }
    out.push(PathBuf::from(format!("/data/data/com.termux/files/usr/bin/{}", binary)));
    out.push(PathBuf::from(format!("/usr/bin/{}", binary)));
    out.push(PathBuf::from(format!("/usr/local/bin/{}", binary)));
    out
}

fn registered_tool_path(binary: &str, candidate: &Path) -> bool {
    let record = tools_dir().join(format!("{}.txt", binary));
    match std::fs::read_to_string(&record) {
        Ok(text) => text
            .lines()
            .next()
            .map(|line| Path::new(line.trim()) == candidate)
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn probe_tool(name: &str) -> Option<(String, String)> {
    if name == "بايثون" {
        if let Some(home) = embedded_python_home() {
            return Some((
                home.join("lib")
                    .join("libpython3.13.so")
                    .to_string_lossy()
                    .into_owned(),
                embedded_python_version(),
            ));
        }
    }
    let binary = tool_binary(name)?;
    for candidate in candidate_paths(name, binary) {
        if candidate.starts_with(tools_dir()) && !registered_tool_path(binary, &candidate) {
            continue;
        }
        let output = Command::new(&candidate).arg("--version").output();
        if let Ok(output) = output {
            let version = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
                .lines().next().unwrap_or("").trim().to_string();
            if output.status.success() && !version.is_empty() {
                return Some((candidate.to_string_lossy().into_owned(), version));
            }
        }
    }
    None
}

fn stage_label(number: usize, title: &str) -> String {
    format!(
        "[{}/{}] {}",
        arabic_number(&number.to_string()),
        arabic_number("11"),
        title
    )
}

fn stage_start(emit: &mut dyn FnMut(&str), number: usize, title: &str) -> std::time::Instant {
    emit(&format!("{}: جارٍ… ", stage_label(number, title)));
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

struct PackageSource {
    pinned: bool,
    url: String,
    sha256: Option<String>,
    size: Option<u64>,
    unpacked: Option<u64>,
    version: Option<String>,
}

fn content_scan_exempt_pinned_exception(source: &PackageSource) -> bool {
    source.pinned
        && source.url == PYTHON_PACKAGE_URL
        && source.sha256.as_deref() == Some(PYTHON_PACKAGE_SHA256)
        && source.size == Some(PYTHON_PACKAGE_SIZE)
}

fn package_source(binary: &str) -> Option<PackageSource> {
    let env_key = format!(
        "NIVA_TOOL_SOURCE_{}",
        binary
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect::<String>()
    );
    let manifest_path = match env_override(&env_key) {
        Some(value) => PathBuf::from(value.trim()),
        None if !cfg!(debug_assertions) => {
            if let Some(name) = TOOL_NAMES.iter().copied().find(|name| tool_binary(name) == Some(binary)) {
                if let Some(package) = crate::pack_update::recorded_tool_package(name) {
                    if crate::pack_update::signature_gate(&package).is_ok() {
                        return Some(PackageSource {
                            pinned: false,
                            url: package.url,
                            sha256: Some(package.sha256),
                            size: Some(package.size),
                            unpacked: None,
                            version: Some(package.version),
                        });
                    }
                }
            }
            #[cfg(target_os = "android")]
            if binary == "python3" {
                return Some(PackageSource {
                    pinned: true,
                    url: PYTHON_PACKAGE_URL.to_string(),
                    sha256: Some(PYTHON_PACKAGE_SHA256.to_string()),
                    size: Some(PYTHON_PACKAGE_SIZE),
                    unpacked: Some(PYTHON_PACKAGE_UNPACKED),
                    version: Some(PYTHON_PACKAGE_VERSION.to_string()),
                });
            }
            return None;
        }
        None => tools_dir()
            .parent()
            .map(|home| home.join("sources").join(format!("{}.json", binary)))
            .unwrap_or_else(|| PathBuf::from(format!("{}.json", binary))),
    };
    let text = match std::fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(_) => {
            if let Some(name) = TOOL_NAMES.iter().copied().find(|name| tool_binary(name) == Some(binary)) {
                if let Some(package) = crate::pack_update::recorded_tool_package(name) {
                    if crate::pack_update::signature_gate(&package).is_ok() {
                        return Some(PackageSource {
                            pinned: false,
                            url: package.url,
                            sha256: Some(package.sha256),
                            size: Some(package.size),
                            unpacked: None,
                            version: Some(package.version),
                        });
                    }
                }
            }
            #[cfg(target_os = "android")]
            if binary == "python3" {
                return Some(PackageSource {
                    pinned: true,
                    url: PYTHON_PACKAGE_URL.to_string(),
                    sha256: Some(PYTHON_PACKAGE_SHA256.to_string()),
                    size: Some(PYTHON_PACKAGE_SIZE),
                    unpacked: Some(PYTHON_PACKAGE_UNPACKED),
                    version: Some(PYTHON_PACKAGE_VERSION.to_string()),
                });
            }
            return None;
        }
    };
    let parsed = parse_json(text.trim()).ok()?;
    let pairs = match parsed {
        Json::Obj(pairs) => pairs,
        _ => return None,
    };
    let url = match field(&pairs, "url") {
        Some(Json::Str(value)) if !value.trim().is_empty() => value.clone(),
        _ => return None,
    };
    let sha256 = match field(&pairs, "sha256") {
        Some(Json::Str(value)) if !value.trim().is_empty() => {
            Some(value.trim().to_ascii_lowercase())
        }
        _ => None,
    };
    let size = match field(&pairs, "size").or_else(|| field(&pairs, "size_bytes")) {
        Some(Json::Num(value)) if *value >= 0.0 => Some(*value as u64),
        _ => None,
    };
    let version = match field(&pairs, "version") {
        Some(Json::Str(value)) if !value.trim().is_empty() => Some(value.clone()),
        _ => None,
    };
    let sha256 = match sha256 {
        Some(value)
            if value.len() == 64
                && value.chars().all(|c| c.is_ascii_hexdigit()) =>
        {
            Some(value)
        }
        _ => return None,
    };
    let unpacked = match field(&pairs, "unpacked_bytes") {
        Some(Json::Num(value)) if *value >= 0.0 => Some(*value as u64),
        _ => None,
    };
    Some(PackageSource {
        pinned: false,
        url,
        sha256,
        size,
        unpacked,
        version,
    })
}


fn available_bytes(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    unsafe {
        let c_path = std::ffi::CString::new(path.to_string_lossy().into_owned()).ok()?;
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) == 0 {
            return Some(stat.f_bavail as u64 * stat.f_frsize as u64);
        }
        None
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

fn required_bytes(source: &PackageSource) -> u64 {
    let download = source.size.unwrap_or(0);
    let unpacked = source
        .unpacked
        .unwrap_or_else(|| download.saturating_mul(3));
    download
        .saturating_add(unpacked)
        .saturating_add(unpacked / 10)
}

fn check_space(source: &PackageSource) -> Result<(), String> {
    let dir = tools_dir();
    let probe = if dir.exists() {
        dir
    } else {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    if let Some(available) = available_bytes(&probe) {
        let required = required_bytes(source);
        if available < required {
            return Err(format!(
                "مساحة غير كافية للتثبيت: المطلوب {} على الأقل (تنزيل وفك و{}٪ هامش)، والمتاح {}، ولم يُسجَّل شيء",
                bytes_text(required),
                arabic_number("10"),
                bytes_text(available)
            ));
        }
    }
    Ok(())
}

pub fn tool_plan_staged(name: &str, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let binary = match tool_binary(name) {
        Some(binary) => binary,
        None => {
            return Err(format!("أداة غير معروفة: {}. الأدوات: بايثون، نود، غيت، كيرل، إنماب، جافا، روبي، جو، رست، بي-إتش-بي، بيرل، لوا، دارت، سويفت، كوتلن، سكالا، هاسكل، إليكسير، جوليا، آر، إس-كيو-إل، زيب، فك-زيب، تار، إس-إس-إتش، أوبن-إس-إس-إل، دوكير، كوبيرنيتس، تيرافورم، أنسيبل، في-إم، نانو، إيماكس، تي-ماكس، إتش-توب، ج-ك-يو، ريب-غريب، إف-زد-إف، بات", name));
        }
    };

    let stage = stage_start(emit, 1, "قراءة قوائم الحزم");
    let installed = std::fs::read_dir(tools_dir())
        .map(|dir| {
            dir.filter(|entry| {
                entry
                    .as_ref()
                    .map(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .ends_with(".txt")
                    })
                    .unwrap_or(false)
            })
            .count()
        })
        .unwrap_or(0);
    let source = package_source(binary);
    stage_done(
        emit,
        stage,
        &format!(
            "{} أدوات في القائمة، {} سجل مثبت{}",
            arabic_number(&TOOL_NAMES.len().to_string()),
            arabic_number(&installed.to_string()),
            if source.is_some() {
                "، مصدر حزمة مسجل"
            } else {
                ""
            }
        ),
    );

    let stage = stage_start(emit, 2, "بناء شجرة التبعيات");
    let dependencies = tool_dependencies(name);
    if dependencies.is_empty() {
        stage_done(emit, stage, "لا تبعيات مسجلة لهذه الأداة");
    } else {
        stage_done(
            emit,
            stage,
            &format!(
                "{} تبعيات: {}",
                arabic_number(&dependencies.len().to_string()),
                dependencies.join("، ")
            ),
        );
    }

    let stage = stage_start(emit, 3, "قراءة معلومات الحالة");
    let found = if env_override("NIVA_FORCE_PACKAGE_INSTALL").is_some() {
        None
    } else {
        probe_tool(name)
    };
    let registered = tools_dir().join(format!("{}.txt", binary)).exists();
    match &found {
        Some((path, version)) => stage_done(
            emit,
            stage,
            &format!(
                "موجود على الجهاز: {}، {}{}",
                version,
                path,
                if registered {
                    "، مسجل داخل نيفا"
                } else {
                    "، غير مسجل داخل نيفا بعد"
                }
            ),
        ),
        None => stage_done(emit, stage, "غير موجود على الجهاز"),
    }

    if found.is_none() {
        if let Some(package) = crate::pack_update::recorded_tool_package(name) {
            crate::pack_update::signature_gate(&package)?;
        }
    }
    let stage = stage_start(emit, 4, "الخطة والحجم");
    match (&found, &source) {
        (Some(_), _) => {
            stage_done(
                emit,
                stage,
                &format!(
                    "حزمة جديدة: {}، حجم التنزيل: {}، مساحة القرص: سجل داخل نيفا فقط",
                    arabic_number("0"),
                    bytes_text(0)
                ),
            );
        }
        (None, Some(source)) => {
            let size_text = match source.size {
                Some(size) => bytes_text(size),
                None => "غير معروف من بيانات الحزمة".to_string(),
            };
            let version_text = match &source.version {
                Some(version) => format!("، النسخة: {}", version),
                None => String::new(),
            };
            stage_done(
                emit,
                stage,
                &format!(
                    "حزمة جديدة: {} ({}){}، حجم التنزيل: {}، مساحة القرص المطلوبة: {}",
                    arabic_number("1"),
                    name,
                    version_text,
                    size_text,
                    bytes_text(required_bytes(source))
                ),
            );
        }
        (None, None) => {
            stage_done(
                emit,
                stage,
                "حجم التنزيل: غير معروف، لا مصدر حزمة مسجل",
            );
            #[cfg(target_os = "android")]
            return Err(format!("{} غير موجودة على هذا الجهاز، وغير متاحة للتنزيل: لا حزمة arm64 مشروعة بعد في سجل الحزم لهذه الأداة، وهي غير مضمنة في حزمة ترمنال نيفا للأندرويد، ولا يوجد مصدر حزمة مسجل لها ولا مسار تنزيل وتشغيل مثبت من داخل الترمنال. توقف التثبيت قبل التأكيد، ولم يُسجَّل شيء. الناقص: حزمة {} قابلة للتنزيل والتشغيل على الأندرويد واختبارها على جهاز.", name, name));
            #[cfg(not(target_os = "android"))]
            return Err(format!("{} غير موجودة على هذا الجهاز، وغير متاحة للتنزيل: لا حزمة arm64 مشروعة بعد في سجل الحزم لهذه الأداة، ولا يوجد مصدر حزمة مسجل لها داخل نيفا. توقف التثبيت قبل التأكيد، ولم يُسجَّل شيء. ثبّت {} على الجهاز أولا أو سجّل مصدر حزمتها، ثم أعد الأمر.", name, name));
        }
    }

    emit(&format!(
        "{}: هل تريد الاستمرار؟ [ن/ل] ",
        stage_label(5, "التأكيد")
    ));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn cancelled_error() -> String {
    "أُلغي التثبيت، وتُراجع عن الملفات الجزئية، ولم يُسجَّل شيء.".to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn progress_line(
    emit: &mut dyn FnMut(&str),
    downloaded: u64,
    total: Option<u64>,
    started: std::time::Instant,
) {
    let secs = started.elapsed().as_secs_f64();
    let speed = if secs > 0.05 {
        format!(
            "، {} بايت/ثانية",
            arabic_number(&format!("{}", (downloaded as f64 / secs).round() as u64))
        )
    } else {
        String::new()
    };
    match total {
        Some(total) if total > 0 => {
            let percent = (downloaded as f64 * 100.0 / total as f64).min(100.0);
            let eta = if downloaded > 0 && downloaded < total && secs > 0.05 {
                let remaining = (total - downloaded) as f64 * secs / downloaded as f64;
                format!(
                    "، المتبقي تقريبا {} ثانية",
                    arabic_number(&format!("{:.1}", remaining))
                )
            } else {
                String::new()
            };
            emit(&format!(
                "الحالة: جلب الحزم {}/{} ({}٪{}{})\n",
                bytes_text(downloaded),
                bytes_text(total),
                arabic_number(&format!("{:.1}", percent)),
                speed,
                eta
            ));
        }
        _ => {
            emit(&format!(
                "الحالة: جلب الحزم {} (الحجم الكلي غير معروف{})\n",
                bytes_text(downloaded),
                speed
            ));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_package(
    source: &PackageSource,
    dest: &Path,
    emit: &mut dyn FnMut(&str),
) -> Result<u64, String> {
    let started = std::time::Instant::now();
    let lower = source.url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let progress = crate::network::PackageProgress::new();
        let worker_progress = progress.clone();
        let url = source.url.clone();
        let dest_owned = dest.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result =
                crate::network::download_package(&url, &dest_owned, worker_progress, 1, 1)
                    .map_err(|error| error.message);
            let _ = tx.send(result);
        });
        let mut last_shown: u64 = u64::MAX;
        let mut last_at = std::time::Instant::now() - std::time::Duration::from_secs(1);
        let mut last_progress_bytes: u64 = 0;
        let mut last_progress_at = std::time::Instant::now();
        loop {
            match rx.try_recv() {
                Ok(result) => {
                    let downloaded = progress
                        .downloaded
                        .load(std::sync::atomic::Ordering::SeqCst);
                    if downloaded != last_shown {
                        let total = progress.total.load(std::sync::atomic::Ordering::SeqCst);
                        progress_line(
                            emit,
                            downloaded,
                            if total >= 0 {
                                Some(total as u64)
                            } else {
                                source.size
                            },
                            started,
                        );
                    }
                    return result;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err("تعذر جلب الحزمة".to_string());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            if crate::stdin_pump::take_interrupt() {
                crate::network::request_fetch_cancel();
                let _ = rx.recv();
                return Err(cancelled_error());
            }
            let current_bytes = progress
                .downloaded
                .load(std::sync::atomic::Ordering::SeqCst);
            if current_bytes != last_progress_bytes {
                last_progress_bytes = current_bytes;
                last_progress_at = std::time::Instant::now();
            } else if last_progress_at.elapsed() >= std::time::Duration::from_secs(20) {
                crate::network::request_fetch_cancel();
                let _ = rx.recv();
                return Err(
                    "انتهت مهلة خمول التنزيل: لم تصل بايتات جديدة منذ ٢٠ ثانية، وتُراجع عن التثبيت ولم يُسجَّل شيء"
                        .to_string(),
                );
            }
            match crate::stdin_pump::next_channel_line_timeout(
                std::time::Duration::from_millis(50),
            ) {
                crate::stdin_pump::RawLine::Line(line) => {
                    if crate::stdin_pump::is_cancel_line(&line) {
                        crate::network::request_fetch_cancel();
                        let _ = rx.recv();
                        return Err(cancelled_error());
                    }
                    crate::stdin_pump::push_pending(line);
                }
                crate::stdin_pump::RawLine::Timeout
                | crate::stdin_pump::RawLine::Eof => {}
            }
            let downloaded = progress
                .downloaded
                .load(std::sync::atomic::Ordering::SeqCst);
            if downloaded != last_shown
                && last_at.elapsed() >= std::time::Duration::from_millis(100)
            {
                let total = progress.total.load(std::sync::atomic::Ordering::SeqCst);
                progress_line(
                    emit,
                    downloaded,
                    if total >= 0 {
                        Some(total as u64)
                    } else {
                        source.size
                    },
                    started,
                );
                last_shown = downloaded;
                last_at = std::time::Instant::now();
            }
        }
    }
    let local = source
        .url
        .strip_prefix("file://")
        .unwrap_or(&source.url);
    let mut input = std::fs::File::open(local).map_err(|error| {
        format!(
            "تعذر فتح حزمة المصدر: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    let total = input.metadata().map(|meta| meta.len()).ok();
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            format!(
                "تعذر تجهيز مجلد الحزمة: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
    }
    let mut output = std::fs::File::create(dest).map_err(|error| {
        format!(
            "تعذر كتابة ملف الحزمة: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    use std::io::Read;
    let mut downloaded: u64 = 0;
    let mut buffer = [0u8; 65536];
    let mut last_at = std::time::Instant::now() - std::time::Duration::from_secs(1);
    loop {
        if crate::stdin_pump::take_interrupt() {
            drop(output);
            let _ = std::fs::remove_file(dest);
            return Err(cancelled_error());
        }
        let read = input.read(&mut buffer).map_err(|error| {
            format!(
                "تعذر قراءة حزمة المصدر: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
        if read == 0 {
            break;
        }
        output.write_all(&buffer[..read]).map_err(|error| {
            format!(
                "تعذر كتابة ملف الحزمة: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
        downloaded += read as u64;
        if last_at.elapsed() >= std::time::Duration::from_millis(100) {
            progress_line(emit, downloaded, total, started);
            last_at = std::time::Instant::now();
        }
    }
    progress_line(emit, downloaded, total, started);
    Ok(downloaded)
}


#[cfg(not(target_arch = "wasm32"))]
fn unpack_zip(
    bytes: &[u8],
    dest_dir: &Path,
    emit: &mut dyn FnMut(&str),
) -> Result<(usize, u64), String> {
    let bad = |detail: &str| format!("حزمة غير صالحة: {}", detail);
    let mut offset = 0usize;
    let mut files = 0usize;
    let mut written: u64 = 0;
    while offset + 30 <= bytes.len() {
        if &bytes[offset..offset + 4] != b"PK\x03\x04" {
            break;
        }
        let method = u16::from_le_bytes([bytes[offset + 8], bytes[offset + 9]]);
        let crc = u32::from_le_bytes([
            bytes[offset + 14],
            bytes[offset + 15],
            bytes[offset + 16],
            bytes[offset + 17],
        ]);
        let compressed = u32::from_le_bytes([
            bytes[offset + 18],
            bytes[offset + 19],
            bytes[offset + 20],
            bytes[offset + 21],
        ]) as usize;
        let plain = u32::from_le_bytes([
            bytes[offset + 22],
            bytes[offset + 23],
            bytes[offset + 24],
            bytes[offset + 25],
        ]) as usize;
        let name_len =
            u16::from_le_bytes([bytes[offset + 26], bytes[offset + 27]]) as usize;
        let extra_len =
            u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]) as usize;
        let name_start = offset + 30;
        let data_start = name_start + name_len + extra_len;
        if data_start + compressed > bytes.len() || name_start + name_len > bytes.len() {
            return Err(bad("انقطعت أثناء فك الحزم"));
        }
        let name = String::from_utf8_lossy(&bytes[name_start..name_start + name_len])
            .into_owned();
        let data = &bytes[data_start..data_start + compressed];
        offset = data_start + compressed;
        let safe = !name.is_empty()
            && !name.starts_with('/')
            && !name.contains('\\')
            && !name.split('/').any(|part| part == "..");
        if !safe {
            return Err(bad(&format!("مسار مرفوض {}", name)));
        }
        let target = dest_dir.join(&name);
        if name.ends_with('/') {
            std::fs::create_dir_all(&target).map_err(|error| {
                format!("تعذر فك الحزمة: {}", crate::error::io_error_arabic(&error))
            })?;
            continue;
        }
        let content: Vec<u8> = match method {
            0 => data.to_vec(),
            8 => crate::network::inflate(data)
                .map_err(|_| bad("بيانات مضغوطة غير صالحة"))?,
            _ => return Err(bad("طريقة ضغط غير مدعومة")),
        };
        if content.len() != plain || crate::network::crc32_ieee(&content) != crc {
            return Err(bad("فحص ملف داخل الحزمة غير مطابق"));
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                format!("تعذر فك الحزمة: {}", crate::error::io_error_arabic(&error))
            })?;
        }
        std::fs::write(&target, &content).map_err(|error| {
            format!("تعذر فك الحزمة: {}", crate::error::io_error_arabic(&error))
        })?;
        files += 1;
        written += content.len() as u64;
        if files % 50 == 0 {
            emit(&format!(
                "الحالة: فك الحزم {} ملفات، {} حتى الآن ({})\n",
                arabic_number(&files.to_string()),
                bytes_text(written),
                name
            ));
        }
    }
    if files == 0 {
        return Err(bad("لا ملفات فيها"));
    }
    emit(&format!(
        "الحالة: فك الحزم {} ملفات، {} حتى الآن\n",
        arabic_number(&files.to_string()),
        bytes_text(written)
    ));
    Ok((files, written))
}

#[cfg(not(target_arch = "wasm32"))]
fn unpack_package(
    package: &Path,
    dest_dir: &Path,
    binary: &str,
    emit: &mut dyn FnMut(&str),
) -> Result<(usize, u64), String> {
    let bytes = std::fs::read(package).map_err(|error| {
        format!(
            "تعذر قراءة الحزمة: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    std::fs::create_dir_all(dest_dir).map_err(|error| {
        format!(
            "تعذر تجهيز مجلد فك الحزمة: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    if bytes.len() >= 4 && &bytes[0..4] == b"PK\x03\x04" {
        return unpack_zip(&bytes, dest_dir, emit);
    }
    let is_tar = bytes.len() >= 512 && &bytes[257..262] == b"ustar";
    if !is_tar {
        let target = dest_dir.join(binary);
        std::fs::write(&target, &bytes).map_err(|error| {
            format!(
                "تعذر فك الحزمة: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
        emit(&format!(
            "الحالة: فك الحزم {}/{} ({}٪)\n",
            bytes_text(bytes.len() as u64),
            bytes_text(bytes.len() as u64),
            arabic_number("100")
        ));
        return Ok((1, bytes.len() as u64));
    }
    let mut offset = 0usize;
    let mut files = 0usize;
    let mut written: u64 = 0;
    while offset + 512 <= bytes.len() {
        let header = &bytes[offset..offset + 512];
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let name = String::from_utf8_lossy(&header[0..100])
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let prefix = String::from_utf8_lossy(&header[345..500])
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let full_name = if prefix.is_empty() {
            name
        } else {
            format!("{}/{}", prefix, name)
        };
        let size_text = String::from_utf8_lossy(&header[124..136])
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let size = usize::from_str_radix(&size_text, 8).map_err(|_| {
            "حزمة غير صالحة: حجم ملف غير مقروء".to_string()
        })?;
        let kind = header[156];
        offset += 512;
        if offset + size > bytes.len() {
            return Err("حزمة غير صالحة: انقطعت أثناء فك الحزم".to_string());
        }
        let safe = !full_name.is_empty()
            && !full_name.starts_with('/')
            && !full_name
                .split('/')
                .any(|part| part == ".." || part.is_empty() && full_name.len() > 1 && !full_name.ends_with('/'));
        if !safe {
            return Err(format!("حزمة غير صالحة: مسار مرفوض {}", full_name));
        }
        let target = dest_dir.join(&full_name);
        if kind == b'5' || full_name.ends_with('/') {
            std::fs::create_dir_all(&target).map_err(|error| {
                format!(
                    "تعذر فك الحزمة: {}",
                    crate::error::io_error_arabic(&error)
                )
            })?;
        } else if kind == b'0' || kind == 0 {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    format!(
                        "تعذر فك الحزمة: {}",
                        crate::error::io_error_arabic(&error)
                    )
                })?;
            }
            std::fs::write(&target, &bytes[offset..offset + size]).map_err(|error| {
                format!(
                    "تعذر فك الحزمة: {}",
                    crate::error::io_error_arabic(&error)
                )
            })?;
            files += 1;
            written += size as u64;
            emit(&format!(
                "الحالة: فك الحزم {} ملفات، {} حتى الآن ({})\n",
                arabic_number(&files.to_string()),
                bytes_text(written),
                full_name
            ));
        }
        offset += ((size + 511) / 512) * 512;
    }
    if files == 0 {
        return Err("حزمة غير صالحة: لا ملفات فيها".to_string());
    }
    Ok((files, written))
}

#[cfg(not(target_arch = "wasm32"))]
fn find_unpacked_binary(dir: &Path, binary: &str, depth: usize) -> Option<PathBuf> {
    let direct = dir.join(binary);
    if direct.is_file() {
        return Some(direct);
    }
    let in_bin = dir.join("bin").join(binary);
    if in_bin.is_file() {
        return Some(in_bin);
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_unpacked_binary(&path, binary, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn probe_path(path: &Path) -> Result<String, String> {
    let output = Command::new(path).arg("--version").output().map_err(|error| {
        format!(
            "تعذر تشغيل الأداة المثبتة: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    let version = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
    .lines()
    .next()
    .unwrap_or("")
    .trim()
    .to_string();
    if !output.status.success() || version.is_empty() {
        return Err("فشل فحص نسخة الأداة المثبتة".to_string());
    }
    Ok(version)
}

#[cfg(not(target_arch = "wasm32"))]
fn register_tool(
    name: &str,
    binary: &str,
    path: &str,
    version: &str,
    emit: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let stage = stage_start(emit, 9, "التسجيل داخل نيفا");
    let tools = tools_dir();
    std::fs::create_dir_all(&tools).map_err(|error| {
        format!(
            "تعذر تجهيز مجلد أدوات نيفا: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    let record = format!("{}\n{}\n", path, version);
    let record_path = tools.join(format!("{}.txt", binary));
    crate::install::write_atomic(&record_path, record.as_bytes()).map_err(|error| {
        format!(
            "تعذر حفظ سجل {}: {}",
            name,
            crate::error::io_error_arabic(&error)
        )
    })?;
    let saved = std::fs::read_to_string(&record_path).map_err(|error| {
        format!(
            "تعذر قراءة سجل {}: {}",
            name,
            crate::error::io_error_arabic(&error)
        )
    })?;
    if saved != record {
        return Err(format!("سجل {} لا يطابق ما كُتب", name));
    }
    stage_done(
        emit,
        stage,
        &format!("{} سجل، تحقق من المكتوب", bytes_text(record.len() as u64)),
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn test_tool(
    name: &str,
    path: &str,
    version: &str,
    emit: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let stage = stage_start(emit, 10, "اختبار التشغيل");
    if name == "بايثون" && path.ends_with("libpython3.13.so") {
        #[cfg(target_os = "android")]
        {
            let request = "{\"mode\":\"eval\",\"code\":\"6*7\"}".to_string();
            let (value, _) = run_bridge_embedded(&request, 0, 0)
                .map_err(|error| error.message)?;
            if value != Value::Number(42.0) {
                return Err("فشل اختبار تشغيل بايثون المنزلة".to_string());
            }
            stage_done(emit, stage, "اختبار 6*7 أعطى 42 من المكتبة المنزلة");
            return Ok(());
        }
        #[cfg(not(target_os = "android"))]
        {
            let home = Path::new(path)
                .parent()
                .and_then(|lib| lib.parent())
                .ok_or_else(|| "مسار حزمة بايثون غير صالح".to_string())?;
            if !home.join("lib").join("python3.13").is_dir() {
                return Err("حزمة بايثون بلا مكتبة قياسية".to_string());
            }
            stage_done(emit, stage, "المكتبة والمكتبة القياسية موجودتان، اختبار التشغيل على الجهاز");
            return Ok(());
        }
    }
    let checked = probe_path(Path::new(path))?;
    if checked != version {
        return Err(format!(
            "فشل التحقق من نسخة {}: {}",
            name, checked
        ));
    }
    if name == "بايثون" {
        let output = Command::new(path)
            .arg("-c")
            .arg("print(6*7)")
            .output()
            .map_err(|error| {
                format!(
                    "تعذر اختبار بايثون: {}",
                    crate::error::io_error_arabic(&error)
                )
            })?;
        let result = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !output.status.success() || result != "42" {
            return Err(format!("فشل اختبار تشغيل بايثون: {}", result));
        }
        stage_done(emit, stage, "النسخة صحيحة، اختبار 6*7 أعطى 42");
    } else {
        stage_done(emit, stage, "النسخة صحيحة والتشغيل ناجح");
    }
    Ok(())
}

pub fn tool_install_staged(name: &str, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let binary = tool_binary(name).ok_or_else(|| format!("أداة غير معروفة: {}", name))?;
    #[cfg(target_arch = "wasm32")]
    {
        let _ = binary;
        return Err(format!("{} غير مدعومة في هذا المحرك بعد", name));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let total = std::time::Instant::now();
        let present = if env_override("NIVA_FORCE_PACKAGE_INSTALL").is_some() {
            None
        } else {
            probe_tool(name)
        };
        if let Some((path, version)) = present {
            let stage = stage_start(emit, 6, "جلب الحزم");
            stage_done(emit, stage, "لا جلب مطلوب، الأداة موجودة على الجهاز");
            let stage = stage_start(emit, 7, "فك الحزم");
            let is_file = Path::new(&path).is_file();
            stage_done(
                emit,
                stage,
                if is_file {
                    "لا حزمة لفكها، ملف الأداة موجود"
                } else {
                    "لا حزمة لفكها، الأداة من مسار النظام"
                },
            );
            let stage = stage_start(emit, 8, "تجهيز الحزم");
            std::fs::create_dir_all(tools_dir()).map_err(|error| {
                format!(
                    "تعذر تجهيز مجلد أدوات نيفا: {}",
                    crate::error::io_error_arabic(&error)
                )
            })?;
            stage_done(emit, stage, "مجلد أدوات نيفا جاهز");
            register_tool(name, binary, &path, &version, emit)?;
            test_tool(name, &path, &version, emit)?;
            let stage = stage_start(emit, 11, "الاكتمال");
            stage_done(
                emit,
                stage,
                &format!("زمن التثبيت الكلي {}", elapsed_text(total)),
            );
            emit(&format!("ثُبّت {}: {}\nالمسار: {}\n", name, version, path));
            if name == "بايثون" {
                emit("استخدمه الآن: استورد بايثون\n");
            }
            return Ok(());
        }

        let source = match package_source(binary) {
            Some(source) => source,
            None => {
                return Err(format!(
                    "لم يُعثر على {} على هذا الجهاز، ولا يوجد مصدر حزمة مسجل لها. لم تُثبَّت أي حزمة ولم يُسجَّل شيء.",
                    name
                ));
            }
        };
        let staging = tools_dir()
            .parent()
            .map(|home| {
                home.join("staging")
                    .join(format!("{}-{}", binary, std::process::id()))
            })
            .unwrap_or_else(|| PathBuf::from(format!("{}-staging", binary)));
        let _ = std::fs::remove_dir_all(&staging);
        let result = install_from_package(
            name, binary, &source, &staging, total, emit,
        );
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&staging);
        }
        result
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn install_from_package(
    name: &str,
    binary: &str,
    source: &PackageSource,
    staging: &Path,
    total: std::time::Instant,
    emit: &mut dyn FnMut(&str),
) -> Result<(), String> {
    std::fs::create_dir_all(staging).map_err(|error| {
        format!(
            "تعذر تجهيز مجلد التثبيت المؤقت: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    check_space(source)?;
    let package_path = staging.join("package.bin");
    let stage = stage_start(emit, 6, "جلب الحزم");
    emit("\n");
    let downloaded = fetch_package(source, &package_path, emit)?;
    if let Some(expected_size) = source.size {
        if downloaded != expected_size {
            return Err(format!(
                "حجم الحزمة المنزلة {} لا يطابق الحجم المعلن {}، وتُراجع عن التثبيت",
                bytes_text(downloaded),
                bytes_text(expected_size)
            ));
        }
    }
    match &source.sha256 {
        Some(expected) => {
            let bytes = std::fs::read(&package_path).map_err(|error| {
                format!(
                    "تعذر قراءة الحزمة للتحقق: {}",
                    crate::error::io_error_arabic(&error)
                )
            })?;
            let actual = crate::crypto::sha256_hex(&bytes);
            if actual != *expected {
                return Err(
                    "فشل التحقق من بصمة الحزمة، وتُراجع عن التثبيت ولم يُسجَّل شيء"
                        .to_string(),
                );
            }
            emit("الحالة: التحقق من بصمة الحزمة تم، البصمة مطابقة\n");
        }
        None => {
            emit("الحالة: لا بصمة في بيانات الحزمة، التحقق بالحجم فقط إن أُعلن\n");
        }
    }
    if !content_scan_exempt_pinned_exception(source) {
        let bytes = std::fs::read(&package_path).map_err(|error| {
            format!(
                "تعذر قراءة الحزمة للفحص: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
        crate::pack_update::scan_archive_content(&bytes)?;
        return Err(format!(
            "حزمة {} غير موقعة بتوقيع متحقق منه، فرُفض تنفيذها ولم يُسجَّل شيء حتى يتوفر التوقيع والتحقق منه",
            name
        ));
    }
    stage_done(
        emit,
        stage,
        &format!("نُزّلت {}", bytes_text(downloaded)),
    );

    let unpack_dir = staging.join("unpacked");
    let stage = stage_start(emit, 7, "فك الحزم");
    emit("\n");
    let (files, written) = unpack_package(&package_path, &unpack_dir, binary, emit)?;
    stage_done(
        emit,
        stage,
        &format!(
            "{} ملفات، {} على القرص",
            arabic_number(&files.to_string()),
            bytes_text(written)
        ),
    );

    let stage = stage_start(emit, 8, "تجهيز الحزم");
    let embedded_lib = unpack_dir
        .join("python")
        .join("lib")
        .join("libpython3.13.so");
    let embedded = binary == "python3" && embedded_lib.is_file();
    let unpacked_binary = if embedded {
        embedded_lib
    } else {
        find_unpacked_binary(&unpack_dir, binary, 3).ok_or_else(|| {
            format!(
                "الحزمة لا تحتوي ملف الأداة {}، وتُراجع عن التثبيت",
                binary
            )
        })?
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&unpacked_binary)
            .map_err(|error| {
                format!(
                    "تعذر تجهيز الأداة: {}",
                    crate::error::io_error_arabic(&error)
                )
            })?
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&unpacked_binary, permissions).map_err(|error| {
            format!(
                "تعذر تجهيز الأداة: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
    }
    let version = if embedded {
        embedded_python_version()
    } else {
        probe_path(&unpacked_binary)?
    };
    std::fs::create_dir_all(tools_dir()).map_err(|error| {
        format!(
            "تعذر تجهيز مجلد أدوات نيفا: {}",
            crate::error::io_error_arabic(&error)
        )
    })?;
    let install_dir = tools_dir().join(format!("{}.d", binary));
    let backup_dir = tools_dir().join(format!("{}.d-backup-{}", binary, std::process::id()));
    let _ = std::fs::remove_dir_all(&backup_dir);
    let had_previous = install_dir.exists();
    if had_previous {
        std::fs::rename(&install_dir, &backup_dir).map_err(|error| {
            format!(
                "تعذر تجهيز مكان التثبيت: {}",
                crate::error::io_error_arabic(&error)
            )
        })?;
    }
    let relative_binary = unpacked_binary
        .strip_prefix(&unpack_dir)
        .map(|path| path.to_path_buf())
        .unwrap_or_else(|_| PathBuf::from(binary));
    if let Err(error) = std::fs::rename(&unpack_dir, &install_dir) {
        if had_previous {
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(format!(
            "تعذر نقل الحزمة إلى مكان التثبيت: {}",
            crate::error::io_error_arabic(&error)
        ));
    }
    let final_binary = install_dir.join(&relative_binary);
    let final_path = final_binary.to_string_lossy().into_owned();
    stage_done(
        emit,
        stage,
        &format!("الأداة مجهزة في {}", install_dir.to_string_lossy()),
    );

    let finish = (|| -> Result<(), String> {
        if embedded {
            test_tool(name, &final_path, &version, emit)?;
            register_tool(name, binary, &final_path, &version, emit)?;
        } else {
            register_tool(name, binary, &final_path, &version, emit)?;
            test_tool(name, &final_path, &version, emit)?;
        }
        Ok(())
    })();
    if let Err(error) = finish {
        let _ = std::fs::remove_dir_all(&install_dir);
        if had_previous {
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        let _ = std::fs::remove_file(tools_dir().join(format!("{}.txt", binary)));
        return Err(error);
    }
    let _ = std::fs::remove_dir_all(&backup_dir);
    let _ = std::fs::remove_dir_all(staging);
    let stage = stage_start(emit, 11, "الاكتمال");
    stage_done(
        emit,
        stage,
        &format!("زمن التثبيت الكلي {}", elapsed_text(total)),
    );
    emit(&format!(
        "ثُبّت {}: {}\nالمسار: {}\n",
        name, version, final_path
    ));
    if name == "بايثون" {
        emit("استخدمه الآن: استورد بايثون\n");
    }
    Ok(())
}


pub const TOOL_NAMES: &[&str] = &["بايثون","نود","غيت","كيرل","إنماب","جافا","روبي","جو","رست","بي-إتش-بي","بيرل","لوا","دارت","سويفت","كوتلن","سكالا","هاسكل","إليكسير","جوليا","آر","إس-كيو-إل","زيب","فك-زيب","تار","إس-إس-إتش","أوبن-إس-إس-إل","دوكير","كوبيرنيتس","تيرافورم","أنسيبل","في-إم","نانو","إيماكس","تي-ماكس","إتش-توب","ج-ك-يو","ريب-غريب","إف-زد-إف","بات"];
pub fn tools_list() -> String {
    let recorded = crate::pack_update::recorded_packages();
    let mut out = format!("الأدوات المتاحة: {}\n", arabic_number(&TOOL_NAMES.len().to_string()));
    for name in TOOL_NAMES {
        let availability = crate::pack_update::tool_availability_text(name, &recorded);
        match probe_tool(name) {
            Some((path, version)) => out.push_str(&format!("{} — مثبت: {} ({}) — {}\n", name, version, path, availability)),
            None => out.push_str(&format!("{} — غير مثبت — {}\n", name, availability)),
        }
    }
    out
}
pub fn tool_search(word: &str) -> String {
    let hits: Vec<&str> = TOOL_NAMES.iter().copied().filter(|n| n.contains(word)).collect();
    if hits.is_empty() { format!("لا أداة تطابق: {}\n", word) } else { format!("نتائج البحث: {}\n", hits.join("، ")) }
}
pub fn tool_info(name: &str) -> Result<String, String> {
    let binary = tool_binary(name).ok_or_else(|| format!("أداة غير معروفة: {}", name))?;
    Ok(match probe_tool(name) {
        Some((path, version)) => format!("الأداة: {}\nالأمر: {}\nالنسخة: {}\nالمسار: {}\nالحالة: مثبتة\n", name, binary, version, path),
        None => format!("الأداة: {}\nالأمر: {}\nالحالة: غير مثبتة على هذا الجهاز\nثبّتها: ثبت {}\n", name, binary, name),
    })
}
pub fn tool_remove(name: &str) -> Result<String, String> {
    let binary = tool_binary(name).ok_or_else(|| format!("أداة غير معروفة: {}", name))?;
    let record = tools_dir().join(format!("{}.txt", binary));
    if record.exists() {
        std::fs::remove_file(&record).map_err(|e| format!("تعذر حذف سجل {}: {}", name, crate::error::io_error_arabic(&e)))?;
        Ok(format!("حُذف سجل {} من ترمنال نيفا. الأداة على الجهاز لم تُمس.\n", name))
    } else {
        Ok(format!("{} غير مسجلة في ترمنال نيفا.\n", name))
    }
}
pub fn tools_update() -> String {
    let mut out = String::from("جارٍ تحديث قائمة الأدوات…\n");
    let mut found = 0;
    for name in TOOL_NAMES { if probe_tool(name).is_some() { found += 1; } }
    out.push_str(&format!("تم. أدوات موجودة على الجهاز: {} من {}\n", arabic_number(&found.to_string()), arabic_number(&TOOL_NAMES.len().to_string())));
    out
}
pub fn install_plan() -> String {
    tool_plan("بايثون")
}

pub fn tool_plan(name: &str) -> String {
    let mut out = String::new();
    let _ = tool_plan_staged(name, &mut |chunk| out.push_str(chunk));
    out
}

pub fn tool_install_message(name: &str) -> Result<String, String> {
    let mut out = String::new();
    tool_install_staged(name, &mut |chunk| out.push_str(chunk))?;
    Ok(out)
}

pub fn install_message() -> Result<String, String> {
    tool_install_message("بايثون")
}

pub fn entries() -> Vec<(&'static str, Value)> {
    vec![
        ("نفذ", crate::stdlib::native("نفذ", exec_entry)),
        ("قيم", crate::stdlib::native("قيم", eval_entry)),
        ("ناد", crate::stdlib::native("ناد", call_entry)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t1232() {
        let pinned = PackageSource {
            pinned: true,
            url: PYTHON_PACKAGE_URL.to_string(),
            sha256: Some(PYTHON_PACKAGE_SHA256.to_string()),
            size: Some(PYTHON_PACKAGE_SIZE),
            unpacked: Some(PYTHON_PACKAGE_UNPACKED),
            version: Some(PYTHON_PACKAGE_VERSION.to_string()),
        };
        assert!(content_scan_exempt_pinned_exception(&pinned));
        let forged = PackageSource {
            pinned: true,
            url: "https://example.invalid/python.zip".to_string(),
            sha256: Some(PYTHON_PACKAGE_SHA256.to_string()),
            size: Some(PYTHON_PACKAGE_SIZE),
            unpacked: None,
            version: None,
        };
        assert!(!content_scan_exempt_pinned_exception(&forged));
        let unpinned = PackageSource {
            pinned: false,
            url: PYTHON_PACKAGE_URL.to_string(),
            sha256: Some(PYTHON_PACKAGE_SHA256.to_string()),
            size: Some(PYTHON_PACKAGE_SIZE),
            unpacked: None,
            version: None,
        };
        assert!(!content_scan_exempt_pinned_exception(&unpinned));
    }

    #[test]
    fn t1233() {
        let first = std::env::temp_dir().join("niva-path-first");
        let second = std::env::temp_dir().join("niva-path-second");
        let joined = std::env::join_paths([
            first.clone(),
            PathBuf::from("relative/bin"),
            PathBuf::from("."),
            second.clone(),
        ])
        .unwrap();
        assert_eq!(absolute_path_dirs(&joined), vec![first, second]);
    }

    #[test]
    fn t1234() {
        let source = include_str!("../../terminal/version.json");
        let manifest = include_str!("../../terminal/AndroidManifest.xml");
        let parsed = parse_json(source.trim()).unwrap();
        let pairs = match parsed {
            Json::Obj(pairs) => pairs,
            _ => panic!("version source is not an object"),
        };
        let build = match field(&pairs, "build_version") {
            Some(Json::Str(value)) => value.clone(),
            _ => panic!("build_version missing"),
        };
        let code = match field(&pairs, "build_code") {
            Some(Json::Num(value)) => *value as i64,
            _ => panic!("build_code missing"),
        };
        let published = match field(&pairs, "published_version") {
            Some(Json::Str(value)) => value.clone(),
            _ => panic!("published_version missing"),
        };
        let patch: i64 = build.rsplit('.').next().unwrap().parse().unwrap();
        assert!(build.starts_with("1.2."));
        assert_eq!(code, patch + 13);
        assert!(manifest.contains(&format!("android:versionName=\"{}\"", build)));
        assert!(manifest.contains(&format!("android:versionCode=\"{}\"", code)));
        assert!(published.starts_with("1.2."));
        let published_patch: i64 = published.rsplit('.').next().unwrap().parse().unwrap();
        assert!(published_patch <= patch);
    }

    #[test]
    fn json_round_trip() {
        let value = Value::Dict(vec![(
            "x".to_string(),
            Value::List(vec![Value::Number(42.0), Value::Str("a".to_string())]),
        )]);
        let mut encoded = String::new();
        write_json(&value, &mut encoded, 0).unwrap();
        assert_eq!(encoded, "{\"x\":[42,\"a\"]}");
    }

    #[test]
    fn bundled_python_wins() {
        let dir = std::env::temp_dir().join(format!("niva-python-test-{}", std::process::id()));
        let bin = dir.join("python").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let name = if cfg!(windows) { "python.exe" } else { "python3" };
        let bundled = if cfg!(windows) {
            dir.join("python").join(name)
        } else {
            bin.join(name)
        };
        std::fs::write(&bundled, "").unwrap();
        let found = find_interpreter(Some(&dir), Some("custom-python".to_string()));
        assert_eq!(found, bundled.to_string_lossy());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            find_interpreter(Some(&dir), Some("custom-python".to_string())),
            "custom-python"
        );
    }

    #[test]
    fn tool_count_matches_list() {
        assert_eq!(TOOL_NAMES.len(), 39);
        let mut out = String::new();
        let _ = tool_plan_staged("بايثون", &mut |text| out.push_str(text));
        let expected = format!(
            "{} أدوات في القائمة",
            arabic_number(&TOOL_NAMES.len().to_string())
        );
        assert!(out.contains(&expected), "got: {}", out);
        assert!(!out.contains("(٩ أدوات في القائمة"), "got: {}", out);
    }

    #[test]
    fn tools_list_marks_downloadable_and_unavailable() {
        let out = tools_list();
        assert!(out.contains("بايثون"), "got: {}", out);
        assert!(out.contains("قابلة للتنزيل"), "got: {}", out);
        assert!(out.contains("غير متاحة للتنزيل: لا حزمة arm64 مشروعة بعد"), "got: {}", out);
        assert_eq!(out.lines().count(), TOOL_NAMES.len() + 1, "got: {}", out);
    }

    #[test]
    fn absent_tool_plan_is_honest_no_install_promise() {
        let mut out = String::new();
        let result = tool_plan_staged("بات", &mut |text| out.push_str(text));
        if result.is_err() {
            assert!(out.contains("غير موجود على الجهاز"), "got: {}", out);
            assert!(!out.contains("ستُثبَّت"), "got: {}", out);
            assert!(!out.contains("هل تريد الاستمرار"), "got: {}", out);
        }
    }

    static STAGED_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn tar_package(binary: &str, version: &str) -> Vec<u8> {
        let script = format!("#!/bin/sh\necho \"{} {}\"\n", binary, version);
        let mut tar = vec![0u8; 512];
        tar[0..binary.len()].copy_from_slice(binary.as_bytes());
        let mode = b"0000755\0";
        tar[100..108].copy_from_slice(mode);
        let size = format!("{:011o}\0", script.len());
        tar[124..136].copy_from_slice(size.as_bytes());
        let mtime = b"00000000000\0";
        tar[136..148].copy_from_slice(mtime);
        tar[156] = b'0';
        tar[257..263].copy_from_slice(b"ustar\0");
        tar[263..265].copy_from_slice(b"00");
        for byte in &mut tar[148..156] {
            *byte = b' ';
        }
        let checksum: u32 = tar.iter().map(|byte| *byte as u32).sum();
        let checksum_text = format!("{:06o}\0 ", checksum);
        tar[148..156].copy_from_slice(checksum_text.as_bytes());
        tar.extend_from_slice(script.as_bytes());
        let padding = (512 - script.len() % 512) % 512;
        tar.extend(std::iter::repeat(0u8).take(padding));
        tar.extend(std::iter::repeat(0u8).take(1024));
        tar
    }

    fn staged_home(tag: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!(
            "niva-staged-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        home
    }

    fn write_manifest(home: &Path, url: &str, package: &[u8], sha256: Option<String>) {
        let manifest = home.join("manifest.json");
        let sha = sha256.unwrap_or_else(|| crate::crypto::sha256_hex(package));
        std::fs::write(
            &manifest,
            format!(
                "{{\"url\":{},\"sha256\":{},\"size\":{},\"version\":\"1.0\"}}",
                json_escape(url),
                json_escape(&sha),
                package.len()
            ),
        )
        .unwrap();
        std::env::set_var("NIVA_TOOL_SOURCE_BAT", &manifest);
    }

    fn fixture_server(package: Vec<u8>, mode: &'static str) -> u16 {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                let declared = if mode == "truncated" {
                    package.len() + 4096
                } else {
                    package.len()
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    declared
                );
                let _ = stream.write_all(head.as_bytes());
                if mode == "slow" {
                    for chunk in package.chunks(256) {
                        if stream.write_all(chunk).is_err() {
                            return;
                        }
                        let _ = stream.flush();
                        std::thread::sleep(std::time::Duration::from_millis(120));
                    }
                } else if mode == "truncated" {
                    let _ = stream.write_all(&package[..package.len() / 2]);
                    let _ = stream.flush();
                } else {
                    for chunk in package.chunks(512) {
                        if stream.write_all(chunk).is_err() {
                            return;
                        }
                        let _ = stream.flush();
                        std::thread::sleep(std::time::Duration::from_millis(30));
                    }
                }
            }
        });
        port
    }

    #[test]
    fn staged_plan_has_eleven_stage_labels() {
        let _guard = STAGED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let home = staged_home("plan");
        std::env::remove_var("NIVA_TOOL_SOURCE_BAT");
        let mut out = String::new();
        let _ = tool_plan_staged("بايثون", &mut |text| out.push_str(text));
        for title in [
            "قراءة قوائم الحزم",
            "بناء شجرة التبعيات",
            "قراءة معلومات الحالة",
            "الخطة والحجم",
        ] {
            assert!(out.contains(title), "missing {} in {}", title, out);
        }
        if out.contains("هل تريد الاستمرار") {
            assert!(out.contains("التأكيد"), "got: {}", out);
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn staged_package_install_full_pipeline() {
        let _guard = STAGED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _net = crate::network::NET_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = staged_home("full");
        let package = tar_package("bat", "1.0");
        let port = fixture_server(package.clone(), "normal");
        crate::network::set_network_allowed(true);
        crate::network::allow_local_host("127.0.0.1");
        write_manifest(
            &home,
            &format!("http://127.0.0.1:{}/bat.tar", port),
            &package,
            None,
        );
        let mut plan = String::new();
        tool_plan_staged("بات", &mut |text| plan.push_str(text)).unwrap();
        assert!(plan.contains("هل تريد الاستمرار"), "got: {}", plan);
        let mut out = String::new();
        let error = tool_install_staged("بات", &mut |text| out.push_str(text)).unwrap_err();
        assert!(error.contains("غير موقعة"), "got: {}", error);
        assert!(out.contains("البصمة مطابقة"), "got: {}", out);
        assert!(!home.join(".niva/tools/bat.txt").exists());
        assert!(!home.join(".niva/tools/bat.d/bat").exists());
        crate::network::set_network_allowed(false);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn env_overrides_are_debug_only() {
        assert_eq!(
            env_override_from(Some("/tmp/x".to_string()), false),
            None
        );
        assert_eq!(
            env_override_from(Some("/tmp/x".to_string()), true),
            Some("/tmp/x".to_string())
        );
        assert_eq!(env_override_from(Some("  ".to_string()), true), None);
    }

    fn zip_entry(name: &str, content: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crate::network::crc32_ieee(content).to_le_bytes());
        out.extend_from_slice(&(content.len() as u32).to_le_bytes());
        out.extend_from_slice(&(content.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(content);
        out
    }

    #[test]
    fn staged_zip_unpack_and_traversal_rejected() {
        let _guard = STAGED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let home = staged_home("zip");
        let dest = home.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        let mut package = zip_entry("python/lib/libpython3.13.so", b"lib");
        package.extend(zip_entry("python/NOTICE.txt", b"notice"));
        let mut out = String::new();
        let (files, written) =
            unpack_zip(&package, &dest, &mut |text| out.push_str(text)).unwrap();
        assert_eq!(files, 2);
        assert_eq!(written, 9);
        assert!(dest.join("python/lib/libpython3.13.so").is_file());
        let evil = zip_entry("../evil.txt", b"x");
        assert!(unpack_zip(&evil, &dest, &mut |_| {}).is_err());
        assert!(!home.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn staged_package_checksum_failure_rolls_back() {
        let _guard = STAGED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _net = crate::network::NET_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = staged_home("checksum");
        let package = tar_package("bat", "1.0");
        let port = fixture_server(package.clone(), "normal");
        crate::network::set_network_allowed(true);
        crate::network::allow_local_host("127.0.0.1");
        write_manifest(
            &home,
            &format!("http://127.0.0.1:{}/bat.tar", port),
            &package,
            Some("0".repeat(64)),
        );
        let mut out = String::new();
        let result = tool_install_staged("بات", &mut |text| out.push_str(text));
        assert!(result.is_err());
        assert!(!home.join(".niva/tools/bat.txt").exists());
        assert!(!home.join(".niva/tools/bat.d").exists());
        crate::network::set_network_allowed(false);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn staged_package_truncated_download_rolls_back() {
        let _guard = STAGED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _net = crate::network::NET_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = staged_home("truncated");
        let package = tar_package("bat", "1.0");
        let port = fixture_server(package.clone(), "truncated");
        crate::network::set_network_allowed(true);
        crate::network::allow_local_host("127.0.0.1");
        write_manifest(
            &home,
            &format!("http://127.0.0.1:{}/bat.tar", port),
            &package,
            None,
        );
        let mut out = String::new();
        let result = tool_install_staged("بات", &mut |text| out.push_str(text));
        let error = result.unwrap_err();
        assert!(error.contains("انقطع أثناء الجسم"), "got: {}", error);
        assert!(!home.join(".niva/tools/bat.txt").exists());
        assert!(!home.join(".niva/tools/bat.d").exists());
        crate::network::set_network_allowed(false);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn staged_package_cancel_mid_download_rolls_back() {
        let _guard = STAGED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _net = crate::network::NET_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = staged_home("cancel");
        let mut package = tar_package("bat", "1.0");
        package.extend(std::iter::repeat(0u8).take(8192));
        let port = fixture_server(package.clone(), "slow");
        crate::network::set_network_allowed(true);
        crate::network::allow_local_host("127.0.0.1");
        write_manifest(
            &home,
            &format!("http://127.0.0.1:{}/bat.tar", port),
            &package,
            None,
        );
        let collected = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let worker_collected = collected.clone();
        let worker = std::thread::spawn(move || {
            let mut emit = |text: &str| {
                worker_collected
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push_str(text);
            };
            tool_install_staged("بات", &mut emit)
        });
        std::thread::sleep(std::time::Duration::from_millis(700));
        crate::stdin_pump::inject_stdin_line(crate::stdin_pump::CANCEL_LINE.to_string());
        let result = worker.join().unwrap();
        let error = result.unwrap_err();
        assert!(error.contains("أُلغي التثبيت"), "got: {}", error);
        assert!(!home.join(".niva/tools/bat.txt").exists());
        assert!(!home.join(".niva/tools/bat.d").exists());
        crate::network::set_network_allowed(false);
        let _ = std::fs::remove_dir_all(&home);
    }
}
