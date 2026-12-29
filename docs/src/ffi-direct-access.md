# FFI and direct system access

This page states the admission rules for the two surfaces that reach
outside the language runtime by name: the foreign-call module `أجنبي`
and the direct-access declaration module `وصول`. It also inventories
every native module by the operating-system resource it can reach and
the gate or bound that applies. The native registry holds 71 modules;
that number answers how many module names the registry resolves, and
the table below covers all 71.

## Foreign calls: `أجنبي`

The module has 7 entries; that number answers how many names the
module exports.

- `أعلن(name, library, symbol, signature, permissions)` declares one
  foreign function. The library path resolves through the session file
  policy, so in restricted mode the library must live inside the
  program folder; trusted mode is the only way to name a library
  elsewhere. The symbol must be a plain C identifier. The signature is
  one of 4 supported shapes; that number answers how many calling
  shapes exist: `صحيح_بلا_معامل`, `صحيح_من_صحيح`,
  `صحيح_من_صحيحين`, and `عشري_من_عشري`. Pointer, text, and struct
  arguments are not supported and cannot be declared.
- `permissions` is a list drawn from 5 names; that number answers how
  many resource permissions exist: `ذاكرة` (memory), `ملف` (file),
  `شبكة` (network), `ساعة` (clock), and `عشوائية` (randomness).
  Unknown and duplicate permissions are rejected before any library
  is loaded. An empty list is the least-privilege form and is the
  correct declaration for a pure function.
- `ناد(name, ...)` calls a declared function. An undeclared name
  fails closed with an error naming the missing declaration; the
  failure is recorded in the audit log. Argument count and types are
  checked against the declared signature before the call.
- `أذونات_معلنة(name)` returns the exact declared permission list.
- `سجل_التدقيق()` returns the audit log: every declaration, call,
  refusal, and revocation, each with the declaration name, the symbol,
  and the declared permissions. The log holds at most 4096 entries;
  that number answers the audit capacity, and once it is full further
  declarations and calls are refused before they run, so no foreign
  call is ever unaudited. At most 256 declarations may exist at once;
  that number answers the declaration capacity.
- `ألغ_الإعلان(name)` revokes a declaration and unloads its library
  handle. A later call to the name fails closed again.
- `قائمة_الأذونات()` returns the 5 permission names.
- `حد_الحماية()` returns the non-protection boundary below, in the
  language surface itself.

Permissions are explicit and least-privilege, with no inheritance: a
declaration grants nothing to any other name, the caller's own
permissions add nothing to a declaration, and redeclaring an existing
name with wider permissions is refused until the old declaration is
revoked. Declarations are reset when a new program run starts through
the library entry points, so one program's declarations never
authorize the next program in the same process.

### Non-protection boundary

Declared permissions are an admission gate and an audit record. They
are not isolation. Foreign code runs inside the Niva process itself
with the process's full rights: loading a library runs its
initializers, and a called function may reach memory, files, the
network, the clock, and randomness regardless of what was declared,
and may terminate the process. Declare only a library that is trusted
completely. The audit log is held in process memory only; it is
measured, not expressive: it records what was declared and called,
and it is not a tamper-proof record and not a containment proof.

## Direct access: `وصول`

The 24 network-introspection entries of `شبكة` read operating-system
network state: interfaces, routes, neighbours, connections, listeners,
firewall rules, traffic counters, and live hosts. That number answers
how many introspection entries exist, and all 24 are listed by
`وصول.قائمة_الاستطلاع()`. Each one now requires two independent
conditions before it reads anything:

1. Its own declaration through `وصول.أعلن(name, ["شبكة"])`. The
   permission list must be exactly the network permission: wider,
   narrower, and empty declarations are refused. A declaration for
   one name grants nothing to any other name, and no permission is
   inherited from the caller or from another declaration.
2. The general network gate, opened only by the explicit network
   flag or console approval.

An undeclared entry fails closed even when the network gate is open,
and a declared entry still fails while the gate is closed. Every
declaration, call, refusal, and revocation is recorded in
`وصول.سجل_التدقيق()` by name and permission, under the same
4096-entry audit capacity and the same fail-closed rule when full.
`وصول.ألغ_الإعلان(name)` revokes one declaration.
`وصول.أسماء_معلنة()` lists current declarations.
`وصول.حد_الحماية()` returns the boundary: declaration is an
admission and audit gate per name, and it does not hide system state
from a declared name whose network gate is open.

## Inventory by resource

| Resource | Modules | Gate or bound |
| --- | --- | --- |
| Network | `شبكة`, `صفحات`, `بريد`, `محادثة`, `نقل_ملفات`, `وقت_شبكة`, socket operations of `غير_متزامن` | Network gate, closed by default; server operations need the separate server gate; the 24 introspection entries additionally need their own `وصول` declaration and are audited per call |
| File | `ملفات`, `بحث_ملفات`, `سرد`, `مزامنة`, `ضغط`, `أرشيف`, `بحث`, `تدفق`, `فرق`, `محدد`, `عرض`, `عارض`, `سطور`, file operations of `غير_متزامن` and `شبكة` | Session file policy: program folder by default, read-only downloads root when exposed, trusted mode only by explicit flag |
| Process | `عمليات`, `تواصل`, `صدفة`, `تنفيذ`, `مرر_أسماء`, service operations of `مراقبة` | Spawn policy bound to the program folder by default; no shell is invoked by the process module itself |
| Memory | `ذاكرة` | Handle-only blocks with per-block and total caps; no raw pointer is exposed |
| System state, read-only | `نظام`, `أمن`, state queries of `مراقبة` | Read-only queries only; no raw system call is executed and no capability is dropped |
| Device and terminal | `جهاز`, `طرفية` | Device actions go through the host dialog, whose cancel control is the gate; terminal operations are bounded to the session terminal |
| Clock | `وقت`, `تقويم`, `وقت_شبكة` | Clock reads are bounded queries; network time additionally needs the network gate |
| Randomness | `عشوائي`, random entries of `تشفير` | The general generator is not cryptographic; secure randomness is read fresh from the operating system with a per-call cap and refuses where unavailable |
| Foreign code | `أجنبي` | Per-name declaration with explicit permissions, fail-closed undeclared calls, audit by name and permission, no inheritance, explicit non-protection boundary above |
| Direct declaration | `وصول` | Per-name declaration for the 24 introspection entries, fail-closed, audited, no inheritance |
| Pure computation | `رياضيات`, `تشفير` apart from randomness, `نمط`, `جسون`, `اكسمل`, `يامال`, `قوالب`, `تحقق`, `مطابقة`, `جداول`, `مخططات`, `صور`, `وسائط`, `محاكاة`, `لغات`, `نص`, `أسس`, `وحدات`, `قاعدة_أسماء`, `كلمة_مرور`, `وهمي`, `ألوان`, `إيموجي`, `قوائم`, `علمي`, `تمويل`, `اكتواري`, `إحصاء`, `توزيعات`, `دوال`, `دقة`, `كسر`, `مركب`, `بت`, `معلب` | No operating-system resource beyond values already in the program; file-producing entries among them resolve paths through the session file policy |

## Known bounds of this inventory

- Per-name declaration and per-call audit apply to foreign calls and
  to the 24 introspection entries. The remaining direct modules are
  gated or bounded as tabled, but their individual calls are not
  audited by name and permission; that gap is stated, not hidden.
- The native C backend exports the same `أجنبي` and `وصول` modules.
  Its 24 introspection entries call the same declaration check before
  reading system state, including on the platform-refusal path. The
  closed-path parity case is no longer skipped for the native backend;
  execution proof still depends on the full native parity gate.
- Audit logs live in process memory. They answer what was declared,
  called, refused, and revoked during the run; they do not survive
  the process and are not tamper-proof.
