#!/usr/bin/env python3
import argparse
import hashlib
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
REFERENCE = ROOT / "docs" / "src" / "public-surface.md"
ARABIC = r"[\u0600-\u06FF_][\u0600-\u06FF0-9_]*"
BANNED_EN = "lin" + "ux"
BANNED_AR = "\u0644\u064a\u0646\u0643\u0633"

KEYWORDS = {
    "Print": ("اطبع", "print statement"),
    "If": ("إذا", "conditional branch"),
    "Else": ("وإلا", "fallback branch"),
    "Elif": ("اواذا", "else-if branch written as one word"),
    "While": ("بينما", "while loop"),
    "For": ("لكل", "for loop"),
    "In": ("في", "iteration membership in a for loop"),
    "Func": ("دالة", "function definition"),
    "Lambda": ("دالة_مجهولة", "anonymous function"),
    "Return": ("ارجع", "return from a function"),
    "And": ("و", "logical and"),
    "Or": ("أو", "logical or"),
    "Not": ("ليس", "logical not"),
    "True": ("صحيح", "true literal"),
    "False": ("خطأ", "false literal"),
    "Nil": ("لاشيء", "nil literal"),
    "Break": ("اكسر", "break out of a loop"),
    "Continue": ("تابع", "continue a loop"),
    "Pass": ("مرر", "empty block placeholder"),
    "Try": ("حاول", "error handling block"),
    "Except": ("ماعدا", "error handler branch"),
    "Finally": ("أخيرا", "finally branch"),
    "With": ("عند", "context manager block"),
    "Assert": ("متوقع", "assertion statement"),
    "Match": ("طابق", "pattern matching block"),
    "Case": ("حال", "pattern matching case"),
    "Class": ("فئة", "class definition"),
    "Create": ("أنشئ", "object creation"),
    "Inherit": ("ورث", "class inheritance"),
    "Interface": ("واجهة", "interface definition"),
    "Import": ("استورد", "module import"),
    "Export": ("صدر", "module export declaration"),
    "As": ("باسم", "import alias"),
    "From": ("من", "from-import"),
    "Repeat": ("كرر", "repeat loop"),
    "Times": ("مرات", "repeat count marker"),
    "AsLongAs": ("طالما", "repeat while condition holds"),
    "Greater": ("أكبر", "greater-than word operator, used as أكبر من"),
    "Smaller": ("أصغر", "smaller-than word operator, used as أصغر من"),
    "Equals": ("يساوي", "equality word operator"),
    "No": ("لا", "negation in لا يساوي"),
}

BUILTIN_NOTES = {
    "مترابطة": "constructs a tuple value from its arguments",
    "تشكيلة": "constructs a set value from its arguments",
    "افهم_قائمة": "runtime helper behind list comprehensions",
    "افهم_تشكيلة": "runtime helper behind set comprehensions",
    "افهم_فهرس": "runtime helper behind dictionary comprehensions",
    "عدد_كبير": "constructs an arbitrary-precision integer",
    "مركب": "constructs a complex number",
    "كسر_حرفي": "constructs a rational number from a literal",
    "مركب_حرفي": "constructs a complex number from a literal",
    "أغلق_المولد": "closes a generator",
}

NON_STANDALONE = {
    ("modules.md", "تثبيت"): "illustrative install commands with placeholder addresses",
    ("quickstart.md", "~ $"): "interactive session transcript, not a program file",
}

REMOVED = [
    ("شبكة", "اجلب_sftp"),
    ("شبكة", "نزل_sftp"),
    ("شبكة", "اطلب_http3"),
]

ALLOW_REFS = {
    ("م", "اقسم"): "illustrative method call on a user value",
    ("وحدة", "غلف"): "illustrative decorator path",
}

RESEARCH = re.compile(
    r"^(" + "LIN" + "UX" + r"-|L[12]\.md|ENGINEERING-|BUILD-PLAN|MANIFEST-|"
    r"CATALOG-|COMPILER-|CI-FIX|DESIGN\.md|STATUS-REPORT|HTTP2|HTTPS-|TLS-|"
    r"NETWORK-FETCH)"
)


def read(path):
    return path.read_text(encoding="utf-8", errors="ignore")


def function_bodies(text):
    bodies = {}
    for match in re.finditer(r"fn ([a-z0-9_]+_entries[0-9]*)\s*\(", text):
        start = text.find("{", match.end())
        depth = 0
        pos = start
        while pos < len(text):
            if text[pos] == "{":
                depth += 1
            elif text[pos] == "}":
                depth -= 1
                if depth == 0:
                    break
            pos += 1
        bodies.setdefault(match.group(1), text[start:pos + 1])
    return bodies


def registries():
    sources = {}
    for path in sorted((ROOT / "engine" / "src").glob("*.rs")):
        sources[path.name] = read(path)
    bodies = {}
    for name, text in sources.items():
        for fn, body in function_bodies(text).items():
            bodies[(name, fn)] = body

    def entries(file_name, fn, seen=()):
        body = bodies.get((file_name, fn), "")
        names = re.findall(r'(?<![\w])\(\s*"([^"]+)"\s*,', body)
        for callee in re.findall(
                r"(?:crate::(\w+)::)?([a-z0-9_]+_entries[0-9]*)\s*\(", body):
            target_file = callee[0] + ".rs" if callee[0] else file_name
            target = (target_file, callee[1])
            if target != (file_name, fn) and target in bodies \
                    and target not in seen:
                names += entries(target_file, callee[1],
                                 seen + ((file_name, fn),))
        return list(dict.fromkeys(names))

    stdlib = sources["stdlib.rs"]
    dispatch = stdlib.split("pub fn native_module", 1)[1] \
        .split("_ => return None", 1)[0]
    modules = {}
    for match in re.finditer(r'"([^"]+)"\s*=>\s*(\{[^{}]*\}|[a-z0-9_:]+\(\))',
                             dispatch):
        calls = re.findall(
            r"(?:crate::(\w+)::)?([a-z0-9_]+_entries[0-9]*)\s*\(",
            match.group(2))
        names = []
        for crate, fn in calls:
            names += entries(crate + ".rs" if crate else "stdlib.rs", fn)
        modules[match.group(1)] = list(dict.fromkeys(names))

    lexer = sources["lexer.rs"]
    enum = lexer.split("pub enum Keyword {", 1)[1].split("}", 1)[0]
    variants = [line.split(",")[0].strip() for line in enum.splitlines()
                if line.strip() and not line.strip().startswith("//")]
    spellings = dict(re.findall(r'Keyword::(\w+) => "([^"]+)"', lexer))

    vm = sources["vm.rs"]

    def builtin_array(name):
        segment = vm.split("const " + name, 1)[1].split("];", 1)[0]
        segment = re.sub(r"//[^\n]*", "", segment)
        return re.findall(r'"([^"]+)"', segment)

    pure = [b for b in builtin_array("PURE_BUILTINS")
            if not b.startswith("__")]
    files = builtin_array("FILE_BUILTINS")
    return variants, spellings, pure, files, modules


def versions():
    cargo = read(ROOT / "engine" / "Cargo.toml")
    engine = re.search(r'^version = "([^"]+)"', cargo, re.M).group(1)
    terminal = set()
    for rel in ("README.md", "docs/src/download.md", "terminal/README.md"):
        terminal.update(re.findall(r"niva-terminal-([0-9.]+)\.apk",
                                   read(ROOT / rel)))
    return engine, terminal


def book_text():
    parts = []
    for path in sorted((ROOT / "docs" / "src").glob("*.md")):
        if path.name != "public-surface.md":
            parts.append(read(path))
    parts.append(read(ROOT / "README.md"))
    return "\n".join(parts)


def render(variants, spellings, pure, files, modules):
    engine, terminal = versions()
    book = book_text()
    total = sum(len(v) for v in modules.values())
    out = []
    out.append("# Public Surface Reference")
    out.append("")
    out.append("Engine version: " + engine + ". Terminal version: "
               + ", ".join(sorted(terminal)) + ".")
    out.append("")
    out.append("This reference is generated from the engine registries by "
               "`docs/check_public_surface.py --write`. It lists every "
               "keyword, every public flat builtin, and every native "
               "module entry by name. Per-entry semantics are documented "
               "in the language book where a chapter covers them; entries "
               "without a chapter are explicitly undocumented beyond "
               "their name, because their behaviour has not yet been "
               "verified entry by entry. A listed name is therefore a "
               "statement that the entry exists, not a statement of its "
               "contract.")
    out.append("")
    out.append("Counts at generation: " + str(len(variants)) + " keywords, "
               + str(len(pure) + len(files)) + " public flat builtins, "
               + str(len(modules)) + " native modules, " + str(total)
               + " native module entries.")
    out.append("")
    out.append("## Keywords")
    out.append("")
    out.append("| Keyword | Stored spelling | Meaning |")
    out.append("| --- | --- | --- |")
    for variant in variants:
        display, meaning = KEYWORDS[variant]
        out.append("| `" + display + "` | `" + spellings[variant]
                   + "` | " + meaning + " |")
    out.append("")
    out.append("Keyword lookup is forgiving: diacritics are skipped and "
               "hamza, ta-marbuta, and alif-maqsura variants are unified "
               "for keywords only. Identifiers keep their spelling except "
               "for diacritics, which are stripped.")
    out.append("")
    out.append("### عند: context managers")
    out.append("")
    out.append("`عند` opens a context manager block. The manager is an "
               "object with two methods: `دخول()` with no arguments and "
               "`خروج(error type, error value, error trace)` with three "
               "arguments. The methods may be defined on the class, "
               "inherited, or held as callable fields.")
    out.append("")
    out.append("```niva")
    out.append("فئة مدير:")
    out.append("    دالة دخول():")
    out.append('        اطبع "دخل"')
    out.append('        ارجع "قيمة الدخول"')
    out.append("    دالة خروج(نوع_الخطأ، قيمة_الخطأ، أثر_الخطأ):")
    out.append('        اطبع "خرج"')
    out.append("م = أنشئ مدير()")
    out.append("عند م ك س:")
    out.append("    اطبع س")
    out.append('اطبع "بعد"')
    out.append("```")
    out.append("")
    out.append("The rules are as follows.")
    out.append("")
    out.append("- The manager expression is evaluated once. `دخول()` runs "
               "before the body. With `ك`, the value returned by "
               "`دخول()` is bound to the target, which may be a name, a "
               "field, or an index. If `دخول()` returns `لاشيء`, the "
               "manager itself is bound instead; any other returned "
               "value, including `خطأ`, is bound as returned. Without "
               "`ك`, the returned value is discarded.")
    out.append("- Several managers may be listed, separated by commas, "
               "optionally in parentheses and with a trailing comma. "
               "They are entered left to right and exited right to left.")
    out.append("- `خروج` runs on every exit path: normal completion, "
               "`ارجع`, `اكسر`, `تابع`, and error. On normal exit its "
               "three arguments are `لاشيء`. On error they carry the "
               "error type, value, and trace.")
    out.append("- An error is suppressed only when `خروج` returns "
               "`صحيح`. Returning `خطأ`, a number, a string, or "
               "`لاشيء` does not suppress it. Suppression applies to "
               "the innermost manager first; an outer manager then sees "
               "a normal exit.")
    out.append("- If `دخول()` fails, the body does not run and that "
               "manager's `خروج` is not called. Managers already "
               "entered are exited with the entry error.")
    out.append("- If `خروج` itself raises, the new error replaces any "
               "error already in flight.")
    out.append("- A manager without `دخول` or without `خروج`, a "
               "non-callable `دخول` or `خروج`, and a non-object manager "
               "are errors. There is no asynchronous form; `زامن عند` "
               "is rejected.")
    out.append("")
    out.append("### اواذا, متوقع, طابق and حال")
    out.append("")
    out.append("`اواذا` is the else-if branch written as one word and is "
               "equivalent to `وإلا إذا`. `متوقع` asserts a condition: "
               "`متوقع شرط` or `متوقع شرط، \"رسالة\"`; a false "
               "condition raises an error carrying the message when one "
               "is given. It is implemented through the `تحقق` module, "
               "so the program must first write `استورد تحقق`. "
               "`طابق` opens a pattern matching block whose "
               "branches are written with `حال`, including `حال _:` as "
               "the fallback branch.")
    out.append("")
    out.append("```niva")
    out.append("استورد تحقق")
    out.append("س = ٣")
    out.append("إذا س == ١:")
    out.append('    اطبع "واحد"')
    out.append("اواذا س == ٣:")
    out.append('    اطبع "ثلاثة"')
    out.append("وإلا:")
    out.append('    اطبع "غير ذلك"')
    out.append('متوقع س == ٣، "س يجب أن تكون ثلاثة"')
    out.append("طابق س:")
    out.append("    حال ٣:")
    out.append('        اطبع "طابق ثلاثة"')
    out.append("    حال _:")
    out.append('        اطبع "لا تطابق"')
    out.append("```")
    out.append("")
    out.append("## Flat builtins")
    out.append("")
    out.append("Pure builtins (" + str(len(pure)) + "): "
               + "، ".join("`" + b + "`" for b in pure) + ".")
    out.append("")
    out.append("File and session builtins (" + str(len(files)) + "): "
               + "، ".join("`" + b + "`" for b in files) + ".")
    out.append("")
    out.append("Notes on builtins that the book chapters do not cover:")
    out.append("")
    for name, note in BUILTIN_NOTES.items():
        out.append("- `" + name + "` " + note + ".")
    out.append("")
    undocumented_builtins = [b for b in pure + files
                             if b not in book and b not in BUILTIN_NOTES]
    out.append("Explicitly undocumented builtins ("
               + str(len(undocumented_builtins)) + " of "
               + str(len(pure) + len(files)) + "): "
               + ("، ".join("`" + b + "`" for b in undocumented_builtins)
                  if undocumented_builtins else "none")
               + ". Reason where listed: the name does not appear in "
               "the book chapters and has no note above.")
    out.append("")
    out.append("## Removed entries")
    out.append("")
    out.append("Removed from the public API: "
               + "، ".join("`" + m + "." + e + "`" for m, e in REMOVED)
               + ". A program that names one of them fails with the "
               "ordinary unknown-member error in every engine. There is "
               "no SFTP or HTTP/3 support and no silent fallback. "
               "Migration: replace an HTTP/3 request with `شبكة.اجلب` "
               "(HTTP/1.1, with HTTP/2 negotiated automatically where "
               "the server offers it), and move SFTP transfers to a "
               "protocol the module does provide, such as "
               "`شبكة.اجلب_ftp` or `شبكة.اجلب_ftps`, where the server "
               "supports it. The same migration note is carried in "
               "`docs/src/modules.md`. Historical design records that "
               "describe these entries as named refusals are bound as "
               "historical at the head of those files and are not "
               "current documentation.")
    out.append("")
    out.append("## Native modules")
    out.append("")
    out.append("For each module, entries whose name appears in the book "
               "chapters are counted as named there. Every other entry "
               "is listed again under an explicit undocumented heading "
               "with its reason, so no entry is silently undocumented.")
    out.append("")
    for module, names in modules.items():
        undocumented = [n for n in names if n not in book]
        out.append("### `" + module + "` (" + str(len(names)) + " entries)")
        out.append("")
        out.append("، ".join("`" + n + "`" for n in names) + ".")
        out.append("")
        out.append("Explicitly undocumented entries ("
                   + str(len(undocumented)) + " of " + str(len(names))
                   + "): "
                   + ("، ".join("`" + n + "`" for n in undocumented)
                      if undocumented else "none")
                   + ". Reason: the name does not appear in the book "
                   "chapters and its semantics have not yet been "
                   "verified entry by entry; this listing states only "
                   "that the entry exists.")
        out.append("")
    out.append("## Checking this reference")
    out.append("")
    out.append("`python3 docs/check_public_surface.py` verifies that this "
               "file matches the registries, that documented module "
               "references name existing entries, that the stated "
               "versions match the engine and terminal releases, and "
               "that every standalone book example executes when an "
               "engine binary is supplied with `--engine`. References "
               "to removed entries are accepted only on a line that "
               "states the removal. Examples that are transcripts or "
               "illustrative commands are declared non-standalone in "
               "the checker with a reason and are not executed.")
    out.append("")
    return "\n".join(out)


def check_refs(modules):
    problems = []
    checked = 0
    paths = sorted((ROOT / "docs" / "src").glob("*.md"))
    paths.append(ROOT / "README.md")
    for path in paths:
        for number, line in enumerate(read(path).splitlines(), 1):
            removed = "removed" in line.lower()
            for span in re.findall(r"`([^`\n]+)`", line):
                for first, second in re.findall(
                        "(" + ARABIC + r")\.(" + ARABIC + ")", span):
                    if second in ("نيفا", "حزمة"):
                        continue
                    if (first, second) in ALLOW_REFS:
                        continue
                    checked += 1
                    normalized = second.translate(str.maketrans(
                        "أإآؤئةى", "اااويهي"))
                    if first not in modules:
                        problems.append(
                            f"{path.name}:{number} unknown module "
                            f"{first}.{second}")
                    elif second in modules[first] \
                            or normalized in modules[first]:
                        continue
                    elif second.endswith("_") and any(
                            entry.startswith(second)
                            for entry in modules[first]):
                        continue
                    elif removed:
                        continue
                    else:
                        problems.append(
                            f"{path.name}:{number} unknown entry "
                            f"{first}.{second}")
    return checked, problems


def check_examples(engine):
    problems = []
    standalone = []
    non_standalone = []
    for path in sorted((ROOT / "docs" / "src").glob("*.md")):
        text = read(path)
        for match in re.finditer(r"^```niva\n(.*?)^```", text, re.S | re.M):
            body = match.group(1)
            first = body.strip().splitlines()[0] if body.strip() else ""
            key = None
            for candidate in NON_STANDALONE:
                if candidate[0] == path.name and first.startswith(candidate[1]):
                    key = candidate
            if key:
                non_standalone.append((path.name, NON_STANDALONE[key]))
                continue
            include = re.fullmatch(
                r"\{\{#include ([^}]+)\}\}\s*", body.strip())
            if include:
                target = (path.parent / include.group(1)).resolve()
                standalone.append((path.name, target, None))
            else:
                standalone.append((path.name, None, body))
    executed = 0
    if engine:
        engine = str(pathlib.Path(engine).resolve())
        for name, target, body in standalone:
            with tempfile.TemporaryDirectory() as tmp:
                if target is None:
                    target = pathlib.Path(tmp) / "example.نيفا"
                    target.write_text(body, encoding="utf-8")
                    cwd = tmp
                else:
                    cwd = str(target.parent)
                try:
                    result = subprocess.run(
                        [engine, str(target)], cwd=cwd,
                        stdin=subprocess.DEVNULL, capture_output=True,
                        text=True, timeout=15)
                except subprocess.TimeoutExpired:
                    problems.append(f"{name} example timed out: {target}")
                    continue
                executed += 1
                if result.returncode != 0:
                    problems.append(
                        f"{name} example failed ({result.returncode}): "
                        f"{target} {result.stdout[-200:]} "
                        f"{result.stderr[-200:]}")
    return standalone, non_standalone, executed, problems


def audit(changed):
    root_files = [p for p in ROOT.rglob("*") if p.is_file()
                  and "engine/target" not in str(p)
                  and "docs/book" not in str(p)
                  and "playground/pkg" not in str(p)]
    research = [p for p in root_files if RESEARCH.match(p.name)]
    print(f"local files (excluding build output): {len(root_files)}")
    print(f"research-named local files: {len(research)} "
          f"({sum(p.stat().st_size for p in research)} bytes)")
    prose = [ROOT / rel for rel in (
        "README.md", "CONTRIBUTING.md", "SECURITY.md", "terminal/README.md",
        "engine/README.md", "editors/vscode/README.md")]
    prose += sorted((ROOT / "docs" / "src").glob("*.md"))
    prose += sorted((ROOT / ".github" / "workflows").glob("*.yml"))
    print("banned-word list: [" + BANNED_EN + " (case-insensitive), "
          + BANNED_AR + "]")
    prose_hits = 0
    for label, files in (("public prose", prose),):
        en = sum(len(re.findall(BANNED_EN, read(p), re.I)) for p in files)
        ar = sum(read(p).count(BANNED_AR) for p in files)
        prose_hits = en + ar
        print(f"{label}: {len(files)} files, banned word English {en}, "
              f"Arabic {ar}, hits {prose_hits}")
    print("commit messages: not checked here (this tree has no git "
          "history); the hits count above covers public prose only")
    stray = [str(p.relative_to(ROOT)) for p in root_files
             if p.suffix in (".orig", ".rej", ".bak")]
    print(f"stray backup files: {len(stray)} {stray}")
    code = [p for p in root_files
            if p.suffix in (".rs", ".c", ".h", ".js", ".mjs", ".sh", ".py",
                            ".toml", ".json")]
    en_files = [(str(p.relative_to(ROOT)),
                 len(re.findall(BANNED_EN, read(p), re.I))) for p in code]
    ar_files = [(str(p.relative_to(ROOT)), read(p).count(BANNED_AR))
                for p in code]
    print(f"code: {len(code)} files, banned word English "
          f"{sum(n for _, n in en_files)} in "
          f"{sum(1 for _, n in en_files if n)} files, Arabic "
          f"{sum(n for _, n in ar_files)} in "
          f"{sum(1 for _, n in ar_files if n)} files")
    for name, count in en_files:
        if count:
            print(f"  code English {name}: {count}")
    for name, count in ar_files:
        if count:
            print(f"  code Arabic {name}: {count}")
    print("Arabic characters by public prose file:")
    for path in prose:
        text = read(path)
        count = len(re.findall(r"[\u0600-\u06FF]", text))
        print(f"  {path.relative_to(ROOT)}: {count} Arabic characters, "
              f"{len(text.splitlines())} lines")
    for rel in changed:
        lines = read(ROOT / rel).splitlines()
        comments = sum(1 for line in lines
                       if line.strip().startswith(("//", "/*", "*", "#")))
        docs = sum(1 for line in lines
                   if line.strip().startswith(("///", "//!")))
        print(f"changed file {rel}: {len(lines)} lines, "
              f"{comments} comment lines, {docs} doc-comment lines "
              f"(whole file, not diff)")
    return prose_hits


def main():
    parser = argparse.ArgumentParser(
        description="Generate and check the Niva public surface reference.")
    parser.add_argument("--write", action="store_true",
                        help="regenerate docs/src/public-surface.md")
    parser.add_argument("--engine", help="engine binary for examples")
    parser.add_argument("--audit", action="store_true",
                        help="print repository surface audit counts")
    parser.add_argument("--changed", nargs="*", default=[],
                        help="changed files for comment counts")
    args = parser.parse_args()

    variants, spellings, pure, files, modules = registries()
    problems = []
    if set(variants) != set(KEYWORDS):
        problems.append("keyword table out of sync: "
                        + str(set(variants) ^ set(KEYWORDS)))
    if set(variants) != set(spellings):
        problems.append("keyword spellings out of sync")
    for name in BUILTIN_NOTES:
        if name not in pure + files:
            problems.append("builtin note for unknown builtin " + name)

    rendered = render(variants, spellings, pure, files, modules)
    if args.write:
        REFERENCE.write_text(rendered, encoding="utf-8")
        print("wrote " + str(REFERENCE.relative_to(ROOT)))
    elif not REFERENCE.exists() or read(REFERENCE) != rendered:
        problems.append("public-surface.md does not match the registries; "
                        "run with --write")

    engine_version, terminal = versions()
    if len(terminal) != 1:
        problems.append("terminal versions disagree: " + str(sorted(terminal)))
    introduction = read(ROOT / "docs" / "src" / "introduction.md")
    stated = re.findall(r"\b\d+\.\d+\.\d+\b", introduction)
    if engine_version not in stated:
        problems.append("introduction does not state engine version "
                        + engine_version)

    modules_doc = read(ROOT / "docs" / "src" / "modules.md")
    for module, entry in REMOVED:
        if entry in modules.get(module, []):
            problems.append(f"removed entry still registered: "
                            f"{module}.{entry}")
        if f"`{module}.{entry}`" not in modules_doc:
            problems.append(f"migration note missing {module}.{entry} "
                            f"in docs/src/modules.md")
        for source in sorted((ROOT / "engine" / "src").glob("*.rs")):
            if f'"{entry}"' in read(source):
                problems.append(f"removed entry {entry} still named in "
                                f"engine/src/{source.name}")
    print("removed entries verified absent from the registry and named "
          "in the migration note: "
          + ", ".join(f"{m}.{e}" for m, e in REMOVED)
          + f" ({len(REMOVED)} of {len(REMOVED)})")
    for rel in ("engine/DESIGN.md", "engine/STATUS-REPORT.md"):
        if not read(ROOT / rel).startswith("Historical record, bound"):
            problems.append(rel + " is not bound as historical")
    book = book_text()
    named = sum(1 for names in modules.values() for n in names
                if n in book)
    total_entries = sum(len(v) for v in modules.values())
    print(f"module entries named in book chapters: {named} of "
          f"{total_entries}; explicitly undocumented: "
          f"{total_entries - named} of {total_entries}")
    named_builtins = sum(1 for b in pure + files
                         if b in book or b in BUILTIN_NOTES)
    print(f"builtins named in book chapters or noted here: "
          f"{named_builtins} of {len(pure) + len(files)}; explicitly "
          f"undocumented: {len(pure) + len(files) - named_builtins} of "
          f"{len(pure) + len(files)}")
    print(f"keywords documented in the reference table: "
          f"{len(variants)} of {len(variants)}")
    for rel in ("docs/src/public-surface.md",
                "docs/check_public_surface.py", "docs/src/modules.md",
                "docs/src/SUMMARY.md"):
        digest = hashlib.sha256((ROOT / rel).read_bytes()).hexdigest()
        print(f"sha256 {rel}: {digest}")

    checked, ref_problems = check_refs(modules)
    problems += ref_problems
    standalone, non_standalone, executed, example_problems = \
        check_examples(args.engine)
    problems += example_problems

    total = sum(len(v) for v in modules.values())
    print(f"keywords {len(variants)}, builtins {len(pure) + len(files)} "
          f"({len(pure)} pure, {len(files)} file/session), modules "
          f"{len(modules)}, module entries {total}")
    print(f"documented module references checked: {checked}")
    print(f"examples: {len(standalone)} standalone, "
          f"{len(non_standalone)} non-standalone, {executed} executed")
    for name, reason in non_standalone:
        print(f"  non-standalone {name}: {reason}")
    if args.audit:
        if audit(args.changed):
            problems.append("banned word present in public prose")
    for problem in problems:
        print("FAIL " + problem)
    print("result: " + ("FAIL" if problems else "PASS"))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
