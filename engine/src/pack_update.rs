use crate::device::{parse_json, Json};
use std::path::{Path, PathBuf};

pub const REGISTRY_URL: &str = "https://niva-downloads.pages.dev/registry/manifest.json";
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
    emit(&format!("[{}/{}] {}: جارٍ… ", arabic_number(&number.to_string()), arabic_number("11"), title));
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
    std::env::var_os("NIVA_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".niva")))
        .unwrap_or_else(|| PathBuf::from(".niva"))
}

fn packs_dir() -> PathBuf { home_dir().join("packs") }
fn active_path() -> PathBuf { packs_dir().join("commands-active.json") }
fn previous_path() -> PathBuf { packs_dir().join("commands-previous.json") }

fn registry_url() -> String {
    std::env::var("NIVA_REGISTRY_URL").ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| REGISTRY_URL.to_string())
}

#[derive(Clone, Debug)]
pub struct RegistryPackage {
    pub name: String,
    pub kind: String,
    pub version: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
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

fn cancelled_error() -> String {
    "أُلغي التحديث، وتُراجع عن الملفات الجزئية، ولم يتغير شيء.".to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn progress_line(emit: &mut dyn FnMut(&str), downloaded: u64, total: Option<u64>, started: std::time::Instant) {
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
                    return result.map_err(|error| format!("تعذر الوصول إلى سجل الحزم أو تنزيل الحزمة: {}", error));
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

#[cfg(not(target_arch = "wasm32"))]
fn fetch_registry(emit: &mut dyn FnMut(&str)) -> Result<Vec<RegistryPackage>, String> {
    let staging = packs_dir().join(format!("registry-{}.json", std::process::id()));
    let result = fetch_to_file(&registry_url(), &staging, None, emit);
    let bytes = match result {
        Ok(_) => std::fs::read(&staging).map_err(|error| format!("تعذر قراءة سجل الحزم: {}", crate::error::io_error_arabic(&error))),
        Err(error) => Err(error),
    };
    let _ = std::fs::remove_file(&staging);
    parse_registry(&bytes?)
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
        packages.push(RegistryPackage {
            name: text_field(item_pairs, "name").ok_or_else(|| "سجل الحزم غير صالح: اسم حزمة مفقود".to_string())?,
            kind: text_field(item_pairs, "kind").ok_or_else(|| "سجل الحزم غير صالح: نوع حزمة مفقود".to_string())?,
            version: text_field(item_pairs, "version").ok_or_else(|| "سجل الحزم غير صالح: نسخة حزمة مفقودة".to_string())?,
            size,
            sha256: text_field(item_pairs, "sha256").ok_or_else(|| "سجل الحزم غير صالح: بصمة حزمة مفقودة".to_string())?.to_ascii_lowercase(),
            url: text_field(item_pairs, "url").ok_or_else(|| "سجل الحزم غير صالح: رابط حزمة مفقود".to_string())?,
        });
    }
    if packages.is_empty() { return Err("سجل الحزم غير صالح: لا حزم فيه".to_string()); }
    Ok(packages)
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

#[cfg(not(target_arch = "wasm32"))]
pub fn update_plan_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let stage = stage_start(emit, 1, "قراءة قوائم الحزم");
    emit("\n");
    let packages = fetch_registry(emit)?;
    stage_done(emit, stage, &format!("{} حزم في السجل", arabic_number(&packages.len().to_string())));
    let package = commands_package(&packages)?;
    let stage = stage_start(emit, 2, "بناء شجرة التبعيات");
    stage_done(emit, stage, "لا تبعيات، حزمة أوامر واحدة");
    let stage = stage_start(emit, 3, "قراءة معلومات الحالة");
    let active_version = active_pack().map(|pack| pack.version).unwrap_or(1);
    stage_done(emit, stage, &format!("حزمة الأوامر الحالية نسخة {}، نسخة الترمنال لا تتغير", arabic_number(&active_version.to_string())));
    let stage = stage_start(emit, 4, "الخطة والحجم");
    let new_version = version_number(&package.version);
    if new_version <= active_version {
        stage_done(emit, stage, &format!("لا تحديث أحدث: السجل نسخة {}", arabic_number(&new_version.to_string())));
        return Err("حزمة الأوامر محدثة بالفعل، ولم يتغير شيء.".to_string());
    }
    stage_done(emit, stage, &format!("حزمة جديدة: أوامر نسخة {}، حجم التنزيل: {}، بلا تحديث الترمنال كله", arabic_number(&new_version.to_string()), bytes_text(package.size)));
    emit(&format!("[{}/{}] التأكيد: هل تريد الاستمرار؟ [نعم/لا] ", arabic_number("5"), arabic_number("11")));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn update_install_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let total = std::time::Instant::now();
    let packages = fetch_registry(&mut |_| {})?;
    let package = commands_package(&packages)?;
    let active_version = active_pack().map(|pack| pack.version).unwrap_or(1);
    if version_number(&package.version) <= active_version {
        return Err("حزمة الأوامر محدثة بالفعل، ولم يتغير شيء.".to_string());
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
    let stage = stage_start(emit, 8, "فك الحزم");
    let pack = parse_pack(&bytes)?;
    if pack.version != version_number(&package.version) {
        return Err("نسخة الحزمة لا تطابق السجل، وتُراجع عن التحديث".to_string());
    }
    stage_done(emit, stage, &format!("{} أسماء أوامر جديدة، {} على القرص", arabic_number(&pack.aliases.len().to_string()), bytes_text(bytes.len() as u64)));
    let stage = stage_start(emit, 9, "تجهيز الحزم");
    let active = active_path();
    let previous = previous_path();
    let had_previous = active.exists();
    if had_previous {
        let old = std::fs::read(&active).map_err(|error| format!("تعذر حفظ الحزمة السابقة: {}", crate::error::io_error_arabic(&error)))?;
        crate::install::write_atomic(&previous, &old).map_err(|error| format!("تعذر حفظ الحزمة السابقة: {}", crate::error::io_error_arabic(&error)))?;
    }
    stage_done(emit, stage, if had_previous { "الحزمة السابقة محفوظة للرجوع" } else { "لا حزمة سابقة، الأوامر المدمجة هي الرجوع" });
    let stage = stage_start(emit, 10, "التسجيل واختبار التشغيل");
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
    stage_done(emit, stage, "سُجلت وتحقق منها، الأوامر الجديدة متاحة من الموجه التالي");
    let stage = stage_start(emit, 11, "الاكتمال");
    stage_done(emit, stage, &format!("زمن التحديث الكلي {}", elapsed_text(total)));
    emit(&format!("حُدّثت الأوامر إلى نسخة {} بتنزيل {} فقط، ونسخة الترمنال لم تتغير ولم يُستبدل التطبيق.\n", arabic_number(&pack.version.to_string()), bytes_text(package.size)));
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
        return Ok(format!("رجعت الأوامر إلى نسخة {}، ونسخة الترمنال لم تتغير.\n", arabic_number(&pack.version.to_string())));
    }
    if active.exists() {
        std::fs::remove_file(&active).map_err(|error| format!("تعذر حذف حزمة الأوامر: {}", crate::error::io_error_arabic(&error)))?;
        return Ok("رجعت الأوامر إلى المدمجة في الترمنال، ونسخة الترمنال لم تتغير.\n".to_string());
    }
    Ok("لا حزمة أوامر منزلة، الأوامر المدمجة هي الحالية.\n".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn registry_list_staged(emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    let stage = stage_start(emit, 1, "قراءة قوائم الحزم");
    emit("\n");
    let packages = fetch_registry(emit)?;
    stage_done(emit, stage, &format!("{} حزم في السجل", arabic_number(&packages.len().to_string())));
    for package in &packages {
        emit(&format!("{} — {} نسخة {}، {}\n", package.name, package.kind, package.version, bytes_text(package.size)));
    }
    emit("ثبّت حزمة بأمر: ثبت <اسم الأداة>، وحدّث الأوامر بأمر: حدث أوامر\n");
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
