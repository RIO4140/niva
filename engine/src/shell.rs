//! وحدة الصدفة — الدفعة 12 المسار أ (صدفة-73 فصاعدا، §94).
//!
//! دوال أصلية لحالات الصدفة التفاعلية: تصحيح الإملاء
//! والتتبع والتحميل التلقائي وتعريف الأعداد ومواقع
//! الأوامر وتوسيع المعاملات وأحداث المحفوظات
//! واستبدال العمليات وتوسيع الأقواس والمطابقة
//! التقريبية ومطابقة الملفات والأدلة المسماة
//! والإكمال السياقي وواصفات وحدات الصدفة وتحرير
//! السطر على نمط readline.
//!
//! معظم الدوال خالصة (مدخلات صريحة ← مخرجات حتمية)
//! بلا اعتماد على نظام الملفات أو الساعة، فتصلح
//! لحالات التكافؤ. الحالات ذات الحالة المشتركة
//! (التتبع والتحميل التلقائي والأدلة المسماة وحلقة
//! القتل) تحفظ حالتها في قفل عام واحد لكل عملية.

use crate::error::{RioError, RioResult};
use crate::stdlib::{HandlerCaller, NativeFn};
use crate::value::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// حالة الصدفة المشتركة بين استدعاءات العملية الواحدة.
#[derive(Default)]
struct حالة {
    تتبع_الكل: bool,
    تتبع_المصدر: bool,
    تحميل_تلقائي: Vec<String>,
    أدلة_مسماة: HashMap<String, String>,
    حلقة_قتل: Vec<String>,
}

fn الحالة() -> &'static Mutex<حالة> {
    static الخلية: OnceLock<Mutex<حالة>> = OnceLock::new();
    الخلية.get_or_init(|| Mutex::new(حالة::default()))
}

// ---------- مساعدات وسائط ----------

fn خطأ_تشغيل(رسالة: String, سطر: usize, عمود: usize) -> RioError {
    RioError::runtime(رسالة, سطر, عمود)
}

fn تحقق_العدد(
    عرض: &str,
    وسائط: &[Value],
    متوقع: usize,
    سطر: usize,
    عمود: usize,
) -> RioResult<()> {
    if وسائط.len() != متوقع {
        return Err(خطأ_تشغيل(
            format!(
                "الدالة {} تتوقع {} معاملات لكن أعطيت {}",
                عرض,
                متوقع,
                وسائط.len()
            ),
            سطر,
            عمود,
        ));
    }
    Ok(())
}

fn خذ_نصا(عرض: &str, قيمة: &Value, سطر: usize, عمود: usize) -> RioResult<String> {
    match قيمة {
        Value::Str(ن) => Ok(ن.clone()),
        غيره => Err(RioError::typ(
            format!("الدالة {} تتوقع نصا لكن أعطيت {}", عرض, غيره.type_name()),
            سطر,
            عمود,
        )),
    }
}

fn خذ_عددا(عرض: &str, قيمة: &Value, سطر: usize, عمود: usize) -> RioResult<f64> {
    match قيمة {
        Value::Number(ن) => Ok(*ن),
        غيره => Err(RioError::typ(
            format!("الدالة {} تتوقع عددا لكن أعطيت {}", عرض, غيره.type_name()),
            سطر,
            عمود,
        )),
    }
}

fn خذ_صحيحا(عرض: &str, قيمة: &Value, سطر: usize, عمود: usize) -> RioResult<i64> {
    let ن = خذ_عددا(عرض, قيمة, سطر, عمود)?;
    if ن.fract() != 0.0 || ن.abs() >= 9.0e15 {
        return Err(RioError::typ(
            format!("الدالة {} تتوقع عددا صحيحا", عرض),
            سطر,
            عمود,
        ));
    }
    Ok(ن as i64)
}

fn خذ_منطقيا(عرض: &str, قيمة: &Value, سطر: usize, عمود: usize) -> RioResult<bool> {
    match قيمة {
        Value::Bool(ب) => Ok(*ب),
        غيره => Err(RioError::typ(
            format!(
                "الدالة {} تتوقع قيمة منطقية لكن أعطيت {}",
                عرض,
                غيره.type_name()
            ),
            سطر,
            عمود,
        )),
    }
}

fn خذ_قائمة<'أ>(عرض: &str, قيمة: &'أ Value, سطر: usize, عمود: usize) -> RioResult<&'أ [Value]> {
    match قيمة {
        Value::List(عناصر) => Ok(عناصر),
        غيره => Err(RioError::typ(
            format!(
                "الدالة {} تتوقع قائمة لكن أعطيت {}",
                عرض,
                غيره.type_name()
            ),
            سطر,
            عمود,
        )),
    }
}

fn خذ_قاموسا<'أ>(
    عرض: &str,
    قيمة: &'أ Value,
    سطر: usize,
    عمود: usize,
) -> RioResult<&'أ [(String, Value)]> {
    match قيمة {
        Value::Dict(أزواج) => Ok(أزواج),
        غيره => Err(RioError::typ(
            format!(
                "الدالة {} تتوقع قاموسا لكن أعطيت {}",
                عرض,
                غيره.type_name()
            ),
            سطر,
            عمود,
        )),
    }
}

fn حقل_نص(قاموس: &[(String, Value)], مفتاح: &str) -> Option<String> {
    قاموس.iter().find(|(ك, _)| ك == مفتاح).and_then(|(_, ق)| match ق {
        Value::Str(ن) => Some(ن.clone()),
        _ => None,
    })
}

fn حقل_عدد(قاموس: &[(String, Value)], مفتاح: &str) -> Option<f64> {
    قاموس.iter().find(|(ك, _)| ك == مفتاح).and_then(|(_, ق)| match ق {
        Value::Number(ن) => Some(*ن),
        _ => None,
    })
}

fn أصلي(اسم: &'static str, دالة: NativeFn) -> Value {
    Value::NativeFunction {
        name: اسم.to_string(),
        func: دالة,
    }
}

/// قاموس {النص، الموضع} لحالات تحرير السطر.
fn نتيجة_سطر(نص: String, موضع: usize) -> Value {
    Value::Dict(vec![
        ("النص".to_string(), Value::Str(نص)),
        ("الموضع".to_string(), Value::Number(موضع as f64)),
    ])
}

fn خذ_سطرا(
    عرض: &str,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<(Vec<char>, usize)> {
    تحقق_العدد(عرض, وسائط, 2, سطر, عمود)?;
    let نص = خذ_نصا(عرض, &وسائط[0], سطر, عمود)?;
    let موضع = خذ_صحيحا(عرض, &وسائط[1], سطر, عمود)?;
    let أحرف: Vec<char> = نص.chars().collect();
    if موضع < 0 || موضع as usize > أحرف.len() {
        return Err(خطأ_تشغيل(
            format!("الدالة {} تتوقع موضعا بين ٠ و {}", عرض, أحرف.len()),
            سطر,
            عمود,
        ));
    }
    Ok((أحرف, موضع as usize))
}

fn ادفع_قتلا(نص: &str) {
    if نص.is_empty() {
        return;
    }
    if let Ok(mut حالة) = الحالة().lock() {
        حالة.حلقة_قتل.push(نص.to_string());
        if حالة.حلقة_قتل.len() > 32 {
            حالة.حلقة_قتل.remove(0);
        }
    }
}

// ---------- §3: إملاء وتتبع ----------

/// كلمات نيفا المعروفة لتصحيح الإملاء.
fn كلمات_معروفة() -> Vec<&'static str> {
    vec![
        "اطبع", "اقرأ", "اكتب", "إذا", "وإلا", "لكل", "بينما", "دالة", "ارجع", "استورد",
        "من", "حاول", "ماعدا", "أخيرا", "صحيح", "خطأ", "لاشيء", "طول", "مدى", "نوع",
        "نص", "عدد", "قائمة", "قاموس", "انشئ", "انتظر", "أوقف", "افتح", "أغلق", "احذف",
        "ابحث", "رتب", "اعكس", "اجمع", "اطرح", "اقسم", "اضرب", "أضف", "أدخل", "اخرج",
        "نفذ", "شغل", "أكمل", "صحح", "تتبع", "وسع", "طابق", "انتقل", "استعد", "كبر",
    ]
}

fn مسافة_ليفنشتاين(أ: &str, ب: &str) -> usize {
    let أ: Vec<char> = أ.chars().collect();
    let ب: Vec<char> = ب.chars().collect();
    let mut سابق: Vec<usize> = (0..=ب.len()).collect();
    for (i, &حأ) in أ.iter().enumerate() {
        let mut حالي = vec![i + 1];
        for (j, &حb) in ب.iter().enumerate() {
            let تكلفة = if حأ == حb { 0 } else { 1 };
            حالي.push(
                (سابق[j + 1] + 1)
                    .min(حالي[j] + 1)
                    .min(سابق[j] + تكلفة),
            );
        }
        سابق = حالي;
    }
    سابق[ب.len()]
}

fn صحح_إملاء(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.صحح_إملاء", وسائط, 1, سطر, عمود)?;
    let كلمة = خذ_نصا("صدفة.صحح_إملاء", &وسائط[0], سطر, عمود)?;
    let mut أفضل = كلمة.clone();
    let mut أفضل_مسافة = usize::MAX;
    for مرشح in كلمات_معروفة() {
        let مسافة = مسافة_ليفنشتاين(&كلمة, مرشح);
        if مسافة < أفضل_مسافة {
            أفضل_مسافة = مسافة;
            أفضل = مرشح.to_string();
        }
    }
    if أفضل_مسافة <= 2 {
        Ok(Value::Str(أفضل))
    } else {
        Ok(Value::Str(كلمة))
    }
}

fn صحح_إملاء_الكل(
    سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.صحح_إملاء_الكل", وسائط, 1, سطر, عمود)?;
    let كلمات = خذ_قائمة("صدفة.صحح_إملاء_الكل", &وسائط[0], سطر, عمود)?;
    let mut خارج = Vec::new();
    for كلمة in كلمات {
        let نص = خذ_نصا("صدفة.صحح_إملاء_الكل", كلمة, سطر, عمود)?;
        خارج.push(صحح_إملاء(سياق, &[Value::Str(نص)], سطر, عمود)?);
    }
    Ok(Value::List(خارج))
}

fn انتظر_قبل_حذف_نجمة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.انتظر_قبل_حذف_نجمة", وسائط, 1, سطر, عمود)?;
    let ثواني = خذ_صحيحا("صدفة.انتظر_قبل_حذف_نجمة", &وسائط[0], سطر, عمود)?;
    if ثواني < 0 || ثواني > 60 {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.انتظر_قبل_حذف_نجمة تتوقع ثواني بين ٠ و ٦٠".to_string(),
            سطر,
            عمود,
        ));
    }
    Ok(Value::Number(ثواني as f64))
}

fn تتبع_كل_الأوامر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.تتبع_كل_الأوامر", وسائط, 1, سطر, عمود)?;
    let قيمة = خذ_منطقيا("صدفة.تتبع_كل_الأوامر", &وسائط[0], سطر, عمود)?;
    if let Ok(mut حالة) = الحالة().lock() {
        حالة.تتبع_الكل = قيمة;
    }
    Ok(Value::Bool(قيمة))
}

fn تتبع_المصدر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.تتبع_المصدر", وسائط, 1, سطر, عمود)?;
    let قيمة = خذ_منطقيا("صدفة.تتبع_المصدر", &وسائط[0], سطر, عمود)?;
    if let Ok(mut حالة) = الحالة().lock() {
        حالة.تتبع_المصدر = قيمة;
    }
    Ok(Value::Bool(قيمة))
}

// ---------- §4: دوال وأوامر ----------

fn تحميل_تلقائي_للدوال(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.تحميل_تلقائي_للدوال", وسائط, 1, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.تحميل_تلقائي_للدوال", &وسائط[0], سطر, عمود)?;
    if اسم.trim().is_empty() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.تحميل_تلقائي_للدوال تتوقع اسما غير فارغ".to_string(),
            سطر,
            عمود,
        ));
    }
    if let Ok(mut حالة) = الحالة().lock() {
        if !حالة.تحميل_تلقائي.contains(&اسم) {
            حالة.تحميل_تلقائي.push(اسم);
        }
    }
    Ok(Value::Bool(true))
}

fn ترجم_دالة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.ترجم_دالة", وسائط, 2, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.ترجم_دالة", &وسائط[0], سطر, عمود)?;
    let جسم = خذ_نصا("صدفة.ترجم_دالة", &وسائط[1], سطر, عمود)?;
    Ok(Value::Dict(vec![
        ("الاسم".to_string(), Value::Str(اسم)),
        ("الجسم".to_string(), Value::Str(جسم)),
        ("مترجمة".to_string(), Value::Bool(true)),
    ]))
}

fn عرف_عشري(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.عرف_عشري", وسائط, 2, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.عرف_عشري", &وسائط[0], سطر, عمود)?;
    let قيمة = خذ_عددا("صدفة.عرف_عشري", &وسائط[1], سطر, عمود)?;
    if اسم.trim().is_empty() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.عرف_عشري تتوقع اسما غير فارغ".to_string(),
            سطر,
            عمود,
        ));
    }
    Ok(Value::Number(قيمة))
}

fn عرف_صحيح(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.عرف_صحيح", وسائط, 2, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.عرف_صحيح", &وسائط[0], سطر, عمود)?;
    let قيمة = خذ_صحيحا("صدفة.عرف_صحيح", &وسائط[1], سطر, عمود)?;
    if اسم.trim().is_empty() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.عرف_صحيح تتوقع اسما غير فارغ".to_string(),
            سطر,
            عمود,
        ));
    }
    Ok(Value::Number(قيمة as f64))
}

fn مكعب(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.مكعب", وسائط, 1, سطر, عمود)?;
    let ن = خذ_عددا("صدفة.مكعب", &وسائط[0], سطر, عمود)?;
    Ok(Value::Number(ن * ن * ن))
}

/// ابحث عن ملف تنفيذي بالاسم في مسارات البيئة.
fn ابحث_في_المسار(اسم: &str) -> Vec<String> {
    let mut نتائج = Vec::new();
    if اسم.contains('/') {
        let مسار = std::path::Path::new(اسم);
        if مسار.is_file() {
            نتائج.push(اسم.to_string());
        }
        return نتائج;
    }
    let بيئة = std::env::var("PATH").unwrap_or_default();
    for مجلد in بيئة.split(':') {
        if مجلد.is_empty() || !std::path::Path::new(مجلد).is_absolute() {
            continue;
        }
        let مرشح = format!("{}/{}", مجلد, اسم);
        let مسار = std::path::Path::new(&مرشح);
        if مسار.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(بيانات) = std::fs::metadata(مسار) {
                    if بيانات.permissions().mode() & 0o111 != 0 {
                        نتائج.push(مرشح);
                    }
                }
            }
            #[cfg(not(unix))]
            نتائج.push(مرشح);
        }
    }
    نتائج
}

fn أين_الأمر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أين_الأمر", وسائط, 1, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.أين_الأمر", &وسائط[0], سطر, عمود)?;
    let نتائج = ابحث_في_المسار(&اسم);
    Ok(Value::Str(نتائج.into_iter().next().unwrap_or_default()))
}

fn من_أين_الأمر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.من_أين_الأمر", وسائط, 1, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.من_أين_الأمر", &وسائط[0], سطر, عمود)?;
    let نتائج: Vec<Value> = ابحث_في_المسار(&اسم)
        .into_iter()
        .map(Value::Str)
        .collect();
    Ok(Value::List(نتائج))
}

fn أي_أمر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أي_أمر", وسائط, 1, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.أي_أمر", &وسائط[0], سطر, عمود)?;
    if كلمات_معروفة().contains(&اسم.as_str()) {
        return Ok(Value::Str("مدمج".to_string()));
    }
    if !ابحث_في_المسار(&اسم).is_empty() {
        return Ok(Value::Str("خارجي".to_string()));
    }
    Ok(Value::Str("غير_موجود".to_string()))
}

fn اطبع_بخيارات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.اطبع_بخيارات", وسائط, 2, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.اطبع_بخيارات", &وسائط[0], سطر, عمود)?;
    let نهاية = خذ_نصا("صدفة.اطبع_بخيارات", &وسائط[1], سطر, عمود)?;
    Ok(Value::Str(format!("{}{}", نص, نهاية)))
}

fn أوقات_تنفيذ(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أوقات_تنفيذ", وسائط, 3, سطر, عمود)?;
    let حقيقي = خذ_عددا("صدفة.أوقات_تنفيذ", &وسائط[0], سطر, عمود)?;
    let مستخدم = خذ_عددا("صدفة.أوقات_تنفيذ", &وسائط[1], سطر, عمود)?;
    let نظام = خذ_عددا("صدفة.أوقات_تنفيذ", &وسائط[2], سطر, عمود)?;
    if حقيقي < 0.0 || مستخدم < 0.0 || نظام < 0.0 {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.أوقات_تنفيذ تتوقع أوقاتا غير سالبة".to_string(),
            سطر,
            عمود,
        ));
    }
    Ok(Value::Dict(vec![
        ("حقيقي".to_string(), Value::Number(حقيقي)),
        ("مستخدم".to_string(), Value::Number(مستخدم)),
        ("نظام".to_string(), Value::Number(نظام)),
        ("المجموع".to_string(), Value::Number(مستخدم + نظام)),
    ]))
}

// ---------- §5: توسيع المعاملات ----------

/// ترتيب قيم للعرض: الأعداد رقميا ثم النصوص معجميا.
fn مفتاح_ترتيب(قيمة: &Value) -> (u8, f64, String) {
    match قيمة {
        Value::Number(ن) => (0, *ن, String::new()),
        Value::Str(ن) => (1, 0.0, ن.clone()),
        Value::Bool(ب) => (2, if *ب { 1.0 } else { 0.0 }, String::new()),
        غيره => (3, 0.0, غيره.fmt_value()),
    }
}

fn وسع_فريد(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_فريد", وسائط, 1, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.وسع_فريد", &وسائط[0], سطر, عمود)?;
    let mut خارج: Vec<Value> = Vec::new();
    for عنصر in عناصر {
        if !خارج.contains(عنصر) {
            خارج.push(عنصر.clone());
        }
    }
    Ok(Value::List(خارج))
}

fn وسع_مرتب(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_مرتب", وسائط, 1, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.وسع_مرتب", &وسائط[0], سطر, عمود)?;
    let mut خارج: Vec<Value> = عناصر.to_vec();
    خارج.sort_by(|أ, ب| مفتاح_ترتيب(أ).partial_cmp(&مفتاح_ترتيب(ب)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(Value::List(خارج))
}

fn وسع_عكسي(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_عكسي", وسائط, 1, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.وسع_عكسي", &وسائط[0], سطر, عمود)?;
    let mut خارج: Vec<Value> = عناصر.to_vec();
    خارج.reverse();
    Ok(Value::List(خارج))
}

fn وسع_مرتب_رقميا(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_مرتب_رقميا", وسائط, 1, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.وسع_مرتب_رقميا", &وسائط[0], سطر, عمود)?;
    let mut أعداد = Vec::new();
    for عنصر in عناصر {
        أعداد.push(خذ_عددا("صدفة.وسع_مرتب_رقميا", عنصر, سطر, عمود)?);
    }
    أعداد.sort_by(|أ, ب| أ.partial_cmp(ب).unwrap_or(std::cmp::Ordering::Equal));
    Ok(Value::List(
        أعداد.into_iter().map(Value::Number).collect(),
    ))
}

fn وسع_كقائمة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_كقائمة", وسائط, 2, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_كقائمة", &وسائط[0], سطر, عمود)?;
    let فاصل = خذ_نصا("صدفة.وسع_كقائمة", &وسائط[1], سطر, عمود)?;
    if فاصل.is_empty() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.وسع_كقائمة تتوقع فاصلا غير فارغ".to_string(),
            سطر,
            عمود,
        ));
    }
    if نص.is_empty() {
        return Ok(Value::List(vec![]));
    }
    Ok(Value::List(
        نص.split(&فاصل)
            .map(|جزء| Value::Str(جزء.to_string()))
            .collect(),
    ))
}

fn وسع_مقتبس(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_مقتبس", وسائط, 1, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_مقتبس", &وسائط[0], سطر, عمود)?;
    let مهرب = نص.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(Value::Str(format!("\"{}\"", مهرب)))
}

fn وسع_بلا_اقتباس(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بلا_اقتباس", وسائط, 1, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_بلا_اقتباس", &وسائط[0], سطر, عمود)?;
    let مجرد = نص
        .strip_prefix('"')
        .and_then(|ب| ب.strip_suffix('"'))
        .or_else(|| {
            نص.strip_prefix('\'')
                .and_then(|ب| ب.strip_suffix('\''))
        })
        .unwrap_or(&نص);
    Ok(Value::Str(مجرد.to_string()))
}

/// مطابقة نمط glob: `*` و`?` و`[...]` و`[!...]` و`{أ،ب}`.
fn طابق_نمط(نمط: &[char], نص: &[char]) -> bool {
    if نمط.is_empty() {
        return نص.is_empty();
    }
    match نمط[0] {
        '*' => {
            for i in 0..=نص.len() {
                if طابق_نمط(&نمط[1..], &نص[i..]) {
                    return true;
                }
            }
            false
        }
        '?' => !نص.is_empty() && طابق_نمط(&نمط[1..], &نص[1..]),
        '[' => {
            if نص.is_empty() {
                return false;
            }
            let mut i = 1;
            let نفي = i < نمط.len() && (نمط[i] == '!' || نمط[i] == '^');
            if نفي {
                i += 1;
            }
            let mut يطابق = false;
            let حرف = نص[0];
            while i < نمط.len() && نمط[i] != ']' {
                if i + 2 < نمط.len() && نمط[i + 1] == '-' && نمط[i + 2] != ']' {
                    if حرف >= نمط[i] && حرف <= نمط[i + 2] {
                        يطابق = true;
                    }
                    i += 3;
                } else {
                    if حرف == نمط[i] {
                        يطابق = true;
                    }
                    i += 1;
                }
            }
            if i >= نمط.len() {
                return false;
            }
            if يطابق != نفي {
                طابق_نمط(&نمط[i + 1..], &نص[1..])
            } else {
                false
            }
        }
        '{' => {
            // تناوب {أ،ب}: جرّب كل بديل ثم أكمل بقية النمط.
            let mut عمق = 0;
            let mut نهاية = None;
            for (i, &ح) in نمط.iter().enumerate() {
                match ح {
                    '{' => عمق += 1,
                    '}' => {
                        عمق -= 1;
                        if عمق == 0 {
                            نهاية = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let نهاية = match نهاية {
                Some(ن) => ن,
                None => return false,
            };
            let داخل = &نمط[1..نهاية];
            let mut بدائل: Vec<&[char]> = Vec::new();
            let mut بداية = 0;
            let mut ع = 0;
            for (i, &ح) in داخل.iter().enumerate() {
                match ح {
                    '{' => ع += 1,
                    '}' => ع -= 1,
                    '،' if ع == 0 => {
                        بدائل.push(&داخل[بداية..i]);
                        بداية = i + 1;
                    }
                    _ => {}
                }
            }
            بدائل.push(&داخل[بداية..]);
            let بقية = &نمط[نهاية + 1..];
            for بديل in بدائل {
                let mut نمط_كامل: Vec<char> = بديل.to_vec();
                نمط_كامل.extend_from_slice(بقية);
                if طابق_نمط(&نمط_كامل, نص) {
                    return true;
                }
            }
            false
        }
        '\\' if نمط.len() > 1 => {
            !نص.is_empty() && نص[0] == نمط[1] && طابق_نمط(&نمط[2..], &نص[1..])
        }
        ح => !نص.is_empty() && نص[0] == ح && طابق_نمط(&نمط[1..], &نص[1..]),
    }
}

fn يطابق(نمط: &str, نص: &str) -> bool {
    let ن: Vec<char> = نمط.chars().collect();
    let م: Vec<char> = نص.chars().collect();
    طابق_نمط(&ن, &م)
}

fn وسع_بالأنماط(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالأنماط", وسائط, 2, سطر, عمود)?;
    let نمط = خذ_نصا("صدفة.وسع_بالأنماط", &وسائط[0], سطر, عمود)?;
    let أسماء = خذ_قائمة("صدفة.وسع_بالأنماط", &وسائط[1], سطر, عمود)?;
    let mut خارج = Vec::new();
    for اسم in أسماء {
        let نص = خذ_نصا("صدفة.وسع_بالأنماط", اسم, سطر, عمود)?;
        if يطابق(&نمط, &نص) {
            خارج.push(Value::Str(نص));
        }
    }
    Ok(Value::List(خارج))
}

fn وسع_بالمفاتيح(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالمفاتيح", وسائط, 1, سطر, عمود)?;
    let أزواج = خذ_قاموسا("صدفة.وسع_بالمفاتيح", &وسائط[0], سطر, عمود)?;
    Ok(Value::List(
        أزواج
            .iter()
            .map(|(ك, _)| Value::Str(ك.clone()))
            .collect(),
    ))
}

fn وسع_بالقيم(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالقيم", وسائط, 1, سطر, عمود)?;
    let أزواج = خذ_قاموسا("صدفة.وسع_بالقيم", &وسائط[0], سطر, عمود)?;
    Ok(Value::List(
        أزواج.iter().map(|(_, ق)| ق.clone()).collect(),
    ))
}

fn وسع_بالفهرس(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالفهرس", وسائط, 2, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.وسع_بالفهرس", &وسائط[0], سطر, عمود)?;
    let فهرس = خذ_صحيحا("صدفة.وسع_بالفهرس", &وسائط[1], سطر, عمود)?;
    if فهرس < 0 || فهرس as usize >= عناصر.len() {
        return Err(خطأ_تشغيل(
            format!(
                "الدالة صدفة.وسع_بالفهرس تتوقع فهرسا بين ٠ و {}",
                عناصر.len().saturating_sub(1)
            ),
            سطر,
            عمود,
        ));
    }
    Ok(عناصر[فهرس as usize].clone())
}

fn قيمة_أو_بديل(
    عرض: &str,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<(Value, Value)> {
    تحقق_العدد(عرض, وسائط, 2, سطر, عمود)?;
    Ok((وسائط[0].clone(), وسائط[1].clone()))
}

fn فارغة(قيمة: &Value) -> bool {
    match قيمة {
        Value::Str(ن) => ن.is_empty(),
        Value::Nil => true,
        Value::List(ع) => ع.is_empty(),
        Value::Bool(ب) => !ب,
        _ => false,
    }
}

fn وسع_بالبديل(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (قيمة, بديل) = قيمة_أو_بديل("صدفة.وسع_بالبديل", وسائط, سطر, عمود)?;
    if فارغة(&قيمة) {
        Ok(بديل)
    } else {
        Ok(قيمة)
    }
}

fn وسع_بالخطأ(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالخطأ", وسائط, 2, سطر, عمود)?;
    let قيمة = &وسائط[0];
    let رسالة = خذ_نصا("صدفة.وسع_بالخطأ", &وسائط[1], سطر, عمود)?;
    if فارغة(قيمة) {
        return Err(خطأ_تشغيل(رسالة, سطر, عمود));
    }
    Ok(قيمة.clone())
}

fn وسع_بالتعيين(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (قيمة, بديل) = قيمة_أو_بديل("صدفة.وسع_بالتعيين", وسائط, سطر, عمود)?;
    if فارغة(&قيمة) {
        Ok(بديل)
    } else {
        Ok(قيمة)
    }
}

fn وسع_بحذف_البداية(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بحذف_البداية", وسائط, 2, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_بحذف_البداية", &وسائط[0], سطر, عمود)?;
    let نمط = خذ_نصا("صدفة.وسع_بحذف_البداية", &وسائط[1], سطر, عمود)?;
    // أقصر بادئة مطابقة للنمط (glob) تُحذف.
    let أحرف: Vec<char> = نص.chars().collect();
    for طول in 0..=أحرف.len() {
        let بادئة: String = أحرف[..طول].iter().collect();
        if يطابق(&نمط, &بادئة) {
            let باقي: String = أحرف[طول..].iter().collect();
            return Ok(Value::Str(باقي));
        }
    }
    Ok(Value::Str(نص))
}

fn وسع_بحذف_النهاية(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بحذف_النهاية", وسائط, 2, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_بحذف_النهاية", &وسائط[0], سطر, عمود)?;
    let نمط = خذ_نصا("صدفة.وسع_بحذف_النهاية", &وسائط[1], سطر, عمود)?;
    let أحرف: Vec<char> = نص.chars().collect();
    for طول in 0..=أحرف.len() {
        let لاحقة: String = أحرف[أحرف.len() - طول..].iter().collect();
        if يطابق(&نمط, &لاحقة) {
            let باقي: String = أحرف[..أحرف.len() - طول].iter().collect();
            return Ok(Value::Str(باقي));
        }
    }
    Ok(Value::Str(نص))
}

fn وسع_بالمسار_المطلق(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالمسار_المطلق", وسائط, 1, سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.وسع_بالمسار_المطلق", &وسائط[0], سطر, عمود)?;
    if مسار.starts_with('/') {
        return Ok(Value::Str(تطبيع_مسار(&مسار)));
    }
    let حالي = std::env::current_dir()
        .map(|م| م.to_string_lossy().into_owned())
        .unwrap_or_else(|_| ".".to_string());
    Ok(Value::Str(تطبيع_مسار(&format!("{}/{}", حالي, مسار))))
}

/// تطبيع معجمي: يطوي `.` و`..` بلا لمس نظام الملفات.
fn تطبيع_مسار(مسار: &str) -> String {
    let مطلق = مسار.starts_with('/');
    let mut أجزاء: Vec<&str> = Vec::new();
    for جزء in مسار.split('/') {
        match جزء {
            "" | "." => {}
            ".." => {
                أجزاء.pop();
            }
            غيره => أجزاء.push(غيره),
        }
    }
    let mut خارج = String::new();
    if مطلق {
        خارج.push('/');
    }
    خارج.push_str(&أجزاء.join("/"));
    if خارج.is_empty() {
        خارج.push('/');
    }
    خارج
}

fn وسع_باسم_الملف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_باسم_الملف", وسائط, 1, سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.وسع_باسم_الملف", &وسائط[0], سطر, عمود)?;
    let مقصوص = مسار.trim_end_matches('/');
    let اسم = مقصوص.rsplit('/').next().unwrap_or("");
    Ok(Value::Str(اسم.to_string()))
}

fn وسع_باسم_الدليل(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_باسم_الدليل", وسائط, 1, سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.وسع_باسم_الدليل", &وسائط[0], سطر, عمود)?;
    let مقصوص = مسار.trim_end_matches('/');
    match مقصوص.rfind('/') {
        Some(0) => Ok(Value::Str("/".to_string())),
        Some(موضع) => Ok(Value::Str(مقصوص[..موضع].to_string())),
        None => Ok(Value::Str(".".to_string())),
    }
}

fn وسع_بالامتداد(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالامتداد", وسائط, 1, سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.وسع_بالامتداد", &وسائط[0], سطر, عمود)?;
    let اسم = match وسع_باسم_الملف(_سياق, وسائط, سطر, عمود)? {
        Value::Str(ن) => ن,
        _ => String::new(),
    };
    let _ = مسار;
    match اسم.rfind('.') {
        Some(0) | None => Ok(Value::Str(String::new())),
        Some(موضع) => Ok(Value::Str(اسم[موضع + 1..].to_string())),
    }
}

fn وسع_بلا_امتداد(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بلا_امتداد", وسائط, 1, سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.وسع_بلا_امتداد", &وسائط[0], سطر, عمود)?;
    let اسم = match وسع_باسم_الملف(_سياق, وسائط, سطر, عمود)? {
        Value::Str(ن) => ن,
        _ => String::new(),
    };
    let جذع = match اسم.rfind('.') {
        Some(0) | None => اسم.clone(),
        Some(موضع) => اسم[..موضع].to_string(),
    };
    let دليل = match وسع_باسم_الدليل(_سياق, وسائط, سطر, عمود)? {
        Value::Str(ن) => ن,
        _ => ".".to_string(),
    };
    if دليل == "." {
        Ok(Value::Str(جذع))
    } else if دليل == "/" {
        Ok(Value::Str(format!("/{}", جذع)))
    } else {
        Ok(Value::Str(format!("{}/{}", دليل, جذع)))
    }
}

/// محلل حسابي صغير: + - * / % وأقواس وسالب أحادي.
struct محلل_حسابي {
    أحرف: Vec<char>,
    موضع: usize,
}

impl محلل_حسابي {
    fn جديد(نص: &str) -> Self {
        محلل_حسابي {
            أحرف: نص.chars().collect(),
            موضع: 0,
        }
    }

    fn تخطى_فراغات(&mut self) {
        while self.موضع < self.أحرف.len() && self.أحرف[self.موضع].is_whitespace() {
            self.موضع += 1;
        }
    }

    fn جمع(&mut self) -> Result<f64, String> {
        let mut قيمة = self.ضرب()?;
        loop {
            self.تخطى_فراغات();
            if self.موضع >= self.أحرف.len() {
                break;
            }
            match self.أحرف[self.موضع] {
                '+' => {
                    self.موضع += 1;
                    قيمة += self.ضرب()?;
                }
                '-' => {
                    self.موضع += 1;
                    قيمة -= self.ضرب()?;
                }
                _ => break,
            }
        }
        Ok(قيمة)
    }

    fn ضرب(&mut self) -> Result<f64, String> {
        let mut قيمة = self.أحادي()?;
        loop {
            self.تخطى_فراغات();
            if self.موضع >= self.أحرف.len() {
                break;
            }
            match self.أحرف[self.موضع] {
                '*' => {
                    self.موضع += 1;
                    قيمة *= self.أحادي()?;
                }
                '/' => {
                    self.موضع += 1;
                    let مقام = self.أحادي()?;
                    if مقام == 0.0 {
                        return Err("القسمة على صفر".to_string());
                    }
                    قيمة /= مقام;
                }
                '%' => {
                    self.موضع += 1;
                    let مقام = self.أحادي()?;
                    if مقام == 0.0 {
                        return Err("القسمة على صفر".to_string());
                    }
                    قيمة %= مقام;
                }
                _ => break,
            }
        }
        Ok(قيمة)
    }

    fn أحادي(&mut self) -> Result<f64, String> {
        self.تخطى_فراغات();
        if self.موضع < self.أحرف.len() && self.أحرف[self.موضع] == '-' {
            self.موضع += 1;
            return Ok(-self.أحادي()?);
        }
        if self.موضع < self.أحرف.len() && self.أحرف[self.موضع] == '+' {
            self.موضع += 1;
        }
        self.أولي()
    }

    fn أولي(&mut self) -> Result<f64, String> {
        self.تخطى_فراغات();
        if self.موضع < self.أحرف.len() && self.أحرف[self.موضع] == '(' {
            self.موضع += 1;
            let قيمة = self.جمع()?;
            self.تخطى_فراغات();
            if self.موضع >= self.أحرف.len() || self.أحرف[self.موضع] != ')' {
                return Err("قوس غير مغلق".to_string());
            }
            self.موضع += 1;
            return Ok(قيمة);
        }
        let بداية = self.موضع;
        let mut رأى_نقطة = false;
        while self.موضع < self.أحرف.len()
            && (self.أحرف[self.موضع].is_ascii_digit()
                || ('٠'..='٩').contains(&self.أحرف[self.موضع])
                || self.أحرف[self.موضع] == '٫'
                || (!رأى_نقطة && self.أحرف[self.موضع] == '.'))
        {
            if self.أحرف[self.موضع] == '.' {
                رأى_نقطة = true;
            }
            self.موضع += 1;
        }
        if بداية == self.موضع {
            return Err("تعبير حسابي غير صالح".to_string());
        }
        let نص: String = self.أحرف[بداية..self.موضع]
            .iter()
            .map(|ح| {
                if ('٠'..='٩').contains(ح) {
                    char::from_digit(*ح as u32 - '٠' as u32, 10).unwrap()
                } else if *ح == '٫' {
                    '.'
                } else {
                    *ح
                }
            })
            .collect();
        نص.parse::<f64>()
            .map_err(|_| "تعبير حسابي غير صالح".to_string())
    }
}

fn وسع_بالتحويل_الحسابي(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_بالتحويل_الحسابي", وسائط, 1, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_بالتحويل_الحسابي", &وسائط[0], سطر, عمود)?;
    let mut محلل = محلل_حسابي::جديد(&نص);
    let قيمة = محلل
        .جمع()
        .map_err(|رسالة| خطأ_تشغيل(format!("الدالة صدفة.وسع_بالتحويل_الحسابي: {}", رسالة), سطر, عمود))?;
    محلل.تخطى_فراغات();
    if محلل.موضع != محلل.أحرف.len() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.وسع_بالتحويل_الحسابي: تعبير حسابي غير صالح".to_string(),
            سطر,
            عمود,
        ));
    }
    Ok(Value::Number(قيمة))
}

fn وسع_إلى_مصفوفة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_إلى_مصفوفة", وسائط, 1, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_إلى_مصفوفة", &وسائط[0], سطر, عمود)?;
    Ok(Value::List(
        نص.chars().map(|ح| Value::Str(ح.to_string())).collect(),
    ))
}

// ---------- §6: محفوظات واستبدال وأقواس ومطابقة ----------

fn خذ_محفوظات(
    عرض: &str,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Vec<String>> {
    تحقق_العدد(عرض, وسائط, 2, سطر, عمود)?;
    let عناصر = خذ_قائمة(عرض, &وسائط[0], سطر, عمود)?;
    let mut خارج = Vec::new();
    for عنصر in عناصر {
        خارج.push(خذ_نصا(عرض, عنصر, سطر, عمود)?);
    }
    Ok(خارج)
}

fn حدث_محفوظات_ببادئة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let محفوظات = خذ_محفوظات("صدفة.حدث_محفوظات_ببادئة", وسائط, سطر, عمود)?;
    let بادئة = خذ_نصا("صدفة.حدث_محفوظات_ببادئة", &وسائط[1], سطر, عمود)?;
    let نتيجة = محفوظات
        .iter()
        .rev()
        .find(|سطر_محفوظ| سطر_محفوظ.starts_with(&بادئة))
        .cloned()
        .unwrap_or_default();
    Ok(Value::Str(نتيجة))
}

fn حدث_محفوظات_باحتواء(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let محفوظات = خذ_محفوظات("صدفة.حدث_محفوظات_باحتواء", وسائط, سطر, عمود)?;
    let جزء = خذ_نصا("صدفة.حدث_محفوظات_باحتواء", &وسائط[1], سطر, عمود)?;
    let نتيجة = محفوظات
        .iter()
        .rev()
        .find(|سطر_محفوظ| سطر_محفوظ.contains(&جزء))
        .cloned()
        .unwrap_or_default();
    Ok(Value::Str(نتيجة))
}

fn استبدال_سريع_بالمحفوظات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.استبدال_سريع_بالمحفوظات", وسائط, 3, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.استبدال_سريع_بالمحفوظات", &وسائط[0], سطر, عمود)?;
    let قديم = خذ_نصا("صدفة.استبدال_سريع_بالمحفوظات", &وسائط[1], سطر, عمود)?;
    let جديد = خذ_نصا("صدفة.استبدال_سريع_بالمحفوظات", &وسائط[2], سطر, عمود)?;
    let آخر = عناصر
        .iter()
        .rev()
        .find_map(|عنصر| match عنصر {
            Value::Str(ن) => Some(ن.clone()),
            _ => None,
        })
        .unwrap_or_default();
    if قديم.is_empty() {
        return Ok(Value::Str(آخر));
    }
    Ok(Value::Str(آخر.replacen(&قديم, &جديد, 1)))
}

fn قاموس_استبدال(أمر: String, صيغة: String, اتجاه: &str) -> Value {
    Value::Dict(vec![
        ("الأمر".to_string(), Value::Str(أمر)),
        ("الصيغة".to_string(), Value::Str(صيغة)),
        ("الاتجاه".to_string(), Value::Str(اتجاه.to_string())),
    ])
}

fn استبدال_عمليات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.استبدال_عمليات", وسائط, 1, سطر, عمود)?;
    let أمر = خذ_نصا("صدفة.استبدال_عمليات", &وسائط[0], سطر, عمود)?;
    Ok(قاموس_استبدال(
        أمر.clone(),
        format!("<({})", أمر),
        "قراءة",
    ))
}

fn استبدال_عمليات_بالقراءة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.استبدال_عمليات_بالقراءة", وسائط, 1, سطر, عمود)?;
    let أمر = خذ_نصا("صدفة.استبدال_عمليات_بالقراءة", &وسائط[0], سطر, عمود)?;
    Ok(قاموس_استبدال(
        أمر.clone(),
        format!("<({})", أمر),
        "قراءة",
    ))
}

fn استبدال_عمليات_بالكتابة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.استبدال_عمليات_بالكتابة", وسائط, 1, سطر, عمود)?;
    let أمر = خذ_نصا("صدفة.استبدال_عمليات_بالكتابة", &وسائط[0], سطر, عمود)?;
    Ok(قاموس_استبدال(
        أمر.clone(),
        format!(">({})", أمر),
        "كتابة",
    ))
}

/// وسّع مجموعة أقواس واحدة {أ،ب} أو مدى {ن..م} داخل نص.
fn وسع_أقواس(نص: &str) -> Vec<String> {
    let أحرف: Vec<char> = نص.chars().collect();
    let mut i = 0;
    while i < أحرف.len() {
        if أحرف[i] == '{' {
            let mut عمق = 0;
            let mut نهاية = None;
            for (j, &ح) in أحرف.iter().enumerate().skip(i) {
                match ح {
                    '{' => عمق += 1,
                    '}' => {
                        عمق -= 1;
                        if عمق == 0 {
                            نهاية = Some(j);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(نهاية) = نهاية {
                let داخل: String = أحرف[i + 1..نهاية].iter().collect();
                let بدائل = بدائل_أقواس(&داخل);
                if !بدائل.is_empty() {
                    let قبل: String = أحرف[..i].iter().collect();
                    let بعد: String = أحرف[نهاية + 1..].iter().collect();
                    let mut خارج = Vec::new();
                    for بديل in بدائل {
                        for موسع in وسع_أقواس(&format!("{}{}{}", قبل, بديل, بعد)) {
                            خارج.push(موسع);
                        }
                    }
                    return خارج;
                }
            }
        }
        i += 1;
    }
    vec![نص.to_string()]
}

/// بدائل محتوى قوسين: قائمة مفصولة بفاصلة عربية، أو مدى رقمي.
fn بدائل_أقواس(داخل: &str) -> Vec<String> {
    if let Some(مدى) = مدى_أقواس(داخل) {
        return مدى;
    }
    // قائمة بدائل: قسم على الفاصلة العربية في المستوى صفر.
    let أحرف: Vec<char> = داخل.chars().collect();
    let mut بدائل: Vec<String> = Vec::new();
    let mut بداية = 0;
    let mut عمق = 0;
    for (i, &ح) in أحرف.iter().enumerate() {
        match ح {
            '{' => عمق += 1,
            '}' => عمق -= 1,
            '،' if عمق == 0 => {
                بدائل.push(أحرف[بداية..i].iter().collect());
                بداية = i + 1;
            }
            _ => {}
        }
    }
    بدائل.push(أحرف[بداية..].iter().collect());
    if بدائل.len() <= 1 {
        return vec![];
    }
    بدائل
}

/// حوّل عددا صحيحا إلى أرقام عربية مشرقية.
fn رقم_عربي(ن: i64) -> String {
    ن.to_string()
        .chars()
        .map(|ح| {
            if ح.is_ascii_digit() {
                char::from_u32('٠' as u32 + (ح as u32 - '0' as u32)).unwrap_or(ح)
            } else {
                ح
            }
        })
        .collect()
}

/// مدى {بداية..نهاية} أو {بداية..نهاية..خطوة} مع صفر بادئ.
fn مدى_أقواس(داخل: &str) -> Option<Vec<String>> {
    let أجزاء: Vec<&str> = داخل.split("..").collect();
    if أجزاء.len() < 2 || أجزاء.len() > 3 {
        return None;
    }
    let بداية = أجزاء[0].parse::<i64>().ok()?;
    let نهاية = أجزاء[1].parse::<i64>().ok()?;
    let خطوة = if أجزاء.len() == 3 {
        أجزاء[2].parse::<i64>().ok()?
    } else {
        1
    };
    if خطوة == 0 {
        return None;
    }
    let عرض = أجزاء[0].len().max(أجزاء[1].len());
    let صفر_بادئ = أجزاء[0].starts_with('0') && أجزاء[0].len() > 1
        || أجزاء[1].starts_with('0') && أجزاء[1].len() > 1;
    let mut خارج = Vec::new();
    let mut ن = بداية;
    loop {
        if خطوة > 0 && ن > نهاية {
            break;
        }
        if خطوة < 0 && ن < نهاية {
            break;
        }
        if صفر_بادئ {
            let أرقام = رقم_عربي(ن);
            let حشو = عرض.saturating_sub(أرقام.chars().count());
            خارج.push(format!("{}{}", "٠".repeat(حشو), أرقام));
        } else {
            خارج.push(رقم_عربي(ن));
        }
        match ن.checked_add(خطوة) {
            Some(تال) => ن = تال,
            None => break,
        }
        if خارج.len() > 10000 {
            break;
        }
    }
    Some(خارج)
}

fn وسع_أقواس_متداخلة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_أقواس_متداخلة", وسائط, 1, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.وسع_أقواس_متداخلة", &وسائط[0], سطر, عمود)?;
    Ok(Value::List(
        وسع_أقواس(&نص).into_iter().map(Value::Str).collect(),
    ))
}

fn قائمة_مدى(بداية: i64, نهاية: i64, خطوة: i64, عرض_صفر: usize) -> Vec<Value> {
    let mut خارج = Vec::new();
    let mut ن = بداية;
    loop {
        if خطوة > 0 && ن > نهاية {
            break;
        }
        if خطوة < 0 && ن < نهاية {
            break;
        }
        if عرض_صفر > 0 {
            let أرقام = رقم_عربي(ن);
            let حشو = عرض_صفر.saturating_sub(أرقام.chars().count());
            خارج.push(Value::Str(format!("{}{}", "٠".repeat(حشو), أرقام)));
        } else {
            خارج.push(Value::Number(ن as f64));
        }
        match ن.checked_add(خطوة) {
            Some(تال) => ن = تال,
            None => break,
        }
        if خارج.len() > 10000 {
            break;
        }
    }
    خارج
}

fn وسع_أقواس_بالمدى(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_أقواس_بالمدى", وسائط, 2, سطر, عمود)?;
    let بداية = خذ_صحيحا("صدفة.وسع_أقواس_بالمدى", &وسائط[0], سطر, عمود)?;
    let نهاية = خذ_صحيحا("صدفة.وسع_أقواس_بالمدى", &وسائط[1], سطر, عمود)?;
    let خطوة = if بداية <= نهاية { 1 } else { -1 };
    Ok(Value::List(قائمة_مدى(بداية, نهاية, خطوة, 0)))
}

fn وسع_أقواس_بالخطوة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_أقواس_بالخطوة", وسائط, 3, سطر, عمود)?;
    let بداية = خذ_صحيحا("صدفة.وسع_أقواس_بالخطوة", &وسائط[0], سطر, عمود)?;
    let نهاية = خذ_صحيحا("صدفة.وسع_أقواس_بالخطوة", &وسائط[1], سطر, عمود)?;
    let خطوة = خذ_صحيحا("صدفة.وسع_أقواس_بالخطوة", &وسائط[2], سطر, عمود)?;
    if خطوة == 0 {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.وسع_أقواس_بالخطوة تتوقع خطوة غير صفرية".to_string(),
            سطر,
            عمود,
        ));
    }
    Ok(Value::List(قائمة_مدى(بداية, نهاية, خطوة, 0)))
}

fn وسع_أقواس_بالصفر_البادئ(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وسع_أقواس_بالصفر_البادئ", وسائط, 3, سطر, عمود)?;
    let بداية = خذ_صحيحا("صدفة.وسع_أقواس_بالصفر_البادئ", &وسائط[0], سطر, عمود)?;
    let نهاية = خذ_صحيحا("صدفة.وسع_أقواس_بالصفر_البادئ", &وسائط[1], سطر, عمود)?;
    let عرض = خذ_صحيحا("صدفة.وسع_أقواس_بالصفر_البادئ", &وسائط[2], سطر, عمود)?;
    if عرض < 0 || عرض > 10 {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.وسع_أقواس_بالصفر_البادئ تتوقع عرضا بين ٠ و ١٠".to_string(),
            سطر,
            عمود,
        ));
    }
    let خطوة = if بداية <= نهاية { 1 } else { -1 };
    Ok(Value::List(قائمة_مدى(
        بداية,
        نهاية,
        خطوة,
        عرض as usize,
    )))
}

/// مطابقة تقريبية: أحرف النمط متتابعة داخل النص بالترتيب.
fn طابق_تقريبي(نمط: &str, نص: &str) -> bool {
    let نمط: Vec<char> = نمط.chars().collect();
    let نص: Vec<char> = نص.chars().collect();
    let mut موضع = 0;
    for ح in نمط {
        let mut وجد = false;
        while موضع < نص.len() {
            if نص[موضع] == ح {
                وجد = true;
                موضع += 1;
                break;
            }
            موضع += 1;
        }
        if !وجد {
            return false;
        }
    }
    true
}

fn طابق_تقريبيا(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.طابق_تقريبيا", وسائط, 2, سطر, عمود)?;
    let نمط = خذ_نصا("صدفة.طابق_تقريبيا", &وسائط[0], سطر, عمود)?;
    let نص = خذ_نصا("صدفة.طابق_تقريبيا", &وسائط[1], سطر, عمود)?;
    Ok(Value::Bool(طابق_تقريبي(&نمط, &نص)))
}

fn طابق_بلا_حساسية(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.طابق_بلا_حساسية", وسائط, 2, سطر, عمود)?;
    let نمط = خذ_نصا("صدفة.طابق_بلا_حساسية", &وسائط[0], سطر, عمود)?;
    let نص = خذ_نصا("صدفة.طابق_بلا_حساسية", &وسائط[1], سطر, عمود)?;
    Ok(Value::Bool(يطابق(
        &نمط.to_lowercase(),
        &نص.to_lowercase(),
    )))
}

/// صف ملف: قاموس {الاسم، الحجم، الوقت، الصلاحيات، النوع}.
fn خذ_صفوف_ملفات(
    عرض: &str,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
    عدد_الوسائط: usize,
) -> RioResult<Vec<(String, f64, f64, String, String)>> {
    تحقق_العدد(عرض, وسائط, عدد_الوسائط, سطر, عمود)?;
    let عناصر = خذ_قائمة(عرض, &وسائط[0], سطر, عمود)?;
    let mut صفوف = Vec::new();
    for عنصر in عناصر {
        let قاموس = خذ_قاموسا(عرض, عنصر, سطر, عمود)?;
        let اسم = حقل_نص(قاموس, "الاسم").unwrap_or_default();
        let حجم = حقل_عدد(قاموس, "الحجم").unwrap_or(0.0);
        let وقت = حقل_عدد(قاموس, "الوقت").unwrap_or(0.0);
        let صلاحيات = حقل_نص(قاموس, "الصلاحيات").unwrap_or_default();
        let نوع = حقل_نص(قاموس, "النوع").unwrap_or_default();
        صفوف.push((اسم, حجم, وقت, صلاحيات, نوع));
    }
    Ok(صفوف)
}

fn أسماء(صفوف: Vec<(String, f64, f64, String, String)>) -> Value {
    Value::List(
        صفوف
            .into_iter()
            .map(|(اسم, _, _, _, _)| Value::Str(اسم))
            .collect(),
    )
}

fn طابق_ملفات_بالحجم(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let صفوف = خذ_صفوف_ملفات("صدفة.طابق_ملفات_بالحجم", وسائط, سطر, عمود, 3)?;
    let أدنى = خذ_عددا("صدفة.طابق_ملفات_بالحجم", &وسائط[1], سطر, عمود)?;
    let أقصى = خذ_عددا("صدفة.طابق_ملفات_بالحجم", &وسائط[2], سطر, عمود)?;
    Ok(أسماء(
        صفوف
            .into_iter()
            .filter(|(_, حجم, _, _, _)| *حجم >= أدنى && *حجم <= أقصى)
            .collect(),
    ))
}

fn طابق_ملفات_بالتاريخ(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let صفوف = خذ_صفوف_ملفات("صدفة.طابق_ملفات_بالتاريخ", وسائط, سطر, عمود, 3)?;
    let من = خذ_عددا("صدفة.طابق_ملفات_بالتاريخ", &وسائط[1], سطر, عمود)?;
    let إلى = خذ_عددا("صدفة.طابق_ملفات_بالتاريخ", &وسائط[2], سطر, عمود)?;
    Ok(أسماء(
        صفوف
            .into_iter()
            .filter(|(_, _, وقت, _, _)| *وقت >= من && *وقت <= إلى)
            .collect(),
    ))
}

fn طابق_ملفات_بالصلاحيات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let صفوف = خذ_صفوف_ملفات("صدفة.طابق_ملفات_بالصلاحيات", وسائط, سطر, عمود, 2)?;
    let صلاحيات = خذ_نصا("صدفة.طابق_ملفات_بالصلاحيات", &وسائط[1], سطر, عمود)?;
    Ok(أسماء(
        صفوف
            .into_iter()
            .filter(|(_, _, _, ص, _)| ص == &صلاحيات)
            .collect(),
    ))
}

fn طابق_ملفات_بالنوع(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let صفوف = خذ_صفوف_ملفات("صدفة.طابق_ملفات_بالنوع", وسائط, سطر, عمود, 2)?;
    let نوع = خذ_نصا("صدفة.طابق_ملفات_بالنوع", &وسائط[1], سطر, عمود)?;
    Ok(أسماء(
        صفوف
            .into_iter()
            .filter(|(_, _, _, _, ن)| ن == &نوع)
            .collect(),
    ))
}

fn طابق_ملفات_بالترتيب_الزمني(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let mut صفوف = خذ_صفوف_ملفات("صدفة.طابق_ملفات_بالترتيب_الزمني", وسائط, سطر, عمود, 1)?;
    صفوف.sort_by(|أ, ب| {
        أ.2.partial_cmp(&ب.2)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(أسماء(صفوف))
}

fn طابق_ملفات_بالاسم_المعكوس(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let mut صفوف = خذ_صفوف_ملفات("صدفة.طابق_ملفات_بالاسم_المعكوس", وسائط, سطر, عمود, 1)?;
    صفوف.sort_by(|أ, ب| ب.0.cmp(&أ.0));
    Ok(أسماء(صفوف))
}

fn خذ_أسماء(
    عرض: &str,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
    عدد_الوسائط: usize,
) -> RioResult<(Vec<String>, Vec<Value>)> {
    تحقق_العدد(عرض, وسائط, عدد_الوسائط, سطر, عمود)?;
    let عناصر = خذ_قائمة(عرض, &وسائط[0], سطر, عمود)?;
    let mut أسماء = Vec::new();
    let mut قيم = Vec::new();
    for عنصر in عناصر {
        أسماء.push(خذ_نصا(عرض, عنصر, سطر, عمود)?);
        قيم.push(عنصر.clone());
    }
    Ok((أسماء, قيم))
}

fn طابق_ملفات_بالاستثناء(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أسماء, _) = خذ_أسماء("صدفة.طابق_ملفات_بالاستثناء", وسائط, سطر, عمود, 2)?;
    let نمط = خذ_نصا("صدفة.طابق_ملفات_بالاستثناء", &وسائط[1], سطر, عمود)?;
    Ok(Value::List(
        أسماء
            .into_iter()
            .filter(|اسم| !يطابق(&نمط, اسم))
            .map(Value::Str)
            .collect(),
    ))
}

fn طابق_ملفات_بالتناوب(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أسماء, _) = خذ_أسماء("صدفة.طابق_ملفات_بالتناوب", وسائط, سطر, عمود, 2)?;
    let نمط = خذ_نصا("صدفة.طابق_ملفات_بالتناوب", &وسائط[1], سطر, عمود)?;
    Ok(Value::List(
        أسماء
            .into_iter()
            .filter(|اسم| يطابق(&نمط, اسم))
            .map(Value::Str)
            .collect(),
    ))
}

fn طابق_ملفات_بالنفي(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أسماء, _) = خذ_أسماء("صدفة.طابق_ملفات_بالنفي", وسائط, سطر, عمود, 2)?;
    let نمط = خذ_نصا("صدفة.طابق_ملفات_بالنفي", &وسائط[1], سطر, عمود)?;
    Ok(Value::List(
        أسماء
            .into_iter()
            .filter(|اسم| !يطابق(&نمط, اسم))
            .map(Value::Str)
            .collect(),
    ))
}

fn طابق_ملفات_بمجموعة_أحرف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أسماء, _) = خذ_أسماء("صدفة.طابق_ملفات_بمجموعة_أحرف", وسائط, سطر, عمود, 2)?;
    let نمط = خذ_نصا("صدفة.طابق_ملفات_بمجموعة_أحرف", &وسائط[1], سطر, عمود)?;
    Ok(Value::List(
        أسماء
            .into_iter()
            .filter(|اسم| يطابق(&نمط, اسم))
            .map(Value::Str)
            .collect(),
    ))
}

fn طابق_ملفات_بمدى_رقمي(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.طابق_ملفات_بمدى_رقمي", وسائط, 3, سطر, عمود)?;
    let (أسماء, _) = خذ_أسماء("صدفة.طابق_ملفات_بمدى_رقمي", وسائط, سطر, عمود, 3)?;
    let من = خذ_صحيحا("صدفة.طابق_ملفات_بمدى_رقمي", &وسائط[1], سطر, عمود)?;
    let إلى = خذ_صحيحا("صدفة.طابق_ملفات_بمدى_رقمي", &وسائط[2], سطر, عمود)?;
    let mut خارج = Vec::new();
    for اسم in أسماء {
        let أرقام: String = اسم
            .chars()
            .filter(|ح| ح.is_ascii_digit() || ('٠'..='٩').contains(ح))
            .map(|ح| {
                if ('٠'..='٩').contains(&ح) {
                    char::from_digit(ح as u32 - '٠' as u32, 10).unwrap()
                } else {
                    ح
                }
            })
            .collect();
        if let Ok(رقم) = أرقام.parse::<i64>() {
            if رقم >= من && رقم <= إلى {
                خارج.push(Value::Str(اسم));
            }
        }
    }
    Ok(Value::List(خارج))
}

fn طابق_ملفات_بالتكرار(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أسماء, _) = خذ_أسماء("صدفة.طابق_ملفات_بالتكرار", وسائط, سطر, عمود, 2)?;
    let نمط = خذ_نصا("صدفة.طابق_ملفات_بالتكرار", &وسائط[1], سطر, عمود)?;
    Ok(Value::List(
        أسماء
            .into_iter()
            .filter(|اسم| يطابق(&نمط, اسم))
            .map(Value::Str)
            .collect(),
    ))
}

fn دليل_مسمى_ثابت(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.دليل_مسمى_ثابت", وسائط, 2, سطر, عمود)?;
    let اسم = خذ_نصا("صدفة.دليل_مسمى_ثابت", &وسائط[0], سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.دليل_مسمى_ثابت", &وسائط[1], سطر, عمود)?;
    if اسم.trim().is_empty() || مسار.trim().is_empty() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.دليل_مسمى_ثابت تتوقع اسما ومسارا غير فارغين".to_string(),
            سطر,
            عمود,
        ));
    }
    if let Ok(mut حالة) = الحالة().lock() {
        حالة.أدلة_مسماة.insert(اسم, مسار.clone());
    }
    Ok(Value::Str(مسار))
}

fn اربط_مسار_بقائمة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.اربط_مسار_بقائمة", وسائط, 2, سطر, عمود)?;
    let مسار = خذ_نصا("صدفة.اربط_مسار_بقائمة", &وسائط[0], سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.اربط_مسار_بقائمة", &وسائط[1], سطر, عمود)?;
    Ok(Value::Dict(vec![
        ("المسار".to_string(), Value::Str(مسار)),
        (
            "العناصر".to_string(),
            Value::List(عناصر.to_vec()),
        ),
        (
            "العدد".to_string(),
            Value::Number(عناصر.len() as f64),
        ),
    ]))
}

// ---------- §7: الإكمال ----------

fn رشح_ببادئة(بادئة: &str, مرشحون: Vec<String>) -> Vec<Value> {
    مرشحون
        .into_iter()
        .filter(|مرشح| مرشح.starts_with(بادئة))
        .map(Value::Str)
        .collect()
}

fn خذ_مرشحين(
    عرض: &str,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
    عدد_الوسائط: usize,
) -> RioResult<(String, Vec<String>)> {
    تحقق_العدد(عرض, وسائط, عدد_الوسائط, سطر, عمود)?;
    let بادئة = خذ_نصا(عرض, &وسائط[0], سطر, عمود)?;
    let عناصر = خذ_قائمة(عرض, &وسائط[1], سطر, عمود)?;
    let mut مرشحون = Vec::new();
    for عنصر in عناصر {
        مرشحون.push(خذ_نصا(عرض, عنصر, سطر, عمود)?);
    }
    Ok((بادئة, مرشحون))
}

fn إكمال_سياقي(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.إكمال_سياقي", وسائط, 3, سطر, عمود)?;
    let سياق_نص = خذ_نصا("صدفة.إكمال_سياقي", &وسائط[0], سطر, عمود)?;
    let بادئة = خذ_نصا("صدفة.إكمال_سياقي", &وسائط[1], سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.إكمال_سياقي", &وسائط[2], سطر, عمود)?;
    let mut مرشحون = Vec::new();
    for عنصر in عناصر {
        مرشحون.push(خذ_نصا("صدفة.إكمال_سياقي", عنصر, سطر, عمود)?);
    }
    let _ = سياق_نص;
    Ok(Value::List(رشح_ببادئة(&بادئة, مرشحون)))
}

fn أكمل_أوامر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (بادئة, مرشحون) = خذ_مرشحين("صدفة.أكمل_أوامر", وسائط, سطر, عمود, 2)?;
    Ok(Value::List(رشح_ببادئة(&بادئة, مرشحون)))
}

fn أكمل_خيارات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (بادئة, مرشحون) = خذ_مرشحين("صدفة.أكمل_خيارات", وسائط, سطر, عمود, 2)?;
    Ok(Value::List(رشح_ببادئة(&بادئة, مرشحون)))
}

fn أكمل_ملفات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (بادئة, مرشحون) = خذ_مرشحين("صدفة.أكمل_ملفات", وسائط, سطر, عمود, 2)?;
    Ok(Value::List(رشح_ببادئة(&بادئة, مرشحون)))
}

fn أكمل_متغيرات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (بادئة, مرشحون) = خذ_مرشحين("صدفة.أكمل_متغيرات", وسائط, سطر, عمود, 2)?;
    Ok(Value::List(رشح_ببادئة(&بادئة, مرشحون)))
}

fn أكمل_دوال(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (بادئة, مرشحون) = خذ_مرشحين("صدفة.أكمل_دوال", وسائط, سطر, عمود, 2)?;
    Ok(Value::List(رشح_ببادئة(&بادئة, مرشحون)))
}

fn أكمل_بالوصف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_بالوصف", وسائط, 2, سطر, عمود)?;
    let بادئة = خذ_نصا("صدفة.أكمل_بالوصف", &وسائط[0], سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_بالوصف", &وسائط[1], سطر, عمود)?;
    let mut خارج = Vec::new();
    for عنصر in عناصر {
        let قاموس = خذ_قاموسا("صدفة.أكمل_بالوصف", عنصر, سطر, عمود)?;
        let اسم = حقل_نص(قاموس, "الاسم").unwrap_or_default();
        if اسم.starts_with(&بادئة) {
            خارج.push(Value::Dict(
                قاموس.to_vec(),
            ));
        }
    }
    Ok(Value::List(خارج))
}

fn أكمل_بالتجميع(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_بالتجميع", وسائط, 2, سطر, عمود)?;
    let بادئة = خذ_نصا("صدفة.أكمل_بالتجميع", &وسائط[0], سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_بالتجميع", &وسائط[1], سطر, عمود)?;
    let mut مجموعات: Vec<(String, Vec<Value>)> = Vec::new();
    for عنصر in عناصر {
        let قاموس = خذ_قاموسا("صدفة.أكمل_بالتجميع", عنصر, سطر, عمود)?;
        let اسم = حقل_نص(قاموس, "الاسم").unwrap_or_default();
        let مجموعة = حقل_نص(قاموس, "المجموعة").unwrap_or_else(|| "أخرى".to_string());
        if !اسم.starts_with(&بادئة) {
            continue;
        }
        match مجموعات.iter_mut().find(|(م, _)| *م == مجموعة) {
            Some((_, عناصر_المجموعة)) => عناصر_المجموعة.push(Value::Str(اسم)),
            None => مجموعات.push((مجموعة, vec![Value::Str(اسم)])),
        }
    }
    Ok(Value::Dict(
        مجموعات
            .into_iter()
            .map(|(م, ع)| (م, Value::List(ع)))
            .collect(),
    ))
}

fn أكمل_بالترشيح(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_بالترشيح", وسائط, 3, سطر, عمود)?;
    let بادئة = خذ_نصا("صدفة.أكمل_بالترشيح", &وسائط[0], سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_بالترشيح", &وسائط[1], سطر, عمود)?;
    let نمط = خذ_نصا("صدفة.أكمل_بالترشيح", &وسائط[2], سطر, عمود)?;
    let mut خارج = Vec::new();
    for عنصر in عناصر {
        let نص = خذ_نصا("صدفة.أكمل_بالترشيح", عنصر, سطر, عمود)?;
        if نص.starts_with(&بادئة) && يطابق(&نمط, &نص) {
            خارج.push(Value::Str(نص));
        }
    }
    Ok(Value::List(خارج))
}

fn أكمل_قائمة_تفاعلي(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_قائمة_تفاعلي", وسائط, 2, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_قائمة_تفاعلي", &وسائط[0], سطر, عمود)?;
    let فهرس = خذ_صحيحا("صدفة.أكمل_قائمة_تفاعلي", &وسائط[1], سطر, عمود)?;
    if عناصر.is_empty() {
        return Err(خطأ_تشغيل(
            "الدالة صدفة.أكمل_قائمة_تفاعلي تتوقع قائمة غير فارغة".to_string(),
            سطر,
            عمود,
        ));
    }
    if فهرس < 0 || فهرس as usize >= عناصر.len() {
        return Err(خطأ_تشغيل(
            format!(
                "الدالة صدفة.أكمل_قائمة_تفاعلي تتوقع فهرسا بين ٠ و {}",
                عناصر.len() - 1
            ),
            سطر,
            عمود,
        ));
    }
    Ok(عناصر[فهرس as usize].clone())
}

fn أكمل_قائمة_بالبحث(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_قائمة_بالبحث", وسائط, 2, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_قائمة_بالبحث", &وسائط[0], سطر, عمود)?;
    let بحث = خذ_نصا("صدفة.أكمل_قائمة_بالبحث", &وسائط[1], سطر, عمود)?;
    let mut خارج = Vec::new();
    for عنصر in عناصر {
        let نص = خذ_نصا("صدفة.أكمل_قائمة_بالبحث", عنصر, سطر, عمود)?;
        if نص.contains(&بحث) {
            خارج.push(Value::Str(نص));
        }
    }
    Ok(Value::List(خارج))
}

fn أكمل_أوامر_من_المحفوظات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_أوامر_من_المحفوظات", وسائط, 2, سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_أوامر_من_المحفوظات", &وسائط[0], سطر, عمود)?;
    let بادئة = خذ_نصا("صدفة.أكمل_أوامر_من_المحفوظات", &وسائط[1], سطر, عمود)?;
    let mut خارج: Vec<Value> = Vec::new();
    for عنصر in عناصر {
        let نص = خذ_نصا("صدفة.أكمل_أوامر_من_المحفوظات", عنصر, سطر, عمود)?;
        let أول_كلمة = نص.split_whitespace().next().unwrap_or("");
        if أول_كلمة.starts_with(&بادئة) {
            let قيمة = Value::Str(أول_كلمة.to_string());
            if !خارج.contains(&قيمة) {
                خارج.push(قيمة);
            }
        }
    }
    Ok(Value::List(خارج))
}

fn أكمل_تلقائيا_أثناء_الكتابة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.أكمل_تلقائيا_أثناء_الكتابة", وسائط, 2, سطر, عمود)?;
    let نص = خذ_نصا("صدفة.أكمل_تلقائيا_أثناء_الكتابة", &وسائط[0], سطر, عمود)?;
    let عناصر = خذ_قائمة("صدفة.أكمل_تلقائيا_أثناء_الكتابة", &وسائط[1], سطر, عمود)?;
    let mut مطابقون: Vec<String> = Vec::new();
    for عنصر in عناصر {
        let مرشح = خذ_نصا("صدفة.أكمل_تلقائيا_أثناء_الكتابة", عنصر, سطر, عمود)?;
        if مرشح.starts_with(&نص) {
            مطابقون.push(مرشح);
        }
    }
    if مطابقون.is_empty() {
        return Ok(Value::Str(نص));
    }
    let أول: Vec<char> = مطابقون[0].chars().collect();
    let mut مشترك = أول.len();
    for مرشح in &مطابقون[1..] {
        let أحرف: Vec<char> = مرشح.chars().collect();
        let mut i = 0;
        while i < مشترك && i < أحرف.len() && أول[i] == أحرف[i] {
            i += 1;
        }
        مشترك = i;
    }
    let نتيجة: String = أول[..مشترك].iter().collect();
    Ok(Value::Str(نتيجة))
}

// ---------- §8: واصفات وحدات الصدفة ----------

fn واصف_وحدة(اسم: &str, وصف: &str, دوال: &[&str]) -> Value {
    Value::Dict(vec![
        ("الاسم".to_string(), Value::Str(اسم.to_string())),
        ("الوصف".to_string(), Value::Str(وصف.to_string())),
        (
            "الدوال".to_string(),
            Value::List(
                دوال
                    .iter()
                    .map(|د| Value::Str(د.to_string()))
                    .collect(),
            ),
        ),
    ])
}

fn وحدة_رياضيات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_رياضيات", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "رياضيات",
        "دوال رياضية للصدفة",
        &["مكعب", "جذر", "قوة", "جيب", "جيب_تمام", "لوغاريتم"],
    ))
}

fn وحدة_تعابير_نمطية(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_تعابير_نمطية", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "تعابير_نمطية",
        "مطابقة نصوص بالتعابير النمطية",
        &["طابق", "ابحث", "استبدل", "قسم", "التقط"],
    ))
}

fn وحدة_تعابير_نمطية_بيرل(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_تعابير_نمطية_بيرل", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "تعابير_نمطية_بيرل",
        "تعابير نمطية متوافقة مع بيرل",
        &["طابق", "ابحث", "استبدل", "قسم", "التقط_مسمى"],
    ))
}

fn وحدة_خصائص_ملفات(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_خصائص_ملفات", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "خصائص_ملفات",
        "قراءة خصائص الملفات",
        &["الحجم", "الوقت", "الصلاحيات", "النوع", "موجود"],
    ))
}

fn وحدة_تاريخ_ووقت(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_تاريخ_ووقت", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "تاريخ_ووقت",
        "التاريخ والوقت للصدفة",
        &["الآن", "اليوم", "صيغ", "فرق_وقت", "أضف_أيام"],
    ))
}

fn وحدة_ملفات_معينة_في_الذاكرة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_ملفات_معينة_في_الذاكرة", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "ملفات_معينة_في_الذاكرة",
        "تعيين ملفات في الذاكرة",
        &["عين", "اقرأ", "اكتب", "ألغ_التعيين", "الحجم"],
    ))
}

fn وحدة_جدولة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_جدولة", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "جدولة",
        "جدولة مهام الصدفة",
        &["جدول", "ألغ_جدولة", "قائمة_المهام", "شغّل_الآن"],
    ))
}

fn وحدة_قياس_أداء(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_قياس_أداء", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "قياس_أداء",
        "قياس أداء الأوامر",
        &["ابدأ_قياس", "أوقف_قياس", "أوقات_تنفيذ", "ملخص_قياس"],
    ))
}

fn وحدة_أرقام_عشوائية(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_أرقام_عشوائية", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "أرقام_عشوائية",
        "أرقام عشوائية للصدفة",
        &["عشوائي", "عشوائي_بين", "اختر_عشوائيا", "اخلط"],
    ))
}

fn وحدة_ملفات_مساعدة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    تحقق_العدد("صدفة.وحدة_ملفات_مساعدة", وسائط, 0, سطر, عمود)?;
    Ok(واصف_وحدة(
        "ملفات_مساعدة",
        "ملفات مساعدة مؤقتة للصدفة",
        &["أنشئ_مؤقتا", "نظف", "مسار_مؤقت", "قائمة_المؤقتات"],
    ))
}

// ---------- §9: تحرير السطر ----------

fn انتقل_حرفا_للخلف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.انتقل_حرفا_للخلف", وسائط, سطر, عمود)?;
    let جديد = موضع.saturating_sub(1);
    Ok(نتيجة_سطر(أحرف.iter().collect(), جديد))
}

fn انتقل_حرفا_للأمام(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.انتقل_حرفا_للأمام", وسائط, سطر, عمود)?;
    let جديد = (موضع + 1).min(أحرف.len());
    Ok(نتيجة_سطر(أحرف.iter().collect(), جديد))
}

fn بداية_كلمة(أحرف: &[char], موضع: usize) -> usize {
    let mut i = موضع;
    while i > 0 && أحرف[i - 1] == ' ' {
        i -= 1;
    }
    while i > 0 && أحرف[i - 1] != ' ' {
        i -= 1;
    }
    i
}

fn نهاية_كلمة(أحرف: &[char], موضع: usize) -> usize {
    let mut i = موضع;
    while i < أحرف.len() && أحرف[i] == ' ' {
        i += 1;
    }
    while i < أحرف.len() && أحرف[i] != ' ' {
        i += 1;
    }
    i
}

fn انتقل_كلمة_للخلف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.انتقل_كلمة_للخلف", وسائط, سطر, عمود)?;
    Ok(نتيجة_سطر(
        أحرف.iter().collect(),
        بداية_كلمة(&أحرف, موضع),
    ))
}

fn انتقل_كلمة_للأمام(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.انتقل_كلمة_للأمام", وسائط, سطر, عمود)?;
    Ok(نتيجة_سطر(
        أحرف.iter().collect(),
        نهاية_كلمة(&أحرف, موضع),
    ))
}

fn انتقل_لبداية_السطر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, _) = خذ_سطرا("صدفة.انتقل_لبداية_السطر", وسائط, سطر, عمود)?;
    Ok(نتيجة_سطر(أحرف.iter().collect(), 0))
}

fn انتقل_لنهاية_السطر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, _) = خذ_سطرا("صدفة.انتقل_لنهاية_السطر", وسائط, سطر, عمود)?;
    let نهاية = أحرف.len();
    Ok(نتيجة_سطر(أحرف.iter().collect(), نهاية))
}

fn احذف_حرفا(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.احذف_حرفا", وسائط, سطر, عمود)?;
    if موضع >= أحرف.len() {
        return Ok(نتيجة_سطر(أحرف.iter().collect(), موضع));
    }
    let محذوف: String = أحرف[موضع..موضع + 1].iter().collect();
    ادفع_قتلا(&محذوف);
    let mut باقي = أحرف;
    باقي.remove(موضع);
    Ok(نتيجة_سطر(باقي.iter().collect(), موضع))
}

fn احذف_كلمة_للخلف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.احذف_كلمة_للخلف", وسائط, سطر, عمود)?;
    let بداية = بداية_كلمة(&أحرف, موضع);
    let محذوف: String = أحرف[بداية..موضع].iter().collect();
    ادفع_قتلا(&محذوف);
    let mut باقي = أحرف;
    باقي.drain(بداية..موضع);
    Ok(نتيجة_سطر(باقي.iter().collect(), بداية))
}

fn احذف_حتى_نهاية_السطر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.احذف_حتى_نهاية_السطر", وسائط, سطر, عمود)?;
    let محذوف: String = أحرف[موضع..].iter().collect();
    ادفع_قتلا(&محذوف);
    let باقي: String = أحرف[..موضع].iter().collect();
    Ok(نتيجة_سطر(باقي, موضع))
}

fn احذف_حتى_بداية_السطر(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.احذف_حتى_بداية_السطر", وسائط, سطر, عمود)?;
    let محذوف: String = أحرف[..موضع].iter().collect();
    ادفع_قتلا(&محذوف);
    let باقي: String = أحرف[موضع..].iter().collect();
    Ok(نتيجة_سطر(باقي, 0))
}

fn استعد_المحذوف(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.استعد_المحذوف", وسائط, سطر, عمود)?;
    let محذوف = match الحالة().lock() {
        Ok(حالة) => حالة.حلقة_قتل.last().cloned().unwrap_or_default(),
        Err(_) => String::new(),
    };
    if محذوف.is_empty() {
        return Ok(نتيجة_سطر(أحرف.iter().collect(), موضع));
    }
    let mut باقي = أحرف;
    let إدخال: Vec<char> = محذوف.chars().collect();
    let موضع_جديد = موضع + إدخال.len();
    for (i, ح) in إدخال.into_iter().enumerate() {
        باقي.insert(موضع + i, ح);
    }
    Ok(نتيجة_سطر(باقي.iter().collect(), موضع_جديد))
}

fn بدل_آخر_حرفين(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.بدل_آخر_حرفين", وسائط, سطر, عمود)?;
    if موضع < 2 {
        return Ok(نتيجة_سطر(أحرف.iter().collect(), موضع));
    }
    let mut باقي = أحرف;
    باقي.swap(موضع - 2, موضع - 1);
    Ok(نتيجة_سطر(باقي.iter().collect(), موضع))
}

fn كبر_الكلمة(
    _سياق: &mut dyn HandlerCaller,
    وسائط: &[Value],
    سطر: usize,
    عمود: usize,
) -> RioResult<Value> {
    let (أحرف, موضع) = خذ_سطرا("صدفة.كبر_الكلمة", وسائط, سطر, عمود)?;
    let mut باقي = أحرف;
    let mut i = موضع;
    while i < باقي.len() && باقي[i] == ' ' {
        i += 1;
    }
    while i < باقي.len() && باقي[i] != ' ' {
        باقي[i] = باقي[i].to_uppercase().next().unwrap_or(باقي[i]);
        i += 1;
    }
    Ok(نتيجة_سطر(باقي.iter().collect(), موضع))
}

// ---------- جدول الوحدة ----------

/// مدخلات وحدة `صدفة` الأصلية (الدفعة 12 المسار أ).
pub fn shell_entries() -> Vec<(&'static str, Value)> {
    vec![
        // §3
        ("صحح_إملاء", أصلي("صحح_إملاء", صحح_إملاء)),
        ("صحح_إملاء_الكل", أصلي("صحح_إملاء_الكل", صحح_إملاء_الكل)),
        ("انتظر_قبل_حذف_نجمة", أصلي("انتظر_قبل_حذف_نجمة", انتظر_قبل_حذف_نجمة)),
        ("تتبع_كل_الأوامر", أصلي("تتبع_كل_الأوامر", تتبع_كل_الأوامر)),
        ("تتبع_المصدر", أصلي("تتبع_المصدر", تتبع_المصدر)),
        // §4
        ("تحميل_تلقائي_للدوال", أصلي("تحميل_تلقائي_للدوال", تحميل_تلقائي_للدوال)),
        ("ترجم_دالة", أصلي("ترجم_دالة", ترجم_دالة)),
        ("عرف_عشري", أصلي("عرف_عشري", عرف_عشري)),
        ("عرف_صحيح", أصلي("عرف_صحيح", عرف_صحيح)),
        ("مكعب", أصلي("مكعب", مكعب)),
        ("أين_الأمر", أصلي("أين_الأمر", أين_الأمر)),
        ("من_أين_الأمر", أصلي("من_أين_الأمر", من_أين_الأمر)),
        ("أي_أمر", أصلي("أي_أمر", أي_أمر)),
        ("اطبع_بخيارات", أصلي("اطبع_بخيارات", اطبع_بخيارات)),
        ("أوقات_تنفيذ", أصلي("أوقات_تنفيذ", أوقات_تنفيذ)),
        // §5
        ("وسع_فريد", أصلي("وسع_فريد", وسع_فريد)),
        ("وسع_مرتب", أصلي("وسع_مرتب", وسع_مرتب)),
        ("وسع_عكسي", أصلي("وسع_عكسي", وسع_عكسي)),
        ("وسع_مرتب_رقميا", أصلي("وسع_مرتب_رقميا", وسع_مرتب_رقميا)),
        ("وسع_كقائمة", أصلي("وسع_كقائمة", وسع_كقائمة)),
        ("وسع_مقتبس", أصلي("وسع_مقتبس", وسع_مقتبس)),
        ("وسع_بلا_اقتباس", أصلي("وسع_بلا_اقتباس", وسع_بلا_اقتباس)),
        ("وسع_بالأنماط", أصلي("وسع_بالأنماط", وسع_بالأنماط)),
        ("وسع_بالمفاتيح", أصلي("وسع_بالمفاتيح", وسع_بالمفاتيح)),
        ("وسع_بالقيم", أصلي("وسع_بالقيم", وسع_بالقيم)),
        ("وسع_بالفهرس", أصلي("وسع_بالفهرس", وسع_بالفهرس)),
        ("وسع_بالبديل", أصلي("وسع_بالبديل", وسع_بالبديل)),
        ("وسع_بالخطأ", أصلي("وسع_بالخطأ", وسع_بالخطأ)),
        ("وسع_بالتعيين", أصلي("وسع_بالتعيين", وسع_بالتعيين)),
        ("وسع_بحذف_البداية", أصلي("وسع_بحذف_البداية", وسع_بحذف_البداية)),
        ("وسع_بحذف_النهاية", أصلي("وسع_بحذف_النهاية", وسع_بحذف_النهاية)),
        ("وسع_بالمسار_المطلق", أصلي("وسع_بالمسار_المطلق", وسع_بالمسار_المطلق)),
        ("وسع_باسم_الملف", أصلي("وسع_باسم_الملف", وسع_باسم_الملف)),
        ("وسع_باسم_الدليل", أصلي("وسع_باسم_الدليل", وسع_باسم_الدليل)),
        ("وسع_بالامتداد", أصلي("وسع_بالامتداد", وسع_بالامتداد)),
        ("وسع_بلا_امتداد", أصلي("وسع_بلا_امتداد", وسع_بلا_امتداد)),
        ("وسع_بالتحويل_الحسابي", أصلي("وسع_بالتحويل_الحسابي", وسع_بالتحويل_الحسابي)),
        ("وسع_إلى_مصفوفة", أصلي("وسع_إلى_مصفوفة", وسع_إلى_مصفوفة)),
        // §6
        ("حدث_محفوظات_ببادئة", أصلي("حدث_محفوظات_ببادئة", حدث_محفوظات_ببادئة)),
        ("حدث_محفوظات_باحتواء", أصلي("حدث_محفوظات_باحتواء", حدث_محفوظات_باحتواء)),
        ("استبدال_سريع_بالمحفوظات", أصلي("استبدال_سريع_بالمحفوظات", استبدال_سريع_بالمحفوظات)),
        ("استبدال_عمليات", أصلي("استبدال_عمليات", استبدال_عمليات)),
        ("استبدال_عمليات_بالقراءة", أصلي("استبدال_عمليات_بالقراءة", استبدال_عمليات_بالقراءة)),
        ("استبدال_عمليات_بالكتابة", أصلي("استبدال_عمليات_بالكتابة", استبدال_عمليات_بالكتابة)),
        ("وسع_أقواس_متداخلة", أصلي("وسع_أقواس_متداخلة", وسع_أقواس_متداخلة)),
        ("وسع_أقواس_بالمدى", أصلي("وسع_أقواس_بالمدى", وسع_أقواس_بالمدى)),
        ("وسع_أقواس_بالخطوة", أصلي("وسع_أقواس_بالخطوة", وسع_أقواس_بالخطوة)),
        ("وسع_أقواس_بالصفر_البادئ", أصلي("وسع_أقواس_بالصفر_البادئ", وسع_أقواس_بالصفر_البادئ)),
        ("طابق_تقريبيا", أصلي("طابق_تقريبيا", طابق_تقريبيا)),
        ("طابق_بلا_حساسية", أصلي("طابق_بلا_حساسية", طابق_بلا_حساسية)),
        ("طابق_ملفات_بالحجم", أصلي("طابق_ملفات_بالحجم", طابق_ملفات_بالحجم)),
        ("طابق_ملفات_بالتاريخ", أصلي("طابق_ملفات_بالتاريخ", طابق_ملفات_بالتاريخ)),
        ("طابق_ملفات_بالصلاحيات", أصلي("طابق_ملفات_بالصلاحيات", طابق_ملفات_بالصلاحيات)),
        ("طابق_ملفات_بالنوع", أصلي("طابق_ملفات_بالنوع", طابق_ملفات_بالنوع)),
        ("طابق_ملفات_بالترتيب_الزمني", أصلي("طابق_ملفات_بالترتيب_الزمني", طابق_ملفات_بالترتيب_الزمني)),
        ("طابق_ملفات_بالاسم_المعكوس", أصلي("طابق_ملفات_بالاسم_المعكوس", طابق_ملفات_بالاسم_المعكوس)),
        ("طابق_ملفات_بالاستثناء", أصلي("طابق_ملفات_بالاستثناء", طابق_ملفات_بالاستثناء)),
        ("طابق_ملفات_بالتناوب", أصلي("طابق_ملفات_بالتناوب", طابق_ملفات_بالتناوب)),
        ("طابق_ملفات_بالنفي", أصلي("طابق_ملفات_بالنفي", طابق_ملفات_بالنفي)),
        ("طابق_ملفات_بمجموعة_أحرف", أصلي("طابق_ملفات_بمجموعة_أحرف", طابق_ملفات_بمجموعة_أحرف)),
        ("طابق_ملفات_بمدى_رقمي", أصلي("طابق_ملفات_بمدى_رقمي", طابق_ملفات_بمدى_رقمي)),
        ("طابق_ملفات_بالتكرار", أصلي("طابق_ملفات_بالتكرار", طابق_ملفات_بالتكرار)),
        ("دليل_مسمى_ثابت", أصلي("دليل_مسمى_ثابت", دليل_مسمى_ثابت)),
        ("اربط_مسار_بقائمة", أصلي("اربط_مسار_بقائمة", اربط_مسار_بقائمة)),
        // §7
        ("إكمال_سياقي", أصلي("إكمال_سياقي", إكمال_سياقي)),
        ("أكمل_أوامر", أصلي("أكمل_أوامر", أكمل_أوامر)),
        ("أكمل_خيارات", أصلي("أكمل_خيارات", أكمل_خيارات)),
        ("أكمل_ملفات", أصلي("أكمل_ملفات", أكمل_ملفات)),
        ("أكمل_متغيرات", أصلي("أكمل_متغيرات", أكمل_متغيرات)),
        ("أكمل_دوال", أصلي("أكمل_دوال", أكمل_دوال)),
        ("أكمل_بالوصف", أصلي("أكمل_بالوصف", أكمل_بالوصف)),
        ("أكمل_بالتجميع", أصلي("أكمل_بالتجميع", أكمل_بالتجميع)),
        ("أكمل_بالترشيح", أصلي("أكمل_بالترشيح", أكمل_بالترشيح)),
        ("أكمل_قائمة_تفاعلي", أصلي("أكمل_قائمة_تفاعلي", أكمل_قائمة_تفاعلي)),
        ("أكمل_قائمة_بالبحث", أصلي("أكمل_قائمة_بالبحث", أكمل_قائمة_بالبحث)),
        ("أكمل_أوامر_من_المحفوظات", أصلي("أكمل_أوامر_من_المحفوظات", أكمل_أوامر_من_المحفوظات)),
        ("أكمل_تلقائيا_أثناء_الكتابة", أصلي("أكمل_تلقائيا_أثناء_الكتابة", أكمل_تلقائيا_أثناء_الكتابة)),
        // §8
        ("وحدة_رياضيات", أصلي("وحدة_رياضيات", وحدة_رياضيات)),
        ("وحدة_تعابير_نمطية", أصلي("وحدة_تعابير_نمطية", وحدة_تعابير_نمطية)),
        ("وحدة_تعابير_نمطية_بيرل", أصلي("وحدة_تعابير_نمطية_بيرل", وحدة_تعابير_نمطية_بيرل)),
        ("وحدة_خصائص_ملفات", أصلي("وحدة_خصائص_ملفات", وحدة_خصائص_ملفات)),
        ("وحدة_تاريخ_ووقت", أصلي("وحدة_تاريخ_ووقت", وحدة_تاريخ_ووقت)),
        ("وحدة_ملفات_معينة_في_الذاكرة", أصلي("وحدة_ملفات_معينة_في_الذاكرة", وحدة_ملفات_معينة_في_الذاكرة)),
        ("وحدة_جدولة", أصلي("وحدة_جدولة", وحدة_جدولة)),
        ("وحدة_قياس_أداء", أصلي("وحدة_قياس_أداء", وحدة_قياس_أداء)),
        ("وحدة_أرقام_عشوائية", أصلي("وحدة_أرقام_عشوائية", وحدة_أرقام_عشوائية)),
        ("وحدة_ملفات_مساعدة", أصلي("وحدة_ملفات_مساعدة", وحدة_ملفات_مساعدة)),
        // §9
        ("انتقل_حرفا_للخلف", أصلي("انتقل_حرفا_للخلف", انتقل_حرفا_للخلف)),
        ("انتقل_حرفا_للأمام", أصلي("انتقل_حرفا_للأمام", انتقل_حرفا_للأمام)),
        ("انتقل_كلمة_للخلف", أصلي("انتقل_كلمة_للخلف", انتقل_كلمة_للخلف)),
        ("انتقل_كلمة_للأمام", أصلي("انتقل_كلمة_للأمام", انتقل_كلمة_للأمام)),
        ("انتقل_لبداية_السطر", أصلي("انتقل_لبداية_السطر", انتقل_لبداية_السطر)),
        ("انتقل_لنهاية_السطر", أصلي("انتقل_لنهاية_السطر", انتقل_لنهاية_السطر)),
        ("احذف_حرفا", أصلي("احذف_حرفا", احذف_حرفا)),
        ("احذف_كلمة_للخلف", أصلي("احذف_كلمة_للخلف", احذف_كلمة_للخلف)),
        ("احذف_حتى_نهاية_السطر", أصلي("احذف_حتى_نهاية_السطر", احذف_حتى_نهاية_السطر)),
        ("احذف_حتى_بداية_السطر", أصلي("احذف_حتى_بداية_السطر", احذف_حتى_بداية_السطر)),
        ("استعد_المحذوف", أصلي("استعد_المحذوف", استعد_المحذوف)),
        ("بدل_آخر_حرفين", أصلي("بدل_آخر_حرفين", بدل_آخر_حرفين)),
        ("كبر_الكلمة", أصلي("كبر_الكلمة", كبر_الكلمة)),
    ]
}
