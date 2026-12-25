<p align="center"><img src="logo.png" alt="Niva" width="180"></p>

# Niva

[![CI](https://github.com/RIO4140/niva/actions/workflows/ci.yml/badge.svg)](https://github.com/RIO4140/niva/actions/workflows/ci.yml)

Niva is a programming language with Arabic syntax. Programs are written with Arabic keywords and run in the official Niva terminal or in the browser playground.

Author: Mahmoud Abdel Nabi.

## Download

- Android terminal: [niva-terminal-1.2.19.apk](https://github.com/RIO4140/niva/releases/download/v1.2.19/niva-terminal-1.2.19.apk)
- Browser playground: https://rio4140.github.io/niva/playground/

Windows and macOS terminal builds are produced by the Terminal workflow.

## Usage

Run a program:

```
نيفا program.نيفا
```

Build a native binary:

```
نيفا ابن --أصلي program.نيفا
```

Start the interactive session:

```
نيفا --تفاعلي
```

## Example

```
دالة تقدير(درجة):
    إذا درجة >= ٩٠:
        ارجع "ممتاز"
    وإلا إذا درجة >= ٥٠:
        ارجع "ناجح"
    وإلا:
        ارجع "راسب"
اطبع تقدير(٨٥)
```

Output:

```
ناجح
```

## Documentation

- `docs/src/`: language documentation
- `engine/README.md`: engine build and usage

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Security

See [SECURITY.md](SECURITY.md).

## License

AGPL-3.0. See `LICENSE`.
