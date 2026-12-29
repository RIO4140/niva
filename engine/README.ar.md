[English](README.md)

# محرك نيفا

المحرك مكتوب بلغة Rust. فيه المحلل اللفظي والمحلل النحوي ومترجم البايت كود والآلة الافتراضية وتوليد الكود الأصلي.

## البناء

```
cargo build --release
```

## التشغيل

```
./target/release/niva examples/01-hello.نيفا
./target/release/niva examples/08-full-program.نيفا
./target/release/niva --تفاعلي
```

في Windows الملف هو `target\release\niva.exe`. المثبت يثبت الأمر باسم `نيفا`.

## الاختبار

```
cargo test
```

## الترخيص

Apache-2.0. راجع `../LICENSE`.
