# Niva Engine

The engine is written in Rust. It contains the lexer, parser, bytecode compiler, virtual machine, and native code generation.

## Build

```
cargo build --release
```

## Run

```
./target/release/نيفا examples/01-hello.نيفا
./target/release/نيفا examples/08-full-program.نيفا
./target/release/نيفا --تفاعلي
```

## Test

```
cargo test
```

## License

AGPL-3.0. See `../LICENSE`.
