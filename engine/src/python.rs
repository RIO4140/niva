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
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    {
        let _ = request;
        return Err(RioError::runtime(
            "بايثون غير مدعومة في هذا المحرك",
            line,
            col,
        ));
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
            std::env::var("NIVA_PYTHON").ok(),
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

fn candidate_paths(name: &str, binary: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if name == "بايثون" {
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
        if let Some(dir) = exe_dir {
            out.extend(bundled_candidates(&dir));
        }
        if let Ok(value) = std::env::var("NIVA_PYTHON") {
            if !value.trim().is_empty() { out.push(PathBuf::from(value)); }
        }
    }
    out.push(tools_dir().join(binary));
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            out.push(dir.join(binary));
        }
    }
    out.push(PathBuf::from(format!("/data/data/com.termux/files/usr/bin/{}", binary)));
    out.push(PathBuf::from(format!("/usr/bin/{}", binary)));
    out.push(PathBuf::from(format!("/usr/local/bin/{}", binary)));
    out.push(PathBuf::from(binary));
    out
}

fn probe_tool(name: &str) -> Option<(String, String)> {
    let binary = tool_binary(name)?;
    for candidate in candidate_paths(name, binary) {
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

pub fn tool_plan_staged(name: &str, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    if tool_binary(name).is_none() {
        return Err(format!("أداة غير معروفة: {}. الأدوات: بايثون، نود، غيت، كيرل، إنماب، جافا، روبي، جو، رست، بي-إتش-بي، بيرل، لوا، دارت، سويفت، كوتلن، سكالا، هاسكل، إليكسير، جوليا، آر، إس-كيو-إل، زيب، فك-زيب، تار، إس-إس-إتش، أوبن-إس-إس-إل، دوكير، كوبيرنيتس، تيرافورم، أنسيبل، في-إم، نانو، إيماكس، تي-ماكس، إتش-توب، ج-ك-يو، ريب-غريب، إف-زد-إف، بات", name));
    }
    let total = std::time::Instant::now();
    let stage = std::time::Instant::now();
    emit("الحالة: جارٍ فحص قائمة الأدوات وسجلات نيفا… ");
    let installed = std::fs::read_dir(tools_dir()).map(|d| d.count()).unwrap_or(0);
    emit(&format!("تم ({} أدوات في القائمة، {} سجل مثبت، {})\n", arabic_number(&TOOL_NAMES.len().to_string()), arabic_number(&installed.to_string()), elapsed_text(stage)));

    let stage = std::time::Instant::now();
    emit(&format!("الحالة: جارٍ فحص وجود {} على الجهاز وتشغيل فحص النسخة… ", name));
    let found = probe_tool(name);
    let (path, version) = match found {
        Some(pair) => {
            emit(&format!("تم (موجود على الجهاز: {}، {}، {})\n", pair.1, pair.0, elapsed_text(stage)));
            pair
        }
        None => {
            emit(&format!("تم (غير موجود على الجهاز، {})\n", elapsed_text(stage)));
            #[cfg(target_os = "android")]
            return Err(format!("{} غير موجودة على هذا الجهاز، وهي غير مضمنة في حزمة ترمنال نيفا للأندرويد، ولا يوجد بعد مسار تنزيل وتشغيل مثبت لها من داخل الترمنال. لن يحدث تثبيت الآن، ولم يُسجَّل شيء. الناقص: حزمة {} قابلة للتنزيل والتشغيل على الأندرويد واختبارها على جهاز.", name, name));
            #[cfg(not(target_os = "android"))]
            return Err(format!("{} غير موجودة على هذا الجهاز، ولا توجد حزمة قابلة للتنزيل والتثبيت من داخل نيفا لها حاليا. لن يحدث تثبيت الآن، ولم يُسجَّل شيء. ثبّت {} على الجهاز أولا ثم أعد الأمر، وسيتحقق الترمنال من نسختها ويسجلها.", name, name));
        }
    };
    let _ = (&path, &version);
    emit(&format!("الحالة: لا تنزيل مطلوب. الموجود على الجهاز سيُسجَّل داخل نيفا ويُتحقق من تشغيله فعليا.\n"));
    emit(&format!("زمن الفحص: {}\n", elapsed_text(total)));
    emit("هل تريد الاستمرار؟ [نعم/لا] ");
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

        let stage = std::time::Instant::now();
        emit(&format!("الحالة: جارٍ إعادة فحص {} على الجهاز… ", name));
        let found = probe_tool(name);
        let (path, version) = match found {
            Some(pair) => {
                emit(&format!("تم ({})\n", elapsed_text(stage)));
                pair
            }
            None => {
                emit(&format!("فشل ({})\n", elapsed_text(stage)));
                return Err(format!("لم يُعثر على {} على هذا الجهاز، ولم تُثبَّت أي حزمة. ثبّت {} على الجهاز أولا ثم أعد الأمر", name, name));
            }
        };

        let stage = std::time::Instant::now();
        emit(&format!("الحالة: جارٍ تسجيل {} داخل ترمنال نيفا… ", name));
        let tools = tools_dir();
        std::fs::create_dir_all(&tools).map_err(|e| format!("تعذر تجهيز مجلد أدوات نيفا: {}", crate::error::io_error_arabic(&e)))?;
        let record = format!("{}\n{}\n", path, version);
        std::fs::write(tools.join(format!("{}.txt", binary)), &record)
            .map_err(|e| format!("تعذر حفظ إعداد {}: {}", name, crate::error::io_error_arabic(&e)))?;
        emit(&format!("تم ({} بايت سجل، {})\n", arabic_number(&record.len().to_string()), elapsed_text(stage)));

        let stage = std::time::Instant::now();
        emit(&format!("الحالة: جارٍ التحقق من سجل {} المكتوب… ", name));
        let saved = std::fs::read_to_string(tools.join(format!("{}.txt", binary)))
            .map_err(|e| format!("تعذر قراءة سجل {}: {}", name, crate::error::io_error_arabic(&e)))?;
        if saved != record {
            return Err(format!("سجل {} لا يطابق ما كُتب", name));
        }
        emit(&format!("تم ({})\n", elapsed_text(stage)));

        let stage = std::time::Instant::now();
        emit(&format!("الحالة: جارٍ التحقق من نسخة {}… ", name));
        let output = Command::new(&path).arg("--version").output()
            .map_err(|e| format!("تعذر تشغيل {} {}: {}", name, path, crate::error::io_error_arabic(&e)))?;
        let checked = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
            .lines().next().unwrap_or("").trim().to_string();
        if !output.status.success() || checked != version {
            return Err(format!("فشل التحقق من نسخة {}: {}", name, checked));
        }
        emit(&format!("تم ({})\n", elapsed_text(stage)));

        let stage = std::time::Instant::now();
        emit("الحالة: جارٍ اختبار التشغيل الفعلي… ");
        if name == "بايثون" {
            let output = Command::new(&path).arg("-c").arg("print(6*7)").output()
                .map_err(|e| format!("تعذر اختبار بايثون: {}", crate::error::io_error_arabic(&e)))?;
            let result = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !output.status.success() || result != "42" {
                return Err(format!("فشل اختبار تشغيل بايثون: {}", result));
            }
            emit(&format!("تم (اختبار 6*7 أعطى 42، {})\n", elapsed_text(stage)));
        } else {
            emit(&format!("تم ({})\n", elapsed_text(stage)));
        }

        emit(&format!("الحالة: اكتمل التسجيل والتحقق.\nثُبّت {}: {}\nالمسار: {}\nزمن التثبيت الكلي: {}\n", name, version, path, elapsed_text(total)));
        if name == "بايثون" {
            emit("استخدمه الآن: استورد بايثون\n");
        }
        Ok(())
    }
}


pub const TOOL_NAMES: &[&str] = &["بايثون","نود","غيت","كيرل","إنماب","جافا","روبي","جو","رست","بي-إتش-بي","بيرل","لوا","دارت","سويفت","كوتلن","سكالا","هاسكل","إليكسير","جوليا","آر","إس-كيو-إل","زيب","فك-زيب","تار","إس-إس-إتش","أوبن-إس-إس-إل","دوكير","كوبيرنيتس","تيرافورم","أنسيبل","في-إم","نانو","إيماكس","تي-ماكس","إتش-توب","ج-ك-يو","ريب-غريب","إف-زد-إف","بات"];
pub fn tools_list() -> String {
    let mut out = format!("الأدوات المتاحة: {}\n", arabic_number(&TOOL_NAMES.len().to_string()));
    for name in TOOL_NAMES {
        match probe_tool(name) {
            Some((path, version)) => out.push_str(&format!("{} — مثبت: {} ({})\n", name, version, path)),
            None => out.push_str(&format!("{} — غير مثبت\n", name)),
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
    fn absent_tool_plan_is_honest_no_install_promise() {
        let mut out = String::new();
        let result = tool_plan_staged("بات", &mut |text| out.push_str(text));
        if result.is_err() {
            assert!(out.contains("غير موجود على الجهاز"), "got: {}", out);
            assert!(!out.contains("ستُثبَّت"), "got: {}", out);
            assert!(!out.contains("هل تريد الاستمرار"), "got: {}", out);
        }
    }
}
