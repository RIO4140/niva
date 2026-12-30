## تنزيل الترمنال / Download the terminal

[تنزيل ترمنال نيفا 1.2.28 لأندرويد / Download Niva Terminal 1.2.28 for Android](https://niva-downloads.pages.dev/niva-terminal-1.2.28.apk)

Requires Android 7.0 or newer (API 24), arm64-v8a only, no 32-bit build. / يتطلب أندرويد 7.0 أو أحدث (API 24)، arm64-v8a فقط، لا يوجد بناء 32 بت.

نيفا لغة برمجة عربية عامة الغرض، مصممة لبناء الأنظمة والتطبيقات والألعاب، مع بيئة تشغيل وترمنال بالعربية يتيحان تثبيت أدوات ولغات أخرى وتشغيلها من داخلها. Niva is a general-purpose Arabic programming language, designed for building systems, applications, and games, with an Arabic runtime environment and terminal that allow installing other tools and languages and running them from within it.

**صنع بواسطة محمود عبد النبي / Made by Mahmoud Abdelnabi**

<p align="center">
  <img src="logo.png" alt="نيفا" width="180">
</p>

<h1 align="center">Niva / نيفا</h1>

<p align="center"><a href="README.md">English / الإنجليزية</a> | <a href="docs/en/README.md">Documentation / التوثيق</a></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License: Apache-2.0 / الترخيص: أباتشي 2.0"></a>
</p>

<p align="center">
  <img src="assets/social-preview.png" alt="Niva / نيفا" width="720">
</p>

<details>
<summary><strong>Read more / اقرأ أكثر</strong></summary>

### About Niva / عن نيفا

Niva was created so that a programmer can write, run, and learn in Arabic without giving up the power of modern software development. The language itself is Arabic: its keywords, commands, messages, lessons, and terminal are written for the Arabic reader in clarity, while the project remains open to the whole world through bilingual documentation. / صُنعت نيفا ليكتب المبرمج ويشغّل ويتعلم بالعربية دون أن يتنازل عن قوة تطوير البرمجيات الحديث. اللغة نفسها عربية: كلماتها وأوامرها ورسائلها ودروسها وترمنالها مكتوبة للقارئ العربي بوضوح، ويظل المشروع مفتوحا للعالم كله بتوثيق بالعربية والإنجليزية.

### The language / اللغة

Programs in Niva are written in Arabic. A first program can print a greeting, store values, compute results, define functions, and grow step by step into larger programs. The lessons in this repository start with a quick start, then the basics, then worked examples, and the example programs show the language in use. / تُكتب برامج نيفا بالعربية. يبدأ البرنامج الأول بطباعة تحية وحفظ قيم وحساب نتائج وتعريف دوال، ثم ينمو خطوة بعد خطوة إلى برامج أكبر. تبدأ الدروس في هذا المستودع ببداية سريعة، ثم الأساسيات، ثم أمثلة محلولة، وتُظهر برامج الأمثلة اللغة أثناء العمل.

Niva is not limited to teaching. Education is one use of the language, not its definition and not its ceiling. / نيفا ليست مقصورة على التعليم. التعليم استخدام واحد للغة، وليس تعريفها ولا سقفها.

### The terminal and the environment / الترمنال والبيئة

Niva ships with its own terminal. The terminal is the home of the language: you write Arabic commands and run Arabic programs in the same place. / تأتي نيفا مع ترمنالها الخاص. الترمنال هو بيت اللغة: تكتب أوامر عربية وتشغّل برامج عربية في المكان نفسه.

Other languages and tools are separate tools that Niva can run from inside its terminal where the platform supports them. They are not part of the Niva language itself. Python is the first of these tools where it is supported, while the commands and messages around it stay in Arabic. / اللغات والأدوات الأخرى أدوات منفصلة يمكن لنيفا تشغيلها من داخل ترمنالها حيث تدعمها المنصة، وليست جزءا من لغة نيفا نفسها. بايثون أولى هذه الأدوات حيث تُدعم، بينما تبقى الأوامر والرسائل حولها بالعربية.

Command data and tool packages update inside the terminal without replacing the whole terminal: `حدث حزم` first updates the local package registry record and lists new, changed and removed packages with version, size and license, then updates modules as before, while `حدث أوامر` downloads only command data, names on built-in commands with no code and no new features, verifies its checksum against a registry manifest checksum embedded in the terminal, and keeps a rollback, `حدث أدوات` reads the package registry, and `ارجع أوامر` restores the previous data pack. New registry entries must carry a license, old entries without one show the license as unknown, code-carrying packages are rejected before download or confirmation until signature verification exists, and the tools list marks each tool downloadable from the registry or unavailable with its reason. / بيانات الأوامر وحزم الأدوات تُحدَّث داخل الترمنال دون استبدال الترمنال كله: `حدث حزم` يحدّث أولا سجل الحزم المحلي ويسرد الحزم الجديدة والمتغيرة والمحذوفة بنسختها وحجمها وترخيصها، ثم يحدّث الوحدات كما قبل، و`حدث أوامر` ينزل بيانات أوامر فقط، أسماء على أوامر مدمجة بلا كود وبلا ميزات جديدة، ويتحقق من بصمتها مقابل بصمة سجل مدمجة في الترمنال، ويحتفظ بنسخة للرجوع، و`حدث أدوات` يقرأ سجل الحزم، و`ارجع أوامر` يرجع بحزمة البيانات السابقة. الحزم الجديدة في السجل يجب أن تحمل ترخيصا، والقديمة بلا ترخيص يظهر ترخيصها غير معروف، والحزم الحاملة لكود تُرفض قبل التنزيل أو التأكيد حتى يتوفر التحقق من التوقيع، وقائمة الأدوات تعلّم كل أداة قابلة للتنزيل من السجل أو غير متاحة مع سببها.

### Current limits / الحدود الحالية

- Python is not included in the Android terminal package. On Android arm64, the install command downloads the Python package onto the phone from a fixed endpoint in the code, verifies its checksum before unpacking, and the checksum proves the transfer arrived intact, not where it came from. The Python module is not supported in the browser or in the native compiled engine yet. / بايثون غير مضمنة في حزمة ترمنال أندرويد. على أندرويد arm64 ينزل أمر التثبيت حزمة بايثون على الهاتف من نقطة ثابتة في الكود، ويتحقق من بصمتها قبل فكها، والبصمة تثبت سلامة النقل لا مصدره. ووحدة بايثون غير مدعومة بعد في المتصفح أو في المحرك الأصلي المترجم.
- The tool registration command finds a tool that is already on the device, records it, and verifies its version; it does not download the tool, and it fails if the tool is absent. / أمر تسجيل الأداة يجد أداة موجودة أصلا على الجهاز ويسجلها ويتحقق من إصدارها؛ وهو لا ينزل الأداة، ويفشل إذا لم تكن موجودة.
- Other tools and languages are separate tools, not part of the Niva language, and support varies by platform. / الأدوات واللغات الأخرى أدوات منفصلة، وليست جزءا من لغة نيفا، والدعم يختلف حسب المنصة.
- A complete language for systems, applications, infrastructure, security testing, and games is the goal; no measured superiority over other languages is claimed here. / لغة كاملة للأنظمة والتطبيقات والبنية التحتية واختبارات الأمان والألعاب هي الهدف؛ ولا يُدعى هنا تفوق مقيس على لغات أخرى.
- File access is restricted to the program folder by default. Trust mode removes that restriction, so use it only with programs you trust; the Python bridge requires trust mode. / الوصول إلى الملفات مقيد بمجلد البرنامج افتراضيا. وضع الثقة يزيل هذا القيد، فاستخدمه فقط مع برامج تثق بها؛ وجسر بايثون يتطلب وضع الثقة.

### Playgrounds and lessons / الملاعب والدروس

You can try Niva directly in the browser playground or the console playground linked below, with nothing to install. The lessons and example programs in this repository take you from the first line to complete programs. / يمكنك تجربة نيفا مباشرة في ملعب المتصفح أو ملعب وحدة التحكم المرتبطين أدناه، دون تثبيت أي شيء. وتأخذك الدروس وبرامج الأمثلة في هذا المستودع من السطر الأول إلى برامج كاملة.

### Open source / مفتوحة المصدر

Niva is open source under the Apache-2.0 license. You may use it, study it, build with it, and build on it, including in commercial work, while keeping the license and notices. Contributions, issues, and discussion are welcome through this repository. / نيفا مفتوحة المصدر بترخيص أباتشي 2.0. يمكنك استخدامها ودراستها والبناء بها والبناء عليها، بما في ذلك العمل التجاري، مع الحفاظ على الترخيص والإشعارات. المساهمات والقضايا والنقاش مرحب بها عبر هذا المستودع.

</details>

## Playgrounds / الملاعب

- [Browser playground / ملعب المتصفح](https://niva-playground.pages.dev/playground/)
- [Console playground / ملعب الكونسول](https://niva-playground.pages.dev/playground/console/)

## Lessons / الدروس

- [Quick start / بداية سريعة](docs/src/quickstart.md)
- [Basics / الأساسيات](docs/src/basics.md)
- [Examples / الأمثلة](docs/src/examples.md)
- [Example programs / برامج مثال](engine/examples)

The lessons are in Arabic. The example programs are in the repository. / الدروس بالعربية. برامج المثال في المستودع.

## More / المزيد

- [Terminal source / مصدر الترمنال](terminal)
- [Contributing / المساهمة](CONTRIBUTING.md) | [المساهمة / Contributing](CONTRIBUTING.ar.md)
- [Security / الأمان](SECURITY.md) | [الأمان / Security](SECURITY.ar.md)
- [Documentation in Arabic / التوثيق بالعربية](docs/ar/README.md)

## License / الترخيص

Apache-2.0. / أباتشي 2.0.
