
use std::path::Path;
pub const FEATURES: &[(&str,&str)] = &[
("عكس_نص","عكس النص"), ("طول_نص","طول النص"), ("عدد_كلمات","عدد الكلمات"), ("عدد_أسطر","عدد الأسطر"), ("كبير_حروف","حروف كبيرة"), ("صغير_حروف","حروف صغيرة"), ("أول_حرف","أول حرف"), ("آخر_حرف","آخر حرف"), ("قص_مسافات","قص المسافات"), ("كرر_نص","تكرار نص"), ("استبدل_نص","استبدال نص"), ("يحتوي_نص","يحتوي نص"), ("يبدأ_بنص","يبدأ بنص"), ("ينتهي_بنص","ينتهي بنص"), ("فرز_كلمات","فرز الكلمات"), ("عكس_كلمات","عكس الكلمات"), ("فريد_كلمات","كلمات فريدة"), ("عد_حرف","عد حرف"), ("موضع_نص","موضع نص"), ("عنوان_نص","نص كعنوان"), ("بلا_مسافات","إزالة المسافات"), ("مسافات_شرطة","مسافات إلى شرطة"), ("شرطة_مسافات","شرطة إلى مسافات"), ("أرقام_فقط","الأرقام فقط"), ("حروف_فقط","الحروف فقط"), ("قلب_حالة","قلب حالة الحروف"), ("جمل_نص","تقسيم جمل"), ("أطول_كلمة","أطول كلمة"), ("أقصر_كلمة","أقصر كلمة"), ("متوسط_كلمة","متوسط طول الكلمة"), ("قاعدة64","ترميز قاعدة64"), ("فك_قاعدة64","فك قاعدة64"), ("ست_عشري","ترميز ست عشري"), ("فك_ست_عشري","فك ست عشري"), ("رابط_ترميز","ترميز رابط"), ("رابط_فك","فك رابط"), ("بصمة_نص","بصمة نص"), ("مجموع_بايت","مجموع البايتات"), ("بايتات_نص","عدد البايتات"), ("ثنائي_عدد","عدد ثنائي"), ("ثماني_عدد","عدد ثماني"), ("ست_عشري_عدد","عدد ست عشري"), ("من_ثنائي","من ثنائي"), ("من_ست_عشري","من ست عشري"), ("روماني","عدد روماني"), ("عربي_أرقام","أرقام عربية"), ("غربي_أرقام","أرقام غربية"), ("جمع_أعداد","جمع أعداد"), ("ضرب_أعداد","ضرب أعداد"), ("متوسط_أعداد","متوسط أعداد"), ("أكبر_عدد","أكبر عدد"), ("أصغر_عدد","أصغر عدد"), ("مدى_أعداد","مدى أعداد"), ("مجموع_مربعات","مجموع المربعات"), ("جذر_عدد","جذر عدد"), ("مربع_عدد","مربع عدد"), ("مكعب_عدد","مكعب عدد"), ("مطلق_عدد","قيمة مطلقة"), ("تقريب_عدد","تقريب عدد"), ("أرضية_عدد","أرضية عدد"), ("سقف_عدد","سقف عدد"), ("عاملي","عاملي"), ("أولي","عدد أولي"), ("زوجي","عدد زوجي"), ("فردي","عدد فردي"), ("قاسم_مشترك","قاسم مشترك"), ("مضاعف_مشترك","مضاعف مشترك"), ("نسبة_مئوية","نسبة مئوية"), ("خصم","حساب خصم"), ("ضريبة","حساب ضريبة"), ("فائدة","فائدة بسيطة"), ("مساحة_دائرة","مساحة دائرة"), ("محيط_دائرة","محيط دائرة"), ("مساحة_مستطيل","مساحة مستطيل"), ("مساحة_مثلث","مساحة مثلث"), ("فيثاغورس","فيثاغورس"), ("حرارة_فهرنهايت","حرارة فهرنهايت"), ("حرارة_مئوية","حرارة مئوية"), ("كيلو_ميل","كيلو إلى ميل"), ("ميل_كيلو","ميل إلى كيلو"), ("كيلو_رطل","كيلو إلى رطل"), ("رطل_كيلو","رطل إلى كيلو"), ("متر_قدم","متر إلى قدم"), ("قدم_متر","قدم إلى متر"), ("لتر_جالون","لتر إلى جالون"), ("جالون_لتر","جالون إلى لتر"), ("ثواني_دقائق","ثواني إلى دقائق"), ("دقائق_ساعات","دقائق إلى ساعات"), ("أيام_أسابيع","أيام إلى أسابيع"), ("جيجا_ميجا","جيجا إلى ميجا"), ("ميجا_كيلو","ميجا إلى كيلو"), ("حجم_ملف","حجم ملف"), ("نوع_ملف","نوع ملف"), ("امتداد_ملف","امتداد ملف"), ("اسم_ملف","اسم ملف"), ("مجلد_ملف","مجلد ملف"), ("أسطر_ملف","أسطر ملف"), ("كلمات_ملف","كلمات ملف"), ("حروف_ملف","حروف ملف"), ("أول_أسطر","أول أسطر ملف"), ("آخر_أسطر","آخر أسطر ملف"), ("بصمة_ملف","بصمة ملف"), ("فارغ_ملف","ملف فارغ"), ("قابل_قراءة","قابل للقراءة"), ("مجلد_موجود","مجلد موجود"), ("عدد_ملفات","عدد ملفات مجلد"), ("عدد_مجلدات","عدد مجلدات"), ("حجم_مجلد","حجم مجلد"), ("أكبر_ملف","أكبر ملف"), ("أصغر_ملف","أصغر ملف"), ("قائمة_ملفات","قائمة ملفات"), ("قائمة_مجلدات","قائمة مجلدات"), ("ملفات_امتداد","ملفات بامتداد"), ("بحث_اسم","بحث بالاسم"), ("وقت_الآن","الوقت الآن"), ("تاريخ_اليوم","تاريخ اليوم"), ("يوم_أسبوع","يوم الأسبوع"), ("سنة_كبيسة","سنة كبيسة"), ("أيام_شهر","أيام شهر"), ("بيئة_متغير","متغير بيئة"), ("مجلد_بيت","مجلد البيت"), ("مستخدم_حالي","المستخدم الحالي"), ("نظام_تشغيل","نظام التشغيل"), ("معمارية","معمارية الجهاز"), ("عدد_معالجات","عدد المعالجات"), ("ذاكرة_حرة","ذاكرة حرة"), ("مساحة_قرص","مساحة قرص"), ("عنوان_مضيف","اسم المضيف"), ("مسار_حالي","المسار الحالي"), ("نسخة_نيفا","نسخة نيفا"), ("مميزات","قائمة المميزات"), ("عدد_مميزات","عدد المميزات")
];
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
 _=>return Err(format!("ميزة غير معروفة: {}",name)),
 };
 Ok(format!("{}\n",out))
}
#[cfg(test)]
mod tests{use super::*;#[test]fn features_work(){assert!(feature_count()>=130);assert_eq!(run_feature("عكس_نص",&["abc".into()]).unwrap().trim(),"cba");assert_eq!(run_feature("جمع_أعداد",&["2".into(),"3".into()]).unwrap().trim(),"5");assert_eq!(run_feature("قاعدة64",&["hi".into()]).unwrap().trim(),"aGk=");}}
