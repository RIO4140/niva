use crate::error::{RioError, RioResult};
use crate::stdlib::{need_args, need_integer, need_number, need_string, HandlerCaller};
use crate::value::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub const MAX_DECLARATIONS: usize = 256;
pub const MAX_AUDIT_ENTRIES: usize = 4096;
pub const PERMISSION_NAMES: [&str; 5] = ["ذاكرة", "ملف", "شبكة", "ساعة", "عشوائية"];
pub const DIRECT_BOUNDARY_TEXT: &str = "إعلان الوصول المباشر بوابة قبول وتدقيق لكل اسم على حدة، ولا يرث إذنا من المتصل ولا من إعلان آخر: كل اسم من أسماء استطلاع الشبكة الأربعة والعشرين يحتاج إعلانه الخاص بإذن شبكة وحده، وبوابة الشبكة العامة شرط ثان مستقل. الإعلان لا يخفي حالة النظام عن اسم معلن مسموح له بالشبكة، ولا يحمي من برنامج يملك أصلا إذن الشبكة والإعلان معا.";
pub const DIRECT_INTROSPECTION_NAMES: [&str; 24] = [
    "عناويني",
    "عنوان_واجهة",
    "عناويني_مختصرة",
    "عناويني_json",
    "مساراتي",
    "مسار_لمضيف",
    "حالة_الشبكة",
    "جيراني",
    "جار",
    "إحصاءات_الشبكة",
    "إحصاءات_التوجيه",
    "قواعد_التوجيه",
    "عناوين_البث",
    "قواعد_الجدار",
    "اتصالاتي",
    "المستمعة",
    "الجسور",
    "طوابير_الحركة",
    "إحصاءات_الحركة",
    "معلومات_الجهاز",
    "إحصاءات_البروتوكول",
    "راقب_التغييرات",
    "معدل_الحركة",
    "من_المتصل",
];
pub const BOUNDARY_TEXT: &str = "الأذونات المعلنة بوابة قبول وتدقيق فقط، وليست عزلا: الكود الأجنبي يعمل داخل عملية نيفا نفسها بصلاحياتها الكاملة، وتحميل المكتبة يشغل مهيئاتها، ونداؤه قد يصل إلى الذاكرة والملفات والشبكة والساعة والعشوائية بصرف النظر عن المعلن، وقد ينهي العملية. لا تعلن إلا مكتبة تثق بها ثقة كاملة.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signature {
    IntFromNone,
    IntFromInt,
    IntFromTwoInts,
    FloatFromFloat,
}

impl Signature {
    fn parse(name: &str, line: usize, col: usize) -> RioResult<Self> {
        match name {
            "صحيح_بلا_معامل" => Ok(Self::IntFromNone),
            "صحيح_من_صحيح" => Ok(Self::IntFromInt),
            "صحيح_من_صحيحين" => Ok(Self::IntFromTwoInts),
            "عشري_من_عشري" => Ok(Self::FloatFromFloat),
            other => Err(RioError::runtime(
                format!(
                    "نوع النداء الأجنبي {} غير مدعوم (المدعوم: صحيح_بلا_معامل، صحيح_من_صحيح، صحيح_من_صحيحين، عشري_من_عشري)",
                    other
                ),
                line,
                col,
            )),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::IntFromNone => "صحيح_بلا_معامل",
            Self::IntFromInt => "صحيح_من_صحيح",
            Self::IntFromTwoInts => "صحيح_من_صحيحين",
            Self::FloatFromFloat => "عشري_من_عشري",
        }
    }

    fn arity(self) -> usize {
        match self {
            Self::IntFromNone => 0,
            Self::IntFromInt | Self::FloatFromFloat => 1,
            Self::IntFromTwoInts => 2,
        }
    }
}

fn parse_permissions(names: &[String], line: usize, col: usize) -> RioResult<u8> {
    let mut mask: u8 = 0;
    for name in names {
        let bit = match PERMISSION_NAMES.iter().position(|known| known == name) {
            Some(index) => 1u8 << index,
            None => {
                return Err(RioError::runtime(
                    format!(
                        "إذن أجنبي غير معروف: {} (المعروف: ذاكرة، ملف، شبكة، ساعة، عشوائية)",
                        name
                    ),
                    line,
                    col,
                ))
            }
        };
        if mask & bit != 0 {
            return Err(RioError::runtime(
                format!("إذن أجنبي مكرر: {}", name),
                line,
                col,
            ));
        }
        mask |= bit;
    }
    Ok(mask)
}

fn permission_names(mask: u8) -> Vec<String> {
    PERMISSION_NAMES
        .iter()
        .enumerate()
        .filter(|(index, _)| mask & (1u8 << index) != 0)
        .map(|(_, name)| name.to_string())
        .collect()
}

fn valid_symbol(symbol: &str) -> bool {
    let mut chars = symbol.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    symbol.len() <= 256
        && chars.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

struct Declaration {
    name: String,
    symbol: String,
    signature: Signature,
    permissions: u8,
    handle: usize,
    function: usize,
}

struct AuditEntry {
    action: &'static str,
    name: String,
    symbol: String,
    permissions: u8,
}

#[derive(Default)]
struct Registry {
    declarations: Vec<Declaration>,
    direct_declarations: Vec<String>,
    audit: Vec<AuditEntry>,
    direct_audit: Vec<AuditEntry>,
}

impl Registry {
    fn find(&self, name: &str) -> Option<usize> {
        self.declarations.iter().position(|entry| entry.name == name)
    }

    fn record(&mut self, action: &'static str, name: &str, symbol: &str, permissions: u8) {
        if self.audit.len() < MAX_AUDIT_ENTRIES {
            self.audit.push(AuditEntry {
                action,
                name: name.to_string(),
                symbol: symbol.to_string(),
                permissions,
            });
        }
    }

    fn declare(
        &mut self,
        name: &str,
        library_display: &str,
        library_path: &Path,
        symbol: &str,
        signature_name: &str,
        permission_list: &[String],
        line: usize,
        col: usize,
    ) -> RioResult<Value> {
        if name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_whitespace) {
            return Err(RioError::runtime(
                "اسم الإعلان الأجنبي يجب أن يكون نصا واحدا غير فارغ",
                line,
                col,
            ));
        }
        if self.find(name).is_some() {
            return Err(RioError::runtime(
                format!(
                    "الإعلان الأجنبي {} موجود أصلا؛ ألغه أولا قبل إعادة إعلانه بأذونات أخرى",
                    name
                ),
                line,
                col,
            ));
        }
        if self.declarations.len() >= MAX_DECLARATIONS {
            return Err(RioError::runtime(
                "تجاوز عدد الإعلانات الأجنبية الحد الأقصى",
                line,
                col,
            ));
        }
        if self.audit.len() >= MAX_AUDIT_ENTRIES {
            return Err(RioError::runtime(
                "سجل تدقيق النداءات الأجنبية ممتلئ، والإعلان الجديد مرفوض",
                line,
                col,
            ));
        }
        let permissions = parse_permissions(permission_list, line, col)?;
        let signature = Signature::parse(signature_name, line, col)?;
        if !valid_symbol(symbol) {
            return Err(RioError::runtime(
                format!("رمز أجنبي غير صالح: {}", symbol),
                line,
                col,
            ));
        }
        let (handle, function) = load_symbol(library_path, symbol).ok_or_else(|| {
            RioError::runtime(
                format!(
                    "المكتبة الأجنبية للإعلان {} غير قابلة للتحميل أو الرمز {} غير موجود فيها",
                    name, symbol
                ),
                line,
                col,
            )
        })?;
        self.declarations.push(Declaration {
            name: name.to_string(),
            symbol: symbol.to_string(),
            signature,
            permissions,
            handle,
            function,
        });
        self.record("أعلن", name, symbol, permissions);
        Ok(declaration_value(
            name,
            library_display,
            symbol,
            signature,
            permissions,
        ))
    }

    fn call(&mut self, name: &str, args: &[Value], line: usize, col: usize) -> RioResult<Value> {
        let index = match self.find(name) {
            Some(index) => index,
            None => {
                self.record("رفض", name, "", 0);
                return Err(RioError::runtime(
                    format!(
                        "النداء الأجنبي {} غير معلن؛ أعلنه أولا بأذونات صريحة",
                        name
                    ),
                    line,
                    col,
                ));
            }
        };
        let signature = self.declarations[index].signature;
        if args.len() != signature.arity() {
            return Err(RioError::runtime(
                format!(
                    "النداء الأجنبي {} يتوقع {} معاملات لكن أعطيت {}",
                    name,
                    signature.arity(),
                    args.len()
                ),
                line,
                col,
            ));
        }
        let mut integers = [0i64; 2];
        let mut float = 0f64;
        match signature {
            Signature::IntFromNone => {}
            Signature::IntFromInt => {
                integers[0] = need_integer("أجنبي.ناد", &args[0], line, col)?;
            }
            Signature::IntFromTwoInts => {
                integers[0] = need_integer("أجنبي.ناد", &args[0], line, col)?;
                integers[1] = need_integer("أجنبي.ناد", &args[1], line, col)?;
            }
            Signature::FloatFromFloat => {
                float = need_number("أجنبي.ناد", &args[0], line, col)?;
            }
        }
        if self.audit.len() >= MAX_AUDIT_ENTRIES {
            return Err(RioError::runtime(
                "سجل تدقيق النداءات الأجنبية ممتلئ، والنداء مرفوض قبل تنفيذه",
                line,
                col,
            ));
        }
        let permissions = self.declarations[index].permissions;
        let symbol = self.declarations[index].symbol.clone();
        let function = self.declarations[index].function;
        self.record("ناد", name, &symbol, permissions);
        let result = unsafe { invoke(signature, function, integers, float) };
        Ok(result)
    }

    fn revoke(&mut self, name: &str) -> bool {
        match self.find(name) {
            Some(index) => {
                let declaration = self.declarations.remove(index);
                self.record(
                    "ألغ",
                    &declaration.name,
                    &declaration.symbol,
                    declaration.permissions,
                );
                close_library(declaration.handle);
                true
            }
            None => false,
        }
    }

    fn clear(&mut self) {
        for declaration in self.declarations.drain(..) {
            close_library(declaration.handle);
        }
        self.direct_declarations.clear();
        self.audit.clear();
        self.direct_audit.clear();
    }

    fn record_direct(&mut self, action: &'static str, name: &str) {
        if self.direct_audit.len() < MAX_AUDIT_ENTRIES {
            self.direct_audit.push(AuditEntry {
                action,
                name: format!("شبكة.{}", name),
                symbol: name.to_string(),
                permissions: 1 << 2,
            });
        }
    }

    fn declare_direct(
        &mut self,
        name: &str,
        permission_list: &[String],
        line: usize,
        col: usize,
    ) -> RioResult<Value> {
        if !DIRECT_INTROSPECTION_NAMES.contains(&name) {
            return Err(RioError::runtime(
                format!(
                    "اسم الوصول المباشر شبكة.{} غير معروف في قائمة استطلاع الشبكة المعلنة",
                    name
                ),
                line,
                col,
            ));
        }
        let permissions = parse_permissions(permission_list, line, col)?;
        if permissions != (1 << 2) {
            return Err(RioError::runtime(
                format!(
                    "الوصول المباشر شبكة.{} يتطلب إذن شبكة وحده، بلا زيادة ولا نقصان",
                    name
                ),
                line,
                col,
            ));
        }
        if self.direct_declarations.iter().any(|entry| entry == name) {
            return Err(RioError::runtime(
                format!(
                    "إعلان الوصول المباشر شبكة.{} موجود أصلا؛ ألغه أولا قبل إعادة إعلانه",
                    name
                ),
                line,
                col,
            ));
        }
        if self.direct_audit.len() >= MAX_AUDIT_ENTRIES {
            return Err(RioError::runtime(
                "سجل تدقيق الوصول المباشر ممتلئ، والإعلان الجديد مرفوض",
                line,
                col,
            ));
        }
        self.direct_declarations.push(name.to_string());
        self.record_direct("أعلن", name);
        Ok(Value::Dict(vec![
            (
                "اسم".to_string(),
                Value::Str(format!("شبكة.{}", name)),
            ),
            (
                "أذونات".to_string(),
                Value::List(vec![Value::Str("شبكة".to_string())]),
            ),
        ]))
    }

    fn require_direct(&mut self, name: &str, line: usize, col: usize) -> RioResult<()> {
        if !self.direct_declarations.iter().any(|entry| entry == name) {
            self.record_direct("رفض", name);
            return Err(RioError::runtime(
                format!(
                    "الوصول المباشر شبكة.{} غير معلن؛ أعلنه أولا في وصول بإذن شبكة وحده",
                    name
                ),
                line,
                col,
            ));
        }
        if self.direct_audit.len() >= MAX_AUDIT_ENTRIES {
            return Err(RioError::runtime(
                "سجل تدقيق الوصول المباشر ممتلئ، والوصول مرفوض قبل تنفيذه",
                line,
                col,
            ));
        }
        if let Err(error) = crate::network::require_network_allowed(line, col) {
            self.record_direct("رفض", name);
            return Err(error);
        }
        self.record_direct("ناد", name);
        Ok(())
    }

    fn revoke_direct(&mut self, name: &str) -> bool {
        match self
            .direct_declarations
            .iter()
            .position(|entry| entry == name)
        {
            Some(index) => {
                self.direct_declarations.remove(index);
                self.record_direct("ألغ", name);
                true
            }
            None => false,
        }
    }
}

fn declaration_value(
    name: &str,
    library: &str,
    symbol: &str,
    signature: Signature,
    permissions: u8,
) -> Value {
    Value::Dict(vec![
        ("اسم".to_string(), Value::Str(name.to_string())),
        ("مكتبة".to_string(), Value::Str(library.to_string())),
        ("رمز".to_string(), Value::Str(symbol.to_string())),
        (
            "نوع".to_string(),
            Value::Str(signature.name().to_string()),
        ),
        (
            "أذونات".to_string(),
            Value::List(
                permission_names(permissions)
                    .into_iter()
                    .map(Value::Str)
                    .collect(),
            ),
        ),
    ])
}

#[cfg(unix)]
fn load_symbol(path: &Path, symbol: &str) -> Option<(usize, usize)> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};
    use std::os::unix::ffi::OsStrExt;
    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }
    let path_c = CString::new(path.as_os_str().as_bytes()).ok()?;
    let symbol_c = CString::new(symbol).ok()?;
    unsafe {
        let handle = dlopen(path_c.as_ptr(), 2);
        if handle.is_null() {
            return None;
        }
        let function = dlsym(handle, symbol_c.as_ptr());
        if function.is_null() {
            dlclose(handle);
            return None;
        }
        Some((handle as usize, function as usize))
    }
}

#[cfg(unix)]
fn close_library(handle: usize) {
    use std::os::raw::{c_int, c_void};
    extern "C" {
        fn dlclose(handle: *mut c_void) -> c_int;
    }
    if handle != 0 {
        unsafe {
            dlclose(handle as *mut c_void);
        }
    }
}

#[cfg(windows)]
fn load_symbol(path: &Path, symbol: &str) -> Option<(usize, usize)> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_void};
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn LoadLibraryW(filename: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let symbol_c = CString::new(symbol).ok()?;
    unsafe {
        let handle = LoadLibraryW(wide.as_ptr());
        if handle.is_null() {
            return None;
        }
        let function = GetProcAddress(handle, symbol_c.as_ptr());
        if function.is_null() {
            FreeLibrary(handle);
            return None;
        }
        Some((handle as usize, function as usize))
    }
}

#[cfg(windows)]
fn close_library(handle: usize) {
    use std::os::raw::c_void;
    extern "system" {
        fn FreeLibrary(module: *mut c_void) -> i32;
    }
    if handle != 0 {
        unsafe {
            FreeLibrary(handle as *mut c_void);
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn load_symbol(_path: &Path, _symbol: &str) -> Option<(usize, usize)> {
    None
}

#[cfg(not(any(unix, windows)))]
fn close_library(_handle: usize) {}

unsafe fn invoke(signature: Signature, function: usize, integers: [i64; 2], float: f64) -> Value {
    match signature {
        Signature::IntFromNone => {
            let foreign: unsafe extern "C" fn() -> i64 = std::mem::transmute(function);
            Value::Number(foreign() as f64)
        }
        Signature::IntFromInt => {
            let foreign: unsafe extern "C" fn(i64) -> i64 = std::mem::transmute(function);
            Value::Number(foreign(integers[0]) as f64)
        }
        Signature::IntFromTwoInts => {
            let foreign: unsafe extern "C" fn(i64, i64) -> i64 =
                std::mem::transmute(function);
            Value::Number(foreign(integers[0], integers[1]) as f64)
        }
        Signature::FloatFromFloat => {
            let foreign: unsafe extern "C" fn(f64) -> f64 = std::mem::transmute(function);
            Value::Number(foreign(float))
        }
    }
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

pub fn reset() {
    REGISTRY.with(|registry| registry.borrow_mut().clear());
}

pub(crate) fn require_direct(name: &str, line: usize, col: usize) -> RioResult<()> {
    REGISTRY.with(|registry| registry.borrow_mut().require_direct(name, line, col))
}

fn audit_value(entries: &[AuditEntry]) -> Value {
    Value::List(
        entries
            .iter()
            .map(|entry| {
                Value::Dict(vec![
                    (
                        "فعل".to_string(),
                        Value::Str(entry.action.to_string()),
                    ),
                    ("اسم".to_string(), Value::Str(entry.name.clone())),
                    ("رمز".to_string(), Value::Str(entry.symbol.clone())),
                    (
                        "أذونات".to_string(),
                        Value::List(
                            permission_names(entry.permissions)
                                .into_iter()
                                .map(Value::Str)
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    )
}

fn declare_entry(
    ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("أجنبي.أعلن", args, 5, line, col)?;
    let name = need_string("أجنبي.أعلن", &args[0], line, col)?;
    let library = need_string("أجنبي.أعلن", &args[1], line, col)?;
    let symbol = need_string("أجنبي.أعلن", &args[2], line, col)?;
    let signature = need_string("أجنبي.أعلن", &args[3], line, col)?;
    let permission_values = match &args[4] {
        Value::List(items) => items.clone(),
        other => {
            return Err(RioError::typ(
                format!(
                    "الدالة أجنبي.أعلن تتوقع قائمة أذونات لكن أعطيت {}",
                    other.type_name()
                ),
                line,
                col,
            ))
        }
    };
    let mut permissions = Vec::new();
    for item in &permission_values {
        permissions.push(need_string("أجنبي.أعلن", item, line, col)?);
    }
    let policy = ctx.server_file_policy();
    let cwd: PathBuf = ctx.server_cwd();
    let resolved = policy.resolve_in(&cwd, &library, line, col)?;
    REGISTRY.with(|registry| {
        registry.borrow_mut().declare(
            &name,
            &library,
            &resolved,
            &symbol,
            &signature,
            &permissions,
            line,
            col,
        )
    })
}

fn call_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    if args.is_empty() {
        return Err(RioError::runtime(
            "الدالة أجنبي.ناد تتوقع اسم الإعلان أولا",
            line,
            col,
        ));
    }
    let name = need_string("أجنبي.ناد", &args[0], line, col)?;
    REGISTRY.with(|registry| registry.borrow_mut().call(&name, &args[1..], line, col))
}

fn revoke_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("أجنبي.ألغ_الإعلان", args, 1, line, col)?;
    let name = need_string("أجنبي.ألغ_الإعلان", &args[0], line, col)?;
    Ok(Value::Bool(
        REGISTRY.with(|registry| registry.borrow_mut().revoke(&name)),
    ))
}

fn declared_permissions_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("أجنبي.أذونات_معلنة", args, 1, line, col)?;
    let name = need_string("أجنبي.أذونات_معلنة", &args[0], line, col)?;
    REGISTRY.with(|registry| {
        let registry = registry.borrow();
        match registry.find(&name) {
            Some(index) => Ok(Value::List(
                permission_names(registry.declarations[index].permissions)
                    .into_iter()
                    .map(Value::Str)
                    .collect(),
            )),
            None => Err(RioError::runtime(
                format!(
                    "النداء الأجنبي {} غير معلن؛ أعلنه أولا بأذونات صريحة",
                    name
                ),
                line,
                col,
            )),
        }
    })
}

fn audit_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("أجنبي.سجل_التدقيق", args, 0, line, col)?;
    REGISTRY.with(|registry| Ok(audit_value(&registry.borrow().audit)))
}

fn boundary_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("أجنبي.حد_الحماية", args, 0, line, col)?;
    Ok(Value::Str(BOUNDARY_TEXT.to_string()))
}

fn permission_list_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("أجنبي.قائمة_الأذونات", args, 0, line, col)?;
    Ok(Value::List(
        PERMISSION_NAMES
            .iter()
            .map(|name| Value::Str(name.to_string()))
            .collect(),
    ))
}

pub fn entries() -> Vec<(&'static str, Value)> {
    vec![
        (
            "أعلن",
            crate::stdlib::native("أعلن", declare_entry),
        ),
        ("ناد", crate::stdlib::native("ناد", call_entry)),
        (
            "ألغ_الإعلان",
            crate::stdlib::native("ألغ_الإعلان", revoke_entry),
        ),
        (
            "أذونات_معلنة",
            crate::stdlib::native("أذونات_معلنة", declared_permissions_entry),
        ),
        (
            "سجل_التدقيق",
            crate::stdlib::native("سجل_التدقيق", audit_entry),
        ),
        (
            "حد_الحماية",
            crate::stdlib::native("حد_الحماية", boundary_entry),
        ),
        (
            "قائمة_الأذونات",
            crate::stdlib::native("قائمة_الأذونات", permission_list_entry),
        ),
    ]
}

fn direct_declare_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("وصول.أعلن", args, 2, line, col)?;
    let name = need_string("وصول.أعلن", &args[0], line, col)?;
    let permission_values = match &args[1] {
        Value::List(items) => items.clone(),
        other => {
            return Err(RioError::typ(
                format!(
                    "الدالة وصول.أعلن تتوقع قائمة أذونات لكن أعطيت {}",
                    other.type_name()
                ),
                line,
                col,
            ))
        }
    };
    let mut permissions = Vec::new();
    for item in &permission_values {
        permissions.push(need_string("وصول.أعلن", item, line, col)?);
    }
    REGISTRY.with(|registry| {
        registry
            .borrow_mut()
            .declare_direct(&name, &permissions, line, col)
    })
}

fn direct_revoke_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("وصول.ألغ_الإعلان", args, 1, line, col)?;
    let name = need_string("وصول.ألغ_الإعلان", &args[0], line, col)?;
    Ok(Value::Bool(
        REGISTRY.with(|registry| registry.borrow_mut().revoke_direct(&name)),
    ))
}

fn direct_declared_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("وصول.أسماء_معلنة", args, 0, line, col)?;
    REGISTRY.with(|registry| {
        Ok(Value::List(
            registry
                .borrow()
                .direct_declarations
                .iter()
                .map(|name| Value::Str(format!("شبكة.{}", name)))
                .collect(),
        ))
    })
}

fn direct_audit_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("وصول.سجل_التدقيق", args, 0, line, col)?;
    REGISTRY.with(|registry| Ok(audit_value(&registry.borrow().direct_audit)))
}

fn direct_boundary_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("وصول.حد_الحماية", args, 0, line, col)?;
    Ok(Value::Str(DIRECT_BOUNDARY_TEXT.to_string()))
}

fn direct_names_entry(
    _ctx: &mut dyn HandlerCaller,
    args: &[Value],
    line: usize,
    col: usize,
) -> RioResult<Value> {
    need_args("وصول.قائمة_الاستطلاع", args, 0, line, col)?;
    Ok(Value::List(
        DIRECT_INTROSPECTION_NAMES
            .iter()
            .map(|name| Value::Str(format!("شبكة.{}", name)))
            .collect(),
    ))
}

pub fn direct_entries() -> Vec<(&'static str, Value)> {
    vec![
        (
            "أعلن",
            crate::stdlib::native("أعلن", direct_declare_entry),
        ),
        (
            "ألغ_الإعلان",
            crate::stdlib::native("ألغ_الإعلان", direct_revoke_entry),
        ),
        (
            "أسماء_معلنة",
            crate::stdlib::native("أسماء_معلنة", direct_declared_entry),
        ),
        (
            "سجل_التدقيق",
            crate::stdlib::native("سجل_التدقيق", direct_audit_entry),
        ),
        (
            "حد_الحماية",
            crate::stdlib::native("حد_الحماية", direct_boundary_entry),
        ),
        (
            "قائمة_الاستطلاع",
            crate::stdlib::native("قائمة_الاستطلاع", direct_names_entry),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system_library() -> Option<PathBuf> {
        let candidates = [
            "libc.so.6",
            "/usr/lib/libc.so.6",
            "/lib64/libc.so.6",
            "libSystem.B.dylib",
            "/usr/lib/libSystem.B.dylib",
            "msvcrt.dll",
            "C:\\Windows\\System32\\msvcrt.dll",
        ];
        candidates.iter().map(PathBuf::from).find(|path| {
            match load_symbol(path, "labs") {
                Some((handle, _)) => {
                    close_library(handle);
                    true
                }
                None => false,
            }
        })
    }

    #[test]
    fn t0136() {
        let mut registry = Registry::default();
        let error = registry
            .call("غير_معلن", &[Value::Number(1.0)], 1, 1)
            .unwrap_err();
        assert!(error.message.contains("غير معلن"), "{}", error.message);
        assert_eq!(registry.audit.len(), 1);
        assert_eq!(registry.audit[0].action, "رفض");
        assert_eq!(registry.audit[0].name, "غير_معلن");
        assert_eq!(registry.audit[0].permissions, 0);
    }

    #[test]
    fn t0137() {
        let mut registry = Registry::default();
        let missing = Path::new("missing-foreign-library");
        let unknown = registry
            .declare(
                "أ",
                "missing",
                missing,
                "labs",
                "صحيح_من_صحيح",
                &["قرص".to_string()],
                1,
                1,
            )
            .unwrap_err();
        assert!(unknown.message.contains("غير معروف"), "{}", unknown.message);
        let duplicate = registry
            .declare(
                "أ",
                "missing",
                missing,
                "labs",
                "صحيح_من_صحيح",
                &["ملف".to_string(), "ملف".to_string()],
                1,
                1,
            )
            .unwrap_err();
        assert!(duplicate.message.contains("مكرر"), "{}", duplicate.message);
        assert!(registry.declarations.is_empty());
    }

    #[test]
    fn t0138() {
        let Some(library) = system_library() else {
            return;
        };
        let mut registry = Registry::default();
        registry
            .declare(
                "قيمة_مطلقة",
                "system",
                &library,
                "labs",
                "صحيح_من_صحيح",
                &["ذاكرة".to_string()],
                1,
                1,
            )
            .unwrap();
        let widened = registry
            .declare(
                "قيمة_مطلقة",
                "system",
                &library,
                "labs",
                "صحيح_من_صحيح",
                &["ذاكرة".to_string(), "شبكة".to_string()],
                1,
                1,
            )
            .unwrap_err();
        assert!(widened.message.contains("موجود أصلا"), "{}", widened.message);
        let sibling = registry
            .call("أخ", &[Value::Number(-1.0)], 1, 1)
            .unwrap_err();
        assert!(sibling.message.contains("غير معلن"), "{}", sibling.message);
        let wrong_arity = registry.call("قيمة_مطلقة", &[], 1, 1).unwrap_err();
        assert!(
            wrong_arity.message.contains("يتوقع 1 معاملات"),
            "{}",
            wrong_arity.message
        );
        let result = registry
            .call("قيمة_مطلقة", &[Value::Number(-42.0)], 1, 1)
            .unwrap();
        assert!(matches!(result, Value::Number(value) if value == 42.0));
        assert_eq!(
            permission_names(registry.declarations[0].permissions),
            vec!["ذاكرة".to_string()]
        );
        let call_audit = registry
            .audit
            .iter()
            .find(|entry| entry.action == "ناد")
            .unwrap();
        assert_eq!(call_audit.name, "قيمة_مطلقة");
        assert_eq!(call_audit.symbol, "labs");
        assert_eq!(permission_names(call_audit.permissions), vec!["ذاكرة"]);
        assert!(registry.revoke("قيمة_مطلقة"));
        let after_revoke = registry
            .call("قيمة_مطلقة", &[Value::Number(-1.0)], 1, 1)
            .unwrap_err();
        assert!(
            after_revoke.message.contains("غير معلن"),
            "{}",
            after_revoke.message
        );
    }

    #[test]
    fn t0139() {
        let mut registry = Registry::default();
        crate::network::set_network_allowed(true);
        let undeclared = registry.require_direct("عناويني", 1, 1).unwrap_err();
        assert!(
            undeclared.message.contains("غير معلن"),
            "{}",
            undeclared.message
        );
        let too_wide = registry
            .declare_direct(
                "عناويني",
                &["شبكة".to_string(), "ملف".to_string()],
                1,
                1,
            )
            .unwrap_err();
        assert!(too_wide.message.contains("وحده"), "{}", too_wide.message);
        registry
            .declare_direct("عناويني", &["شبكة".to_string()], 1, 1)
            .unwrap();
        let sibling = registry.require_direct("مساراتي", 1, 1).unwrap_err();
        assert!(sibling.message.contains("غير معلن"), "{}", sibling.message);
        registry.require_direct("عناويني", 1, 1).unwrap();
        crate::network::set_network_allowed(false);
        let gate_closed = registry.require_direct("عناويني", 1, 1).unwrap_err();
        assert!(
            gate_closed.message.contains("الشبكة مغلقة"),
            "{}",
            gate_closed.message
        );
        let actions: Vec<&str> = registry
            .direct_audit
            .iter()
            .map(|entry| entry.action)
            .collect();
        assert_eq!(actions, vec!["رفض", "أعلن", "رفض", "ناد", "رفض"]);
        assert!(registry
            .direct_audit
            .iter()
            .all(|entry| permission_names(entry.permissions) == vec!["شبكة"]));
        assert!(registry.revoke_direct("عناويني"));
        let after_revoke = registry.require_direct("عناويني", 1, 1).unwrap_err();
        assert!(
            after_revoke.message.contains("غير معلن"),
            "{}",
            after_revoke.message
        );
    }

    #[test]
    fn t0140() {
        let Some(library) = system_library() else {
            return;
        };
        let mut registry = Registry::default();
        let declared = registry
            .declare(
                "صامت",
                "system",
                &library,
                "labs",
                "صحيح_من_صحيح",
                &[],
                1,
                1,
            )
            .unwrap();
        match declared {
            Value::Dict(pairs) => {
                let permissions = pairs
                    .iter()
                    .find(|(key, _)| key == "أذونات")
                    .map(|(_, value)| value.clone())
                    .unwrap();
                assert!(matches!(permissions, Value::List(items) if items.is_empty()));
            }
            other => panic!("unexpected declaration value: {:?}", other),
        }
        registry.clear();
    }
}
