
use std::path::Path;
pub const FEATURES: &[(&str,&str)] = &[
("عكس_نص","عكس النص"), ("طول_نص","طول النص"), ("عدد_كلمات","عدد الكلمات"), ("عدد_أسطر","عدد الأسطر"), ("كبير_حروف","حروف كبيرة"), ("صغير_حروف","حروف صغيرة"), ("أول_حرف","أول حرف"), ("آخر_حرف","آخر حرف"), ("قص_مسافات","قص المسافات"), ("كرر_نص","تكرار نص"), ("استبدل_نص","استبدال نص"), ("يحتوي_نص","يحتوي نص"), ("يبدأ_بنص","يبدأ بنص"), ("ينتهي_بنص","ينتهي بنص"), ("فرز_كلمات","فرز الكلمات"), ("عكس_كلمات","عكس الكلمات"), ("فريد_كلمات","كلمات فريدة"), ("عد_حرف","عد حرف"), ("موضع_نص","موضع نص"), ("عنوان_نص","نص كعنوان"), ("بلا_مسافات","إزالة المسافات"), ("مسافات_شرطة","مسافات إلى شرطة"), ("شرطة_مسافات","شرطة إلى مسافات"), ("أرقام_فقط","الأرقام فقط"), ("حروف_فقط","الحروف فقط"), ("قلب_حالة","قلب حالة الحروف"), ("جمل_نص","تقسيم جمل"), ("أطول_كلمة","أطول كلمة"), ("أقصر_كلمة","أقصر كلمة"), ("متوسط_كلمة","متوسط طول الكلمة"), ("قاعدة64","ترميز قاعدة64"), ("فك_قاعدة64","فك قاعدة64"), ("ست_عشري","ترميز ست عشري"), ("فك_ست_عشري","فك ست عشري"), ("رابط_ترميز","ترميز رابط"), ("رابط_فك","فك رابط"), ("بصمة_نص","بصمة نص"), ("مجموع_بايت","مجموع البايتات"), ("بايتات_نص","عدد البايتات"), ("ثنائي_عدد","عدد ثنائي"), ("ثماني_عدد","عدد ثماني"), ("ست_عشري_عدد","عدد ست عشري"), ("من_ثنائي","من ثنائي"), ("من_ست_عشري","من ست عشري"), ("روماني","عدد روماني"), ("عربي_أرقام","أرقام عربية"), ("غربي_أرقام","أرقام غربية"), ("جمع_أعداد","جمع أعداد"), ("ضرب_أعداد","ضرب أعداد"), ("متوسط_أعداد","متوسط أعداد"), ("أكبر_عدد","أكبر عدد"), ("أصغر_عدد","أصغر عدد"), ("مدى_أعداد","مدى أعداد"), ("مجموع_مربعات","مجموع المربعات"), ("جذر_عدد","جذر عدد"), ("مربع_عدد","مربع عدد"), ("مكعب_عدد","مكعب عدد"), ("مطلق_عدد","قيمة مطلقة"), ("تقريب_عدد","تقريب عدد"), ("أرضية_عدد","أرضية عدد"), ("سقف_عدد","سقف عدد"), ("عاملي","عاملي"), ("أولي","عدد أولي"), ("زوجي","عدد زوجي"), ("فردي","عدد فردي"), ("قاسم_مشترك","قاسم مشترك"), ("مضاعف_مشترك","مضاعف مشترك"), ("نسبة_مئوية","نسبة مئوية"), ("خصم","حساب خصم"), ("ضريبة","حساب ضريبة"), ("فائدة","فائدة بسيطة"), ("مساحة_دائرة","مساحة دائرة"), ("محيط_دائرة","محيط دائرة"), ("مساحة_مستطيل","مساحة مستطيل"), ("مساحة_مثلث","مساحة مثلث"), ("فيثاغورس","فيثاغورس"), ("حرارة_فهرنهايت","حرارة فهرنهايت"), ("حرارة_مئوية","حرارة مئوية"), ("كيلو_ميل","كيلو إلى ميل"), ("ميل_كيلو","ميل إلى كيلو"), ("كيلو_رطل","كيلو إلى رطل"), ("رطل_كيلو","رطل إلى كيلو"), ("متر_قدم","متر إلى قدم"), ("قدم_متر","قدم إلى متر"), ("لتر_جالون","لتر إلى جالون"), ("جالون_لتر","جالون إلى لتر"), ("ثواني_دقائق","ثواني إلى دقائق"), ("دقائق_ساعات","دقائق إلى ساعات"), ("أيام_أسابيع","أيام إلى أسابيع"), ("جيجا_ميجا","جيجا إلى ميجا"), ("ميجا_كيلو","ميجا إلى كيلو"), ("حجم_ملف","حجم ملف"), ("نوع_ملف","نوع ملف"), ("امتداد_ملف","امتداد ملف"), ("اسم_ملف","اسم ملف"), ("مجلد_ملف","مجلد ملف"), ("أسطر_ملف","أسطر ملف"), ("كلمات_ملف","كلمات ملف"), ("حروف_ملف","حروف ملف"), ("أول_أسطر","أول أسطر ملف"), ("آخر_أسطر","آخر أسطر ملف"), ("بصمة_ملف","بصمة ملف"), ("فارغ_ملف","ملف فارغ"), ("قابل_قراءة","قابل للقراءة"), ("مجلد_موجود","مجلد موجود"), ("عدد_ملفات","عدد ملفات مجلد"), ("عدد_مجلدات","عدد مجلدات"), ("حجم_مجلد","حجم مجلد"), ("أكبر_ملف","أكبر ملف"), ("أصغر_ملف","أصغر ملف"), ("قائمة_ملفات","قائمة ملفات"), ("قائمة_مجلدات","قائمة مجلدات"), ("ملفات_امتداد","ملفات بامتداد"), ("بحث_اسم","بحث بالاسم"), ("وقت_الآن","الوقت الآن"), ("تاريخ_اليوم","تاريخ اليوم"), ("يوم_أسبوع","يوم الأسبوع"), ("سنة_كبيسة","سنة كبيسة"), ("أيام_شهر","أيام شهر"), ("بيئة_متغير","متغير بيئة"), ("مجلد_بيت","مجلد البيت"), ("مستخدم_حالي","المستخدم الحالي"), ("نظام_تشغيل","نظام التشغيل"), ("معمارية","معمارية الجهاز"), ("عدد_معالجات","عدد المعالجات"), ("ذاكرة_حرة","ذاكرة حرة"), ("مساحة_قرص","مساحة قرص"), ("عنوان_مضيف","اسم المضيف"), ("مسار_حالي","المسار الحالي"), ("نسخة_نيفا","نسخة نيفا"), ("مميزات","قائمة المميزات"), ("عدد_مميزات","عدد المميزات")
, ("وسيط_أعداد","وسيط أعداد"), ("منوال_أعداد","منوال أعداد"), ("انحراف_معياري","انحراف معياري"), ("تباين_أعداد","تباين أعداد"), ("فرز_أعداد","فرز أعداد"), ("عكس_أعداد","عكس أعداد"), ("فريد_أعداد","أعداد فريدة"), ("موجب_أعداد","أعداد موجبة"), ("سالب_أعداد","أعداد سالبة"), ("زوجي_أعداد","أعداد زوجية"), ("فردي_أعداد","أعداد فردية"), ("حاصل_قسمة","حاصل قسمة"), ("باقي_قسمة","باقي قسمة"), ("أس_عدد","أس عدد"), ("لوغاريتم","لوغاريتم"), ("جيب_زاوية","جيب زاوية"), ("جيب_تمام","جيب تمام"), ("ظل_زاوية","ظل زاوية"), ("درجة_راديان","درجة إلى راديان"), ("راديان_درجة","راديان إلى درجة"), ("نسبة_عددين","نسبة عددين"), ("فرق_نسبة","فرق نسبة"), ("زيادة_نسبة","زيادة بنسبة"), ("نقص_نسبة","نقص بنسبة"), ("متتالية_حسابية","متتالية حسابية"), ("متتالية_هندسية","متتالية هندسية"), ("فيبوناتشي","فيبوناتشي"), ("قواسم_عدد","قواسم عدد"), ("عوامل_عدد","عوامل عدد"), ("عدد_قواسم","عدد القواسم"), ("مجموع_قواسم","مجموع القواسم"), ("كامل_عدد","عدد كامل"), ("مربع_كامل","مربع كامل"), ("مكعب_كامل","مكعب كامل"), ("رقم_أخير","آخر رقم"), ("أول_رقم","أول رقم"), ("مجموع_أرقام","مجموع الأرقام"), ("عدد_أرقام","عدد الأرقام"), ("عكس_عدد","عكس عدد"), ("متناظر_عدد","عدد متناظر"), ("متناظر_نص","نص متناظر"), ("تشابه_نص","تشابه نصين"), ("مسافة_نص","مسافة تحرير"), ("بادئة_مشتركة","بادئة مشتركة"), ("لاحقة_مشتركة","لاحقة مشتركة"), ("حروف_مشتركة","حروف مشتركة"), ("كلمات_مشتركة","كلمات مشتركة"), ("تكرار_كلمات","تكرار الكلمات"), ("أكثر_كلمة","أكثر كلمة"), ("حروف_متحركة","حروف متحركة"), ("حروف_ساكنة","حروف ساكنة"), ("بلا_تشكيل","إزالة التشكيل"), ("ألف_موحدة","توحيد الألف"), ("ياء_موحدة","توحيد الياء"), ("تاء_موحدة","توحيد التاء"), ("مسافات_واحدة","توحيد المسافات"), ("أسطر_فارغة","أسطر فارغة"), ("ترقيم_أسطر","ترقيم أسطر نص"), ("اقتباس_نص","اقتباس نص"), ("قوس_نص","قوس نص"), ("نجوم_نص","إخفاء نص"), ("اختصار_نص","اختصار نص"), ("حشو_يمين","حشو يمين"), ("حشو_يسار","حشو يسار"), ("وسط_نص","توسيط نص"), ("تقسيم_نص","تقسيم نص"), ("دمج_نص","دمج نص"), ("استخراج_روابط","استخراج روابط"), ("استخراج_بريد","استخراج بريد"), ("استخراج_أرقام","استخراج أرقام"), ("صالح_بريد","بريد صالح"), ("صالح_رابط","رابط صالح"), ("قوة_كلمة_سر","قوة كلمة سر"), ("طول_كلمة_سر","طول كلمة سر"), ("عشوائي_عدد","عدد عشوائي"), ("عشوائي_حرف","حرف عشوائي"), ("معرف_فريد","معرف فريد"), ("رمز_تحقق","رمز تحقق"), ("لون_ست_عشري","لون ست عشري"), ("أحمر_لون","أحمر لون"), ("أخضر_لون","أخضر لون"), ("أزرق_لون","أزرق لون"), ("عكس_لون","عكس لون"), ("رمادي_لون","رمادي لون"), ("سطوع_لون","سطوع لون"), ("داكن_لون","لون داكن"), ("فاتح_لون","لون فاتح"), ("مساحة_مربع","مساحة مربع"), ("محيط_مربع","محيط مربع"), ("محيط_مستطيل","محيط مستطيل"), ("مساحة_معين","مساحة معين"), ("حجم_مكعب","حجم مكعب"), ("حجم_كرة","حجم كرة"), ("حجم_أسطوانة","حجم أسطوانة"), ("حجم_مخروط","حجم مخروط"), ("قطر_دائرة","قطر دائرة"), ("نصف_قطر","نصف قطر"), ("زاوية_مثلث","زاوية مثلث"), ("ميل_خط","ميل خط"), ("مسافة_نقطتين","مسافة نقطتين"), ("وسط_نقطتين","وسط نقطتين"), ("سرعة","حساب سرعة"), ("زمن_رحلة","زمن رحلة"), ("مسافة_رحلة","مسافة رحلة"), ("كثافة","حساب كثافة"), ("كتلة","حساب كتلة"), ("قوة","حساب قوة"), ("طاقة_حركية","طاقة حركية"), ("مؤشر_كتلة","مؤشر كتلة الجسم"), ("عمر_ميلاد","عمر من سنة"), ("ثواني_يوم","ثواني يوم"), ("دقائق_يوم","دقائق يوم"), ("ساعات_أسبوع","ساعات أسبوع"), ("أيام_سنة","أيام سنة"), ("أسابيع_سنة","أسابيع سنة"), ("شهور_سنوات","شهور إلى سنوات"), ("سنوات_شهور","سنوات إلى شهور"), ("كيلوبايت_بايت","كيلوبايت إلى بايت"), ("ميجابايت_بايت","ميجابايت إلى بايت"), ("جيجابايت_بايت","جيجابايت إلى بايت"), ("بايت_كيلوبايت","بايت إلى كيلوبايت"), ("سرعة_تنزيل","زمن تنزيل"), ("حجم_مقروء","حجم مقروء"), ("وقت_مقروء","وقت مقروء"), ("عملة_تنسيق","تنسيق عملة"), ("عدد_فواصل","عدد بفواصل"), ("نسبة_تنسيق","تنسيق نسبة"), ("كسر_عشري","كسر عشري"), ("عشري_كسر","عشري كسر"), ("تقريب_منازل","تقريب منازل"), ("جمع_كسور","جمع كسور"), ("ضرب_كسور","ضرب كسور"), ("تبسيط_كسر","تبسيط كسر"), ("مقارنة_عددين","مقارنة عددين"), ("بين_عددين","بين عددين"), ("تثبيت_عدد","تثبيت عدد في مدى"), ("إشارة_عدد","إشارة عدد"), ("صفر_عدد","عدد صفر"), ("منتهي_عدد","عدد منتهي"), ("صحيح_عدد","عدد صحيح"), ("عشري_عدد","عدد عشري"), ("قيمة_مكانية","قيمة مكانية")];
pub fn is_feature(name:&str)->bool{FEATURES.iter().any(|(n,_)|*n==name)}
pub fn feature_count()->usize{FEATURES.len()}
fn nums(args:&[String])->Vec<f64>{args.iter().filter_map(|a|parse_num(a)).collect()}
fn parse_num(s:&str)->Option<f64>{let t:String=s.chars().map(|c|match c{'٠'=>'0','١'=>'1','٢'=>'2','٣'=>'3','٤'=>'4','٥'=>'5','٦'=>'6','٧'=>'7','٨'=>'8','٩'=>'9','٫'=>'.',_=>c}).collect();t.parse().ok()}
fn fmt(n:f64)->String{if n==n.trunc()&&n.abs()<1e15{format!("{}",n as i64)}else{format!("{:.6}",n).trim_end_matches('0').trim_end_matches('.').to_string()}}
fn text(args:&[String])->String{args.join(" ")}
fn read_file(args:&[String])->Result<String,String>{std::fs::read_to_string(&args[0]).map_err(|e|format!("تعذر قراءة الملف: {}",e))}
fn b64(data:&[u8])->String{const T:&[u8]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";let mut o=String::new();for ch in data.chunks(3){let b=[ch[0],*ch.get(1).unwrap_or(&0),*ch.get(2).unwrap_or(&0)];o.push(T[(b[0]>>2)as usize]as char);o.push(T[(((b[0]&3)<<4)|(b[1]>>4))as usize]as char);o.push(if ch.len()>1{T[(((b[1]&15)<<2)|(b[2]>>6))as usize]as char}else{'='});o.push(if ch.len()>2{T[(b[2]&63)as usize]as char}else{'='});}o}
fn unb64(s:&str)->Result<Vec<u8>,String>{let mut vals=Vec::new();for c in s.chars(){if c=='='||c.is_whitespace(){continue}let v=match c{'A'..='Z'=>c as u8-65,'a'..='z'=>c as u8-71,'0'..='9'=>c as u8+4,'+'=>62,'/'=>63,_=>return Err("ترميز غير صالح".into())};vals.push(v);}let mut o=Vec::new();for ch in vals.chunks(4){if ch.len()>=2{o.push((ch[0]<<2)|(ch[1]>>4));}if ch.len()>=3{o.push(((ch[1]&15)<<4)|(ch[2]>>2));}if ch.len()>=4{o.push(((ch[2]&3)<<6)|ch[3]);}}Ok(o)}
fn fnv(data:&[u8])->u64{let mut h:u64=14695981039346656037;for b in data{h^=*b as u64;h=h.wrapping_mul(1099511628211);}h}
fn gcd(mut a:i64,mut b:i64)->i64{while b!=0{let t=b;b=a%b;a=t;}a.abs()}
pub fn run_feature(name:&str,args:&[String])->Result<String,String>{
 let t=text(args);let ns=nums(args);
 let need=|n:usize|->Result<(),String>{if args.len()<n{Err(format!("{} تتوقع {} معاملات على الأقل",name,n))}else{Ok(())}};
 let out=match name{
 "عكس_نص"=>{need(1)?;t.chars().rev().collect()}
 "طول_نص"=>{need(1)?;t.chars().count().to_string()}
 "عدد_كلمات"=>t.split_whitespace().count().to_string(),
 "عدد_أسطر"=>t.lines().count().max(1).to_string(),
 "كبير_حروف"=>t.to_uppercase(),"صغير_حروف"=>t.to_lowercase(),
 "أول_حرف"=>t.chars().next().map(|c|c.to_string()).unwrap_or_default(),
 "آخر_حرف"=>t.chars().last().map(|c|c.to_string()).unwrap_or_default(),
 "قص_مسافات"=>t.trim().to_string(),
 "كرر_نص"=>{need(2)?;let n=parse_num(&args[1]).unwrap_or(1.0)as usize;args[0].repeat(n.min(1000))}
 "استبدل_نص"=>{need(3)?;args[0].replace(&args[1],&args[2])}
 "يحتوي_نص"=>{need(2)?;if args[0].contains(&args[1]){"نعم".into()}else{"لا".into()}}
 "يبدأ_بنص"=>{need(2)?;if args[0].starts_with(&args[1]){"نعم".into()}else{"لا".into()}}
 "ينتهي_بنص"=>{need(2)?;if args[0].ends_with(&args[1]){"نعم".into()}else{"لا".into()}}
 "فرز_كلمات"=>{let mut w:Vec<_>=t.split_whitespace().collect();w.sort();w.join(" ")}
 "عكس_كلمات"=>t.split_whitespace().rev().collect::<Vec<_>>().join(" "),
 "فريد_كلمات"=>{let mut w=Vec::new();for x in t.split_whitespace(){if !w.contains(&x){w.push(x);}}w.join(" ")}
 "عد_حرف"=>{need(2)?;args[0].matches(&args[1]).count().to_string()}
 "موضع_نص"=>{need(2)?;args[0].find(&args[1]).map(|i|i.to_string()).unwrap_or("-1".into())}
 "عنوان_نص"=>t.split_whitespace().map(|w|{let mut ch=w.chars();match ch.next(){Some(f)=>f.to_uppercase().collect::<String>()+ch.as_str(),None=>String::new()}}).collect::<Vec<_>>().join(" "),
 "بلا_مسافات"=>t.chars().filter(|c|!c.is_whitespace()).collect(),
 "مسافات_شرطة"=>t.replace(' ',"-"),"شرطة_مسافات"=>t.replace('-'," "),
 "أرقام_فقط"=>t.chars().filter(|c|c.is_ascii_digit()||"٠١٢٣٤٥٦٧٨٩".contains(*c)).collect(),
 "حروف_فقط"=>t.chars().filter(|c|c.is_alphabetic()).collect(),
 "قلب_حالة"=>t.chars().map(|c|if c.is_uppercase(){c.to_lowercase().next().unwrap()}else{c.to_uppercase().next().unwrap()}).collect(),
 "جمل_نص"=>t.split(|c|c=='.'||c=='؟'||c=='!').filter(|s|!s.trim().is_empty()).count().to_string(),
 "أطول_كلمة"=>t.split_whitespace().max_by_key(|w|w.chars().count()).unwrap_or("").to_string(),
 "أقصر_كلمة"=>t.split_whitespace().min_by_key(|w|w.chars().count()).unwrap_or("").to_string(),
 "متوسط_كلمة"=>{let w:Vec<_>=t.split_whitespace().collect();if w.is_empty(){"0".into()}else{fmt(w.iter().map(|x|x.chars().count()).sum::<usize>()as f64/w.len()as f64)}},
 "قاعدة64"=>b64(t.as_bytes()),
 "فك_قاعدة64"=>String::from_utf8_lossy(&unb64(&t)?).to_string(),
 "ست_عشري"=>t.as_bytes().iter().map(|b|format!("{:02x}",b)).collect(),
 "فك_ست_عشري"=>{let h=t.trim();let mut v=Vec::new();let b=h.as_bytes();let mut i=0;while i+1<b.len(){v.push(u8::from_str_radix(&h[i..i+2],16).map_err(|_|"ست عشري غير صالح".to_string())?);i+=2;}String::from_utf8_lossy(&v).to_string()}
 "رابط_ترميز"=>t.bytes().map(|b|if b.is_ascii_alphanumeric()||b"-_.~".contains(&b){(b as char).to_string()}else{format!("%{:02X}",b)}).collect(),
 "رابط_فك"=>{let mut v=Vec::new();let b=t.as_bytes();let mut i=0;while i<b.len(){if b[i]==b'%'&&i+2<b.len(){v.push(u8::from_str_radix(&t[i+1..i+3],16).unwrap_or(b[i]));i+=3;}else{v.push(b[i]);i+=1;}}String::from_utf8_lossy(&v).to_string()}
 "بصمة_نص"=>format!("{:016x}",fnv(t.as_bytes())),
 "مجموع_بايت"=>t.bytes().map(|b|b as u64).sum::<u64>().to_string(),
 "بايتات_نص"=>t.len().to_string(),
 "ثنائي_عدد"=>format!("{:b}",ns.get(0).copied().unwrap_or(0.0)as i64),
 "ثماني_عدد"=>format!("{:o}",ns.get(0).copied().unwrap_or(0.0)as i64),
 "ست_عشري_عدد"=>format!("{:x}",ns.get(0).copied().unwrap_or(0.0)as i64),
 "من_ثنائي"=>i64::from_str_radix(t.trim(),2).map(|n|n.to_string()).map_err(|_|"ثنائي غير صالح".to_string())?,
 "من_ست_عشري"=>i64::from_str_radix(t.trim(),16).map(|n|n.to_string()).map_err(|_|"ست عشري غير صالح".to_string())?,
 "روماني"=>{let mut n=ns.get(0).copied().unwrap_or(0.0)as i64;let tab=[(1000,"M"),(900,"CM"),(500,"D"),(400,"CD"),(100,"C"),(90,"XC"),(50,"L"),(40,"XL"),(10,"X"),(9,"IX"),(5,"V"),(4,"IV"),(1,"I")];let mut o=String::new();for(v,s)in tab{while n>=v{o.push_str(s);n-=v;}}o}
 "عربي_أرقام"=>t.chars().map(|c|match c{'0'=>'٠','1'=>'١','2'=>'٢','3'=>'٣','4'=>'٤','5'=>'٥','6'=>'٦','7'=>'٧','8'=>'٨','9'=>'٩',_=>c}).collect(),
 "غربي_أرقام"=>t.chars().map(|c|match c{'٠'=>'0','١'=>'1','٢'=>'2','٣'=>'3','٤'=>'4','٥'=>'5','٦'=>'6','٧'=>'7','٨'=>'8','٩'=>'9',_=>c}).collect(),
 "جمع_أعداد"=>fmt(ns.iter().sum()),"ضرب_أعداد"=>fmt(ns.iter().product()),
 "متوسط_أعداد"=>if ns.is_empty(){"0".into()}else{fmt(ns.iter().sum::<f64>()/ns.len()as f64)},
 "أكبر_عدد"=>fmt(ns.iter().cloned().fold(f64::MIN,f64::max)),
 "أصغر_عدد"=>fmt(ns.iter().cloned().fold(f64::MAX,f64::min)),
 "مدى_أعداد"=>fmt(ns.iter().cloned().fold(f64::MIN,f64::max)-ns.iter().cloned().fold(f64::MAX,f64::min)),
 "مجموع_مربعات"=>fmt(ns.iter().map(|n|n*n).sum()),
 "جذر_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).sqrt()),
 "مربع_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).powi(2)),
 "مكعب_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).powi(3)),
 "مطلق_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).abs()),
 "تقريب_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).round()),
 "أرضية_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).floor()),
 "سقف_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).ceil()),
 "عاملي"=>{let n=ns.get(0).copied().unwrap_or(0.0)as u64;fmt((1..=n.min(20)).product::<u64>()as f64)}
 "أولي"=>{let n=ns.get(0).copied().unwrap_or(0.0)as i64;if n>1&&(2..n).all(|i|n%i!=0){"نعم".into()}else{"لا".into()}}
 "زوجي"=>if (ns.get(0).copied().unwrap_or(0.0)as i64)%2==0{"نعم".into()}else{"لا".into()},
 "فردي"=>if (ns.get(0).copied().unwrap_or(0.0)as i64)%2!=0{"نعم".into()}else{"لا".into()},
 "قاسم_مشترك"=>gcd(ns.get(0).copied().unwrap_or(0.0)as i64,ns.get(1).copied().unwrap_or(0.0)as i64).to_string(),
 "مضاعف_مشترك"=>{let a=ns.get(0).copied().unwrap_or(0.0)as i64;let b=ns.get(1).copied().unwrap_or(0.0)as i64;if a==0||b==0{"0".into()}else{(a*b/gcd(a,b)).abs().to_string()}}
 "نسبة_مئوية"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)/100.0),
 "خصم"=>fmt(ns.get(0).copied().unwrap_or(0.0)*(1.0-ns.get(1).copied().unwrap_or(0.0)/100.0)),
 "ضريبة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*(1.0+ns.get(1).copied().unwrap_or(0.0)/100.0)),
 "فائدة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)*ns.get(2).copied().unwrap_or(1.0)/100.0),
 "مساحة_دائرة"=>fmt(std::f64::consts::PI*ns.get(0).copied().unwrap_or(0.0).powi(2)),
 "محيط_دائرة"=>fmt(2.0*std::f64::consts::PI*ns.get(0).copied().unwrap_or(0.0)),
 "مساحة_مستطيل"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)),
 "مساحة_مثلث"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)/2.0),
 "فيثاغورس"=>fmt((ns.get(0).copied().unwrap_or(0.0).powi(2)+ns.get(1).copied().unwrap_or(0.0).powi(2)).sqrt()),
 "حرارة_فهرنهايت"=>fmt(ns.get(0).copied().unwrap_or(0.0)*9.0/5.0+32.0),
 "حرارة_مئوية"=>fmt((ns.get(0).copied().unwrap_or(0.0)-32.0)*5.0/9.0),
 "كيلو_ميل"=>fmt(ns.get(0).copied().unwrap_or(0.0)*0.621371),
 "ميل_كيلو"=>fmt(ns.get(0).copied().unwrap_or(0.0)*1.60934),
 "كيلو_رطل"=>fmt(ns.get(0).copied().unwrap_or(0.0)*2.20462),
 "رطل_كيلو"=>fmt(ns.get(0).copied().unwrap_or(0.0)*0.453592),
 "متر_قدم"=>fmt(ns.get(0).copied().unwrap_or(0.0)*3.28084),
 "قدم_متر"=>fmt(ns.get(0).copied().unwrap_or(0.0)*0.3048),
 "لتر_جالون"=>fmt(ns.get(0).copied().unwrap_or(0.0)*0.264172),
 "جالون_لتر"=>fmt(ns.get(0).copied().unwrap_or(0.0)*3.78541),
 "ثواني_دقائق"=>fmt(ns.get(0).copied().unwrap_or(0.0)/60.0),
 "دقائق_ساعات"=>fmt(ns.get(0).copied().unwrap_or(0.0)/60.0),
 "أيام_أسابيع"=>fmt(ns.get(0).copied().unwrap_or(0.0)/7.0),
 "جيجا_ميجا"=>fmt(ns.get(0).copied().unwrap_or(0.0)*1024.0),
 "ميجا_كيلو"=>fmt(ns.get(0).copied().unwrap_or(0.0)*1024.0),
 "حجم_ملف"=>{need(1)?;std::fs::metadata(&args[0]).map(|m|m.len().to_string()).map_err(|e|e.to_string())?}
 "نوع_ملف"=>{need(1)?;let p=Path::new(&args[0]);if p.is_dir(){"مجلد".into()}else if p.is_file(){"ملف".into()}else{"غير موجود".into()}}
 "امتداد_ملف"=>{need(1)?;Path::new(&args[0]).extension().map(|e|e.to_string_lossy().to_string()).unwrap_or_default()}
 "اسم_ملف"=>{need(1)?;Path::new(&args[0]).file_name().map(|e|e.to_string_lossy().to_string()).unwrap_or_default()}
 "مجلد_ملف"=>{need(1)?;Path::new(&args[0]).parent().map(|e|e.to_string_lossy().to_string()).unwrap_or_default()}
 "أسطر_ملف"=>read_file(args)?.lines().count().to_string(),
 "كلمات_ملف"=>read_file(args)?.split_whitespace().count().to_string(),
 "حروف_ملف"=>read_file(args)?.chars().count().to_string(),
 "أول_أسطر"=>{let n=args.get(1).and_then(|a|parse_num(a)).unwrap_or(5.0)as usize;read_file(args)?.lines().take(n).collect::<Vec<_>>().join("\n")}
 "آخر_أسطر"=>{let n=args.get(1).and_then(|a|parse_num(a)).unwrap_or(5.0)as usize;let s=read_file(args)?;let l:Vec<_>=s.lines().collect();l[l.len().saturating_sub(n)..].join("\n")}
 "بصمة_ملف"=>format!("{:016x}",fnv(&std::fs::read(&args[0]).map_err(|e|e.to_string())?)),
 "فارغ_ملف"=>if std::fs::metadata(&args[0]).map(|m|m.len()==0).unwrap_or(false){"نعم".into()}else{"لا".into()},
 "قابل_قراءة"=>if std::fs::File::open(&args[0]).is_ok(){"نعم".into()}else{"لا".into()},
 "مجلد_موجود"=>if Path::new(&args[0]).is_dir(){"نعم".into()}else{"لا".into()},
 "عدد_ملفات"=>std::fs::read_dir(args.get(0).map(|s|s.as_str()).unwrap_or(".")).map(|d|d.filter_map(|e|e.ok()).filter(|e|e.path().is_file()).count().to_string()).unwrap_or("0".into()),
 "عدد_مجلدات"=>std::fs::read_dir(args.get(0).map(|s|s.as_str()).unwrap_or(".")).map(|d|d.filter_map(|e|e.ok()).filter(|e|e.path().is_dir()).count().to_string()).unwrap_or("0".into()),
 "حجم_مجلد"=>{fn sz(p:&Path)->u64{let mut s=0;if let Ok(d)=std::fs::read_dir(p){for e in d.flatten(){let q=e.path();if q.is_dir(){s+=sz(&q);}else{s+=e.metadata().map(|m|m.len()).unwrap_or(0);}}}s}sz(Path::new(args.get(0).map(|s|s.as_str()).unwrap_or("."))).to_string()}
 "أكبر_ملف"|"أصغر_ملف"=>{let d=args.get(0).map(|s|s.as_str()).unwrap_or(".");let mut v:Vec<_>=std::fs::read_dir(d).map(|rd|rd.flatten().filter(|e|e.path().is_file()).map(|e|(e.metadata().map(|m|m.len()).unwrap_or(0),e.file_name().to_string_lossy().to_string())).collect()).unwrap_or_default();v.sort();if name=="أكبر_ملف"{v.last().map(|x|x.1.clone()).unwrap_or_default()}else{v.first().map(|x|x.1.clone()).unwrap_or_default()}}
 "قائمة_ملفات"=>std::fs::read_dir(args.get(0).map(|s|s.as_str()).unwrap_or(".")).map(|d|d.flatten().filter(|e|e.path().is_file()).map(|e|e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
 "قائمة_مجلدات"=>std::fs::read_dir(args.get(0).map(|s|s.as_str()).unwrap_or(".")).map(|d|d.flatten().filter(|e|e.path().is_dir()).map(|e|e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
 "ملفات_امتداد"=>{need(2)?;std::fs::read_dir(&args[0]).map(|d|d.flatten().filter(|e|e.path().extension().map(|x|x==args[1].as_str()).unwrap_or(false)).map(|e|e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()}
 "بحث_اسم"=>{need(2)?;std::fs::read_dir(&args[0]).map(|d|d.flatten().filter(|e|e.file_name().to_string_lossy().contains(&args[1])).map(|e|e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()}
 "وقت_الآن"|"تاريخ_اليوم"=>{let s=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_secs()).unwrap_or(0);format!("ثواني يونكس: {}",s)}
 "يوم_أسبوع"=>{let s=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_secs()).unwrap_or(0);["الخميس","الجمعة","السبت","الأحد","الاثنين","الثلاثاء","الأربعاء"][((s/86400)%7)as usize].to_string()}
 "سنة_كبيسة"=>{let y=ns.get(0).copied().unwrap_or(0.0)as i64;if (y%4==0&&y%100!=0)||y%400==0{"نعم".into()}else{"لا".into()}}
 "أيام_شهر"=>{let m=ns.get(0).copied().unwrap_or(1.0)as i64;match m{2=>"28".into(),4|6|9|11=>"30".into(),_=>"31".into()}}
 "بيئة_متغير"=>std::env::var(&args[0]).unwrap_or_default(),
 "مجلد_بيت"=>std::env::var("HOME").unwrap_or_default(),
 "مستخدم_حالي"=>std::env::var("USER").unwrap_or_default(),
 "نظام_تشغيل"=>std::env::consts::OS.to_string(),
 "معمارية"=>std::env::consts::ARCH.to_string(),
 "عدد_معالجات"=>std::thread::available_parallelism().map(|n|n.get().to_string()).unwrap_or("1".into()),
 "ذاكرة_حرة"=>std::fs::read_to_string("/proc/meminfo").ok().and_then(|s|s.lines().find(|l|l.starts_with("MemAvailable")).map(|l|l.to_string())).unwrap_or("غير متاحة".into()),
 "مساحة_قرص"=>"استخدم حجم_مجلد لقياس مجلد".into(),
 "عنوان_مضيف"=>std::fs::read_to_string("/etc/hostname").map(|s|s.trim().to_string()).unwrap_or_default(),
 "مسار_حالي"=>std::env::current_dir().map(|p|p.to_string_lossy().to_string()).unwrap_or_default(),
 "نسخة_نيفا"=>env!("CARGO_PKG_VERSION").to_string(),
 "مميزات"=>FEATURES.iter().map(|(n,d)|format!("{}: {}",n,d)).collect::<Vec<_>>().join("\n"),
 "عدد_مميزات"=>FEATURES.len().to_string(),

 "وسيط_أعداد"=>{let mut v=ns.clone();v.sort_by(|a,b|a.partial_cmp(b).unwrap());if v.is_empty(){"0".into()}else if v.len()%2==1{fmt(v[v.len()/2])}else{fmt((v[v.len()/2-1]+v[v.len()/2])/2.0)}},
 "منوال_أعداد"=>{let mut best=0.0;let mut bc=0;for x in &ns{let c=ns.iter().filter(|y|*y==x).count();if c>bc{bc=c;best=*x;}}fmt(best)},
 "انحراف_معياري"|"تباين_أعداد"=>{if ns.is_empty(){"0".into()}else{let m=ns.iter().sum::<f64>()/ns.len()as f64;let v=ns.iter().map(|x|(x-m).powi(2)).sum::<f64>()/ns.len()as f64;fmt(if name=="تباين_أعداد"{v}else{v.sqrt()})}},
 "فرز_أعداد"=>{let mut v=ns.clone();v.sort_by(|a,b|a.partial_cmp(b).unwrap());v.iter().map(|x|fmt(*x)).collect::<Vec<_>>().join(" ")},
 "عكس_أعداد"=>ns.iter().rev().map(|x|fmt(*x)).collect::<Vec<_>>().join(" "),
 "فريد_أعداد"=>{let mut v=Vec::new();for x in &ns{if !v.contains(x){v.push(*x);}}v.iter().map(|x|fmt(*x)).collect::<Vec<_>>().join(" ")},
 "موجب_أعداد"=>ns.iter().filter(|x|**x>0.0).map(|x|fmt(*x)).collect::<Vec<_>>().join(" "),
 "سالب_أعداد"=>ns.iter().filter(|x|**x<0.0).map(|x|fmt(*x)).collect::<Vec<_>>().join(" "),
 "زوجي_أعداد"=>ns.iter().filter(|x|((**x) as i64)%2==0).map(|x|fmt(*x)).collect::<Vec<_>>().join(" "),
 "فردي_أعداد"=>ns.iter().filter(|x|((**x) as i64)%2!=0).map(|x|fmt(*x)).collect::<Vec<_>>().join(" "),
 "حاصل_قسمة"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)),
 "باقي_قسمة"=>fmt(ns.get(0).copied().unwrap_or(0.0)%ns.get(1).copied().unwrap_or(1.0)),
 "أس_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).powf(ns.get(1).copied().unwrap_or(1.0))),
 "لوغاريتم"=>fmt(ns.get(0).copied().unwrap_or(1.0).ln()),
 "جيب_زاوية"=>fmt(ns.get(0).copied().unwrap_or(0.0).to_radians().sin()),
 "جيب_تمام"=>fmt(ns.get(0).copied().unwrap_or(0.0).to_radians().cos()),
 "ظل_زاوية"=>fmt(ns.get(0).copied().unwrap_or(0.0).to_radians().tan()),
 "درجة_راديان"=>fmt(ns.get(0).copied().unwrap_or(0.0).to_radians()),
 "راديان_درجة"=>fmt(ns.get(0).copied().unwrap_or(0.0).to_degrees()),
 "نسبة_عددين"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)*100.0),
 "فرق_نسبة"=>fmt((ns.get(1).copied().unwrap_or(0.0)-ns.get(0).copied().unwrap_or(0.0))/ns.get(0).copied().unwrap_or(1.0)*100.0),
 "زيادة_نسبة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*(1.0+ns.get(1).copied().unwrap_or(0.0)/100.0)),
 "نقص_نسبة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*(1.0-ns.get(1).copied().unwrap_or(0.0)/100.0)),
 "متتالية_حسابية"=>{let a=ns.get(0).copied().unwrap_or(0.0);let d=ns.get(1).copied().unwrap_or(1.0);let n=ns.get(2).copied().unwrap_or(5.0)as usize;(0..n.min(100)).map(|i|fmt(a+d*i as f64)).collect::<Vec<_>>().join(" ")},
 "متتالية_هندسية"=>{let a=ns.get(0).copied().unwrap_or(1.0);let r=ns.get(1).copied().unwrap_or(2.0);let n=ns.get(2).copied().unwrap_or(5.0)as usize;(0..n.min(100)).map(|i|fmt(a*r.powi(i as i32))).collect::<Vec<_>>().join(" ")},
 "فيبوناتشي"=>{let n=ns.get(0).copied().unwrap_or(10.0)as usize;let mut v=vec![0u64,1];while v.len()<n.min(90){let l=v.len();v.push(v[l-1]+v[l-2]);}v.iter().take(n).map(|x|x.to_string()).collect::<Vec<_>>().join(" ")},
 "قواسم_عدد"=>{let n=ns.get(0).copied().unwrap_or(0.0)as i64;(1..=n.abs()).filter(|i|n%i==0).map(|i|i.to_string()).collect::<Vec<_>>().join(" ")},
 "عوامل_عدد"=>{let mut n=(ns.get(0).copied().unwrap_or(0.0)as i64).abs();let mut v=Vec::new();let mut d=2;while d*d<=n{while n%d==0{v.push(d.to_string());n/=d;}d+=1;}if n>1{v.push(n.to_string());}v.join(" ")},
 "عدد_قواسم"=>{let n=ns.get(0).copied().unwrap_or(0.0)as i64;(1..=n.abs()).filter(|i|n%i==0).count().to_string()},
 "مجموع_قواسم"=>{let n=ns.get(0).copied().unwrap_or(0.0)as i64;(1..=n.abs()).filter(|i|n%i==0).sum::<i64>().to_string()},
 "كامل_عدد"=>{let n=ns.get(0).copied().unwrap_or(0.0)as i64;if n>1&&(1..n).filter(|i|n%i==0).sum::<i64>()==n{"نعم".into()}else{"لا".into()}},
 "مربع_كامل"=>{let n=ns.get(0).copied().unwrap_or(0.0);if n>=0.0&&n.sqrt().fract()==0.0{"نعم".into()}else{"لا".into()}},
 "مكعب_كامل"=>{let n=ns.get(0).copied().unwrap_or(0.0);if n.cbrt().fract()==0.0{"نعم".into()}else{"لا".into()}},
 "رقم_أخير"=>t.chars().filter(|c|c.is_ascii_digit()).last().map(|c|c.to_string()).unwrap_or_default(),
 "أول_رقم"=>t.chars().filter(|c|c.is_ascii_digit()).next().map(|c|c.to_string()).unwrap_or_default(),
 "مجموع_أرقام"=>t.chars().filter_map(|c|c.to_digit(10)).sum::<u32>().to_string(),
 "عدد_أرقام"=>t.chars().filter(|c|c.is_ascii_digit()).count().to_string(),
 "عكس_عدد"=>t.chars().rev().collect(),
 "متناظر_عدد"|"متناظر_نص"=>{let r:String=t.chars().rev().collect();if t==r{"نعم".into()}else{"لا".into()}},
 "تشابه_نص"=>{need(2)?;let a:std::collections::HashSet<_>=args[0].chars().collect();let b:std::collections::HashSet<_>=args[1].chars().collect();fmt(a.intersection(&b).count()as f64/a.union(&b).count().max(1)as f64*100.0)},
 "مسافة_نص"=>{need(2)?;let a:Vec<char>=args[0].chars().collect();let b:Vec<char>=args[1].chars().collect();let mut dp:Vec<Vec<usize>>=(0..=a.len()).map(|i|(0..=b.len()).map(|j|if i==0{j}else if j==0{i}else{0}).collect()).collect();for i in 1..=a.len(){for j in 1..=b.len(){dp[i][j]=std::cmp::min(std::cmp::min(dp[i-1][j]+1,dp[i][j-1]+1),dp[i-1][j-1]+if a[i-1]==b[j-1]{0}else{1});}}dp[a.len()][b.len()].to_string()},
 "بادئة_مشتركة"=>{need(2)?;args[0].chars().zip(args[1].chars()).take_while(|(a,b)|a==b).map(|(a,_)|a).collect()},
 "لاحقة_مشتركة"=>{need(2)?;let mut v:Vec<char>=args[0].chars().rev().zip(args[1].chars().rev()).take_while(|(a,b)|a==b).map(|(a,_)|a).collect();v.reverse();v.into_iter().collect()},
 "حروف_مشتركة"=>{need(2)?;args[0].chars().filter(|c|args[1].contains(*c)).collect::<std::collections::HashSet<_>>().into_iter().collect()},
 "كلمات_مشتركة"=>{need(2)?;args[0].split_whitespace().filter(|w|args[1].split_whitespace().any(|x|x==*w)).collect::<Vec<_>>().join(" ")},
 "تكرار_كلمات"=>{let mut m=std::collections::BTreeMap::new();for w in t.split_whitespace(){*m.entry(w).or_insert(0)+=1;}m.iter().map(|(k,v)|format!("{}:{}",k,v)).collect::<Vec<_>>().join("\n")},
 "أكثر_كلمة"=>{let mut m=std::collections::BTreeMap::new();for w in t.split_whitespace(){*m.entry(w).or_insert(0)+=1;}m.iter().max_by_key(|(_,v)|*v).map(|(k,_)|k.to_string()).unwrap_or_default()},
 "حروف_متحركة"=>t.chars().filter(|c|"aeiouAEIOUاوي".contains(*c)).count().to_string(),
 "حروف_ساكنة"=>t.chars().filter(|c|c.is_alphabetic()&&!"aeiouAEIOUاوي".contains(*c)).count().to_string(),
 "بلا_تشكيل"=>t.chars().filter(|c|!('\u{064b}'..='\u{0652}').contains(c)).collect(),
 "ألف_موحدة"=>t.chars().map(|c|if "أإآ".contains(c){'ا'}else{c}).collect(),
 "ياء_موحدة"=>t.replace('ى',"ي"),"تاء_موحدة"=>t.replace('ة',"ه"),
 "مسافات_واحدة"=>t.split_whitespace().collect::<Vec<_>>().join(" "),
 "أسطر_فارغة"=>t.lines().filter(|l|l.trim().is_empty()).count().to_string(),
 "ترقيم_أسطر"=>args.iter().enumerate().map(|(i,a)|format!("{}: {}",i+1,a)).collect::<Vec<_>>().join("\n"),
 "اقتباس_نص"=>format!("«{}»",t),"قوس_نص"=>format!("({})",t),
 "نجوم_نص"=>{let n=t.chars().count();if n<=2{"*".repeat(n)}else{format!("{}{}",t.chars().next().unwrap(),"*".repeat(n-1))}},
 "اختصار_نص"=>{need(2)?;let n=parse_num(&args[1]).unwrap_or(10.0)as usize;args[0].chars().take(n).collect()},
 "حشو_يمين"=>{need(2)?;format!("{:width$}",args[0],width=parse_num(&args[1]).unwrap_or(10.0)as usize)},
 "حشو_يسار"=>{need(2)?;format!("{:>width$}",args[0],width=parse_num(&args[1]).unwrap_or(10.0)as usize)},
 "وسط_نص"=>{need(2)?;format!("{:^width$}",args[0],width=parse_num(&args[1]).unwrap_or(10.0)as usize)},
 "تقسيم_نص"=>{need(2)?;args[0].split(&args[1]).collect::<Vec<_>>().join("\n")},
 "دمج_نص"=>args.join(""),
 "استخراج_روابط"=>t.split_whitespace().filter(|w|w.starts_with("http")).collect::<Vec<_>>().join("\n"),
 "استخراج_بريد"=>t.split_whitespace().filter(|w|w.contains('@')).collect::<Vec<_>>().join("\n"),
 "استخراج_أرقام"=>t.split(|c:char|!c.is_ascii_digit()&&c!='.').filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" "),
 "صالح_بريد"=>if t.contains('@')&&t.contains('.'){"نعم".into()}else{"لا".into()},
 "صالح_رابط"=>if t.starts_with("http://")||t.starts_with("https://"){"نعم".into()}else{"لا".into()},
 "قوة_كلمة_سر"=>{let mut s=0;if t.len()>=8{s+=1;}if t.chars().any(|c|c.is_uppercase()){s+=1;}if t.chars().any(|c|c.is_ascii_digit()){s+=1;}if t.chars().any(|c|!c.is_alphanumeric()){s+=1;}["ضعيفة","متوسطة","جيدة","قوية","قوية جدا"][s].to_string()},
 "طول_كلمة_سر"=>t.chars().count().to_string(),
 "عشوائي_عدد"=>{let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_nanos()).unwrap_or(0);let max=ns.get(0).copied().unwrap_or(100.0)as u128;(n%(max+1)).to_string()},
 "عشوائي_حرف"=>{let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_nanos()).unwrap_or(0);((b'a'+(n%26)as u8)as char).to_string()},
 "معرف_فريد"=>format!("{:016x}",fnv(format!("{:?}",std::time::SystemTime::now()).as_bytes())),
 "رمز_تحقق"=>{let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_nanos()).unwrap_or(0);format!("{:06}",n%1000000)},
 "لون_ست_عشري"=>format!("#{:02x}{:02x}{:02x}",ns.get(0).copied().unwrap_or(0.0)as u8,ns.get(1).copied().unwrap_or(0.0)as u8,ns.get(2).copied().unwrap_or(0.0)as u8),
 "أحمر_لون"|"أخضر_لون"|"أزرق_لون"=>{let h=t.trim_start_matches('#');let i=match name{"أحمر_لون"=>0,"أخضر_لون"=>2,_=>4};u8::from_str_radix(h.get(i..i+2).unwrap_or("0"),16).unwrap_or(0).to_string()},
 "عكس_لون"=>{let h=t.trim_start_matches('#');let v=|i:usize|255-u8::from_str_radix(h.get(i..i+2).unwrap_or("0"),16).unwrap_or(0);format!("#{:02x}{:02x}{:02x}",v(0),v(2),v(4))},
 "رمادي_لون"|"سطوع_لون"=>{let h=t.trim_start_matches('#');let v=|i:usize|u8::from_str_radix(h.get(i..i+2).unwrap_or("0"),16).unwrap_or(0)as u32;((v(0)+v(2)+v(4))/3).to_string()},
 "داكن_لون"|"فاتح_لون"=>{let h=t.trim_start_matches('#');let v=|i:usize|u8::from_str_radix(h.get(i..i+2).unwrap_or("0"),16).unwrap_or(0)as u32;let avg=(v(0)+v(2)+v(4))/3;if (name=="داكن_لون")==(avg<128){"نعم".into()}else{"لا".into()}},
 "مساحة_مربع"=>fmt(ns.get(0).copied().unwrap_or(0.0).powi(2)),
 "محيط_مربع"=>fmt(ns.get(0).copied().unwrap_or(0.0)*4.0),
 "محيط_مستطيل"=>fmt(2.0*(ns.get(0).copied().unwrap_or(0.0)+ns.get(1).copied().unwrap_or(0.0))),
 "مساحة_معين"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)/2.0),
 "حجم_مكعب"=>fmt(ns.get(0).copied().unwrap_or(0.0).powi(3)),
 "حجم_كرة"=>fmt(4.0/3.0*std::f64::consts::PI*ns.get(0).copied().unwrap_or(0.0).powi(3)),
 "حجم_أسطوانة"=>fmt(std::f64::consts::PI*ns.get(0).copied().unwrap_or(0.0).powi(2)*ns.get(1).copied().unwrap_or(0.0)),
 "حجم_مخروط"=>fmt(std::f64::consts::PI*ns.get(0).copied().unwrap_or(0.0).powi(2)*ns.get(1).copied().unwrap_or(0.0)/3.0),
 "قطر_دائرة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*2.0),
 "نصف_قطر"=>fmt(ns.get(0).copied().unwrap_or(0.0)/2.0),
 "زاوية_مثلث"=>fmt(180.0-ns.get(0).copied().unwrap_or(0.0)-ns.get(1).copied().unwrap_or(0.0)),
 "ميل_خط"=>fmt((ns.get(3).copied().unwrap_or(0.0)-ns.get(1).copied().unwrap_or(0.0))/(ns.get(2).copied().unwrap_or(1.0)-ns.get(0).copied().unwrap_or(0.0))),
 "مسافة_نقطتين"=>fmt(((ns.get(2).copied().unwrap_or(0.0)-ns.get(0).copied().unwrap_or(0.0)).powi(2)+(ns.get(3).copied().unwrap_or(0.0)-ns.get(1).copied().unwrap_or(0.0)).powi(2)).sqrt()),
 "وسط_نقطتين"=>format!("{} {}",fmt((ns.get(0).copied().unwrap_or(0.0)+ns.get(2).copied().unwrap_or(0.0))/2.0),fmt((ns.get(1).copied().unwrap_or(0.0)+ns.get(3).copied().unwrap_or(0.0))/2.0)),
 "سرعة"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)),
 "زمن_رحلة"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)),
 "مسافة_رحلة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)),
 "كثافة"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)),
 "كتلة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)),
 "قوة"=>fmt(ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0)),
 "طاقة_حركية"=>fmt(0.5*ns.get(0).copied().unwrap_or(0.0)*ns.get(1).copied().unwrap_or(0.0).powi(2)),
 "مؤشر_كتلة"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0).powi(2)),
 "عمر_ميلاد"=>fmt(2026.0-ns.get(0).copied().unwrap_or(2026.0)),
 "ثواني_يوم"=>"86400".into(),"دقائق_يوم"=>"1440".into(),"ساعات_أسبوع"=>"168".into(),"أيام_سنة"=>"365".into(),"أسابيع_سنة"=>"52".into(),
 "شهور_سنوات"=>fmt(ns.get(0).copied().unwrap_or(0.0)/12.0),
 "سنوات_شهور"=>fmt(ns.get(0).copied().unwrap_or(0.0)*12.0),
 "كيلوبايت_بايت"=>fmt(ns.get(0).copied().unwrap_or(0.0)*1024.0),
 "ميجابايت_بايت"=>fmt(ns.get(0).copied().unwrap_or(0.0)*1048576.0),
 "جيجابايت_بايت"=>fmt(ns.get(0).copied().unwrap_or(0.0)*1073741824.0),
 "بايت_كيلوبايت"=>fmt(ns.get(0).copied().unwrap_or(0.0)/1024.0),
 "سرعة_تنزيل"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)),
 "حجم_مقروء"=>{let n=ns.get(0).copied().unwrap_or(0.0);if n>=1073741824.0{format!("{} جيجا",fmt(n/1073741824.0))}else if n>=1048576.0{format!("{} ميجا",fmt(n/1048576.0))}else if n>=1024.0{format!("{} كيلو",fmt(n/1024.0))}else{format!("{} بايت",fmt(n))}},
 "وقت_مقروء"=>{let n=ns.get(0).copied().unwrap_or(0.0)as u64;format!("{} ساعة {} دقيقة {} ثانية",n/3600,(n%3600)/60,n%60)},
 "عملة_تنسيق"=>format!("{:.2}",ns.get(0).copied().unwrap_or(0.0)),
 "عدد_فواصل"=>{let s=format!("{}",ns.get(0).copied().unwrap_or(0.0)as i64);let mut o=String::new();for(i,c)in s.chars().enumerate(){if i>0&&(s.len()-i)%3==0{o.push(',');}o.push(c);}o},
 "نسبة_تنسيق"=>format!("{}%",fmt(ns.get(0).copied().unwrap_or(0.0))),
 "كسر_عشري"=>fmt(ns.get(0).copied().unwrap_or(0.0)/ns.get(1).copied().unwrap_or(1.0)),
 "عشري_كسر"=>{let n=ns.get(0).copied().unwrap_or(0.0);let d=1000i64;let num=(n*d as f64)as i64;let g=gcd(num,d);format!("{}/{}",num/g,d/g)},
 "تقريب_منازل"=>{let p=10f64.powi(ns.get(1).copied().unwrap_or(2.0)as i32);fmt((ns.get(0).copied().unwrap_or(0.0)*p).round()/p)},
 "جمع_كسور"=>{let a=ns.get(0).copied().unwrap_or(0.0)as i64;let b=ns.get(1).copied().unwrap_or(1.0)as i64;let c=ns.get(2).copied().unwrap_or(0.0)as i64;let d=ns.get(3).copied().unwrap_or(1.0)as i64;let num=a*d+c*b;let den=b*d;let g=gcd(num,den);format!("{}/{}",num/g,den/g)},
 "ضرب_كسور"=>{let num=(ns.get(0).copied().unwrap_or(0.0)*ns.get(2).copied().unwrap_or(0.0))as i64;let den=(ns.get(1).copied().unwrap_or(1.0)*ns.get(3).copied().unwrap_or(1.0))as i64;let g=gcd(num,den);format!("{}/{}",num/g,den/g)},
 "تبسيط_كسر"=>{let a=ns.get(0).copied().unwrap_or(0.0)as i64;let b=ns.get(1).copied().unwrap_or(1.0)as i64;let g=gcd(a,b);format!("{}/{}",a/g,b/g)},
 "مقارنة_عددين"=>{let a=ns.get(0).copied().unwrap_or(0.0);let b=ns.get(1).copied().unwrap_or(0.0);if a>b{"الأول أكبر".into()}else if a<b{"الثاني أكبر".into()}else{"متساويان".into()}},
 "بين_عددين"=>{let x=ns.get(0).copied().unwrap_or(0.0);if x>=ns.get(1).copied().unwrap_or(0.0)&&x<=ns.get(2).copied().unwrap_or(0.0){"نعم".into()}else{"لا".into()}},
 "تثبيت_عدد"=>fmt(ns.get(0).copied().unwrap_or(0.0).clamp(ns.get(1).copied().unwrap_or(0.0),ns.get(2).copied().unwrap_or(0.0))),
 "إشارة_عدد"=>{let x=ns.get(0).copied().unwrap_or(0.0);if x>0.0{"موجب".into()}else if x<0.0{"سالب".into()}else{"صفر".into()}},
 "صفر_عدد"=>if ns.get(0).copied().unwrap_or(0.0)==0.0{"نعم".into()}else{"لا".into()},
 "منتهي_عدد"=>if ns.get(0).copied().unwrap_or(0.0).is_finite(){"نعم".into()}else{"لا".into()},
 "صحيح_عدد"=>if ns.get(0).copied().unwrap_or(0.0).fract()==0.0{"نعم".into()}else{"لا".into()},
 "عشري_عدد"=>if ns.get(0).copied().unwrap_or(0.0).fract()!=0.0{"نعم".into()}else{"لا".into()},
 "قيمة_مكانية"=>fmt(ns.get(0).copied().unwrap_or(0.0)),
 _=>return Err(format!("ميزة غير معروفة: {}",name)),
 };
 Ok(format!("{}\n",out))
}
#[cfg(test)]
mod tests{use super::*;#[test]fn features_work(){assert!(feature_count()>=130);assert_eq!(run_feature("عكس_نص",&["abc".into()]).unwrap().trim(),"cba");assert_eq!(run_feature("جمع_أعداد",&["2".into(),"3".into()]).unwrap().trim(),"5");assert_eq!(run_feature("قاعدة64",&["hi".into()]).unwrap().trim(),"aGk=");}}
