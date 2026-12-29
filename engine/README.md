[العربية](README.ar.md)

# Niva Engine

The engine is written in Rust. It contains the lexer, parser, bytecode compiler, virtual machine, and native code generation.

## Build

```
cargo build --release
```

## Run

```
./target/release/niva examples/01-hello.نيفا
./target/release/niva examples/08-full-program.نيفا
./target/release/niva --تفاعلي
```

On Windows, the binary is `target\release\niva.exe`. The installer installs the command as `نيفا`.

## Test

```
cargo test
```

## License

Apache-2.0. See `../LICENSE`.
