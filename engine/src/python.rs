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
                    format!("تعذر تشغيل بايثون {}: {}", interpreter, error),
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
                RioError::runtime(format!("تعذر إرسال الطلب إلى بايثون: {}", error), line, col)
            })?;
        let output = child.wait_with_output().map_err(|error| {
            RioError::runtime(format!("تعذر انتظار بايثون: {}", error), line, col)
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
        _ => None,
    }
}

pub fn install_plan() -> String {
    tool_plan("بايثون")
}

pub fn tool_plan(name: &str) -> String {
    format!("جارٍ قراءة قوائم الحزم… تم\nجارٍ بناء شجرة التبعيات… تم\nجارٍ قراءة معلومات الحالة… تم\nستُثبَّت الحزم الإضافية التالية:\n  {}\nالحزم الجديدة التالية ستُثبَّت:\n  {}\n٠ حزمة محدّثة، ١ حزمة جديدة، ٠ حزمة للإزالة\nحجم التنزيل: ٠ بايت\nمساحة القرص الإضافية المطلوبة: ٠ بايت\nهل تريد الاستمرار؟ [نعم/لا] ", name, name)
}

pub fn tool_install_message(name: &str) -> Result<String, String> {
    if name == "بايثون" {
        return install_message();
    }
    let binary = tool_binary(name).ok_or_else(|| format!("أداة غير معروفة: {}. الأدوات: بايثون، نود، غيت، كيرل، إنماب، جافا، روبي، جو، رست", name))?;
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    {
        let _ = binary;
        return Err(format!("{} غير مدعومة في هذا المحرك بعد", name));
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        let output = Command::new(binary).arg("--version").output().map_err(|error| format!("تعذر العثور على {} {}: {}", name, binary, error))?;
        let version = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)).lines().next().unwrap_or("").trim().to_string();
        if version.is_empty() {
            return Err(format!("تعذر التحقق من {}", name));
        }
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        let tools = home.join(".niva").join("tools");
        std::fs::create_dir_all(&tools).map_err(|error| format!("تعذر تجهيز مجلد أدوات نيفا: {}", error))?;
        std::fs::write(tools.join(format!("{}.txt", binary)), format!("{}\n{}\n", binary, version)).map_err(|error| format!("تعذر حفظ إعداد {}: {}", name, error))?;
        Ok(format!("جارٍ اختيار الحزمة {}…\nجارٍ فك حزمة {}…\nجارٍ إعداد {} ({})…\nجارٍ معالجة المشغّلات…\nثُبّت {}: {}\nالمسار: {}\n", name, name, name, version, name, version, binary))
    }
}

pub fn install_message() -> Result<String, String> {
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    {
        return Err("بايثون غير مدعومة في هذا المحرك بعد".to_string());
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|dir| dir.to_path_buf()));
        let interpreter = find_interpreter(exe_dir.as_deref(), std::env::var("NIVA_PYTHON").ok());
        let output = Command::new(&interpreter)
            .arg("--version")
            .output()
            .map_err(|error| format!("تعذر العثور على بايثون {}: {}", interpreter, error))?;
        let version = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .trim()
        .to_string();
        if !output.status.success() || version.is_empty() {
            return Err(format!("تعذر التحقق من بايثون {}", interpreter));
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let tools = home.join(".niva").join("tools");
        std::fs::create_dir_all(&tools)
            .map_err(|error| format!("تعذر تجهيز مجلد أدوات نيفا: {}", error))?;
        std::fs::write(
            tools.join("python.txt"),
            format!("{}
{}
", interpreter, version),
        )
        .map_err(|error| format!("تعذر حفظ إعداد بايثون: {}", error))?;
        Ok(format!(
            "جارٍ اختيار الحزمة بايثون…\nجارٍ فك حزمة بايثون…\nجارٍ إعداد بايثون ({})…\nجارٍ معالجة المشغّلات…\nثُبّت بايثون: {}\nالمسار: {}\nاستخدمه الآن: استورد بايثون\n",
            version, version, interpreter
        ))
    }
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
}
