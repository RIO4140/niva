# Python inside Niva

[العربية](./python.ar.md)

Niva can call Python through the `بايثون` module. Python runs in a separate process, and values cross as JSON.

Run with trust mode:

```text
نيفا --اسمح-بالكل engine/examples/34-بايثون.نيفا
```

```niva
استورد بايثون
اطبع بايثون.قيم("6 * 7")
اطبع بايثون.ناد("math", "sqrt", [81])
اطبع بايثون.نفذ("print('from python')")
```

Output:

```text
٤٢
٩
from python
```

Functions:

Every call below requires trust mode: run the program with `--اسمح-بالكل`.

كل نداء أدناه يحتاج وضع الثقة: شغل البرنامج بالعلم `--اسمح-بالكل`.

| Function | Meaning |
|---|---|
| `بايثون.قيم(code)` | Evaluate a Python expression and return its value |
| `بايثون.ناد(module, function, args)` | Import a Python module and call a function |
| `بايثون.نفذ(code)` | Run Python statements and return printed text |

Set `NIVA_PYTHON` to choose the Python interpreter. Each call starts a fresh Python process, so Python variables do not persist between calls. Supported values are numbers, text, booleans, lists, dictionaries, and nothing. The native compiled engine, browser, and Android do not support this module yet.

Python is a separate tool that the Niva terminal runs. Python is not part of the Niva language. A release may bundle Python next to the Niva executable only for convenience, so people can use Python tools through Niva without a separate install.

Lookup order: bundled `python` folder next to the executable, then `NIVA_PYTHON`, then system `python3`. Packaging layout: `niva` executable, `python/` runtime folder, `NOTICE`, and `python/LICENSE.txt` with the Python Software Foundation license. Build the bundle with `python3 tools/package_python.py --python-dir <runtime> --output dist`, or `--windows-embed` for the Windows embeddable package.

In the terminal, type `ثبت بايثون` to prepare the Python tool and verify its version with Arabic messages.
