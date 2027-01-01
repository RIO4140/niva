[العربية](CONTRIBUTING.ar.md)

# Contributing

## Process

1. Open an issue before large changes.
2. Create a branch from `main`.
3. Run the test suite from `engine/` with `cargo test`.
4. Open a pull request describing the change and the tests run.

## Standards

- Keep changes small and focused.
- Documentation is written in English and Arabic together. Every English page has an Arabic translation.
- Language keywords, identifiers, and examples are in Arabic.

## Release evidence

- Every release evidence package manifest carries one line naming the same-size older-mtime sync skip check and its result on the shipped head, in this exact shape: `same-size older-mtime sync skip check: <pass/fail/not-run> on <head>`. A package whose manifest lacks this line is incomplete and must not ship. / كل بيان حزمة أدلة إصدار يحمل سطرا واحدا يسمي فحص تخطي المزامنة عند نفس الحجم ومصدر أقدم ونتيجته على الرأس المشحون، بهذا الشكل بالضبط: `same-size older-mtime sync skip check: <pass/fail/not-run> on <head>`. الحزمة التي يخلو بيانها من هذا السطر ناقصة ولا تُشحن.
