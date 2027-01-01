[English](CONTRIBUTING.md)

# المساهمة

## الطريقة

1. افتح بلاغا قبل التغييرات الكبيرة.
2. اعمل فرعا من `main`.
3. شغل الاختبارات من `engine/` بأمر `cargo test`.
4. افتح طلب سحب واشرح التغيير والاختبارات التي شغلتها.

## القواعد

- خلي التغيير صغيرا وواضحا.
- التوثيق بالعربي والإنجليزي معا. كل صفحة إنجليزية لها ترجمة عربية.
- كلمات اللغة والأسماء والأمثلة بالعربي.

## أدلة الإصدار

- كل بيان حزمة أدلة إصدار يحمل سطرا واحدا يسمي فحص تخطي المزامنة عند نفس الحجم ومصدر أقدم ونتيجته على الرأس المشحون، بهذا الشكل بالضبط: `same-size older-mtime sync skip check: <pass/fail/not-run> on <head>`. الحزمة التي يخلو بيانها من هذا السطر ناقصة ولا تُشحن. / Every release evidence package manifest carries one line naming the same-size older-mtime sync skip check and its result on the shipped head, in this exact shape: `same-size older-mtime sync skip check: <pass/fail/not-run> on <head>`. A package whose manifest lacks this line is incomplete and must not ship.
