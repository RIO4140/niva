//! مولد كود C من AST — خلفية C الأصلية (مهمة 29، خطة §29،
//! DESIGN §39.5 ك-3). يعيد استخدام المحلل الدلالي نفسه
//! (لا محلل جديد): المدخل برنامج محلل، والمخرج مصدر C
//! كامل يترجمه cc النظام إلى ثنائي أصلي.
//!
//! الدلالة: سلسلة نطاقات ديناميكية مثل الآلة الافتراضية
//! (أقرب نطاق يربط الاسم، وإلا الأعمق)؛ والقوائم والقواميس
//! قيم تُنسخ عند التعيين؛ ودوال الوحدات تستنسخ نطاق
//! وحدتها جديدا كل استدعاء. كل الأخطاء عربية برسائل
//! المحرك نفسها (line/col من AST).

use crate::ast::{AssignTarget, BinOp, Expr, ExprKind, Stmt, StmtKind, UnOp};
use crate::error::{ErrorKind, RioError, RioResult};
use crate::lexer::tokenize;
use crate::packages;
use crate::parser::Parser;
use crate::semantic::SemanticAnalyzer;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

// ---------- أدوات نصية ----------

/// حرف C: نص عربي إلى حرفي C (ASCII فقط — كل بايت
/// غير ASCII يخرج \xNN، فالمصدر المولد آمن على أي cc).
/// هروب بايتات سلسلة نصية إلى حرفي C.
/// البايتات غير ASCII تُكتب هروبا ثمانيا بثلاثة أرقام
/// (`\NNN`) لا ست عشريا: هروب `\xNN` في C جشع —
/// إن تبعه رقم ست عشري ASCII (كـ«1» في «مثال18»)
/// ابتلعه وصار بايتا خاطئا (أثبتّه: `\xd9\x8418`
/// تعطي 0x18 لا 0x84 ثم «18»). الثماني بثلاثة
/// أرقام لا يتجاوزها أبدا، فالحرف التالي سليم دائما.
pub fn c_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\t' => out.push_str("\\t"),
            b'\r' => out.push_str("\\r"),
            0x20..=0x7E => out.push(b as char),
            _ => out.push_str(&format!("\\{:03o}", b)),
        }
    }
    out
}

fn c_str(s: &str) -> String {
    format!("\"{}\"", c_escape(s))
}

/// عدد f64 إلى حرفي C يعيد التحويل نفسه.
fn c_num(n: f64) -> String {
    if n == n.trunc() && n.abs() < 9.0e15 {
        format!("{}.0", n as i64)
    } else {
        format!("{:.17e}", n)
    }
}

// ---------- معلومات وحدة مولدة ----------

struct ModuleInfo {
    init_fn: String,
    loaded_flag: String,
    val_var: String,
    // فهرس ملف الوحدة في جدول nv_source_files
    // (اجتماع 33: أخطاؤها تسمّي ملفها كما في المفسر).
    file_idx: usize,
}

// ---------- سياق توليد ----------

#[derive(Clone)]
struct LoopCtx {
    head: String,
    end: String,
    // هدف «تابع»: في «بينما» هو الرأس (إعادة فحص
    // الشرط)، وفي «لكل»/«كرر» تسمية قبل الزيادة —
    // فالقفز إلى الرأس مباشرة يتخطى الزيادة ويعيد
    // العنصر نفسه إلى الأبد.
    cont: String,
}

#[derive(Clone)]
struct TryCtx {
    handler: String,
    finally_body: Option<Vec<Stmt>>,
    // المولدات (الاجتماع 101 §116): في دالة مولد
    // المعالج فتحة كومة (G->tries[k].h) وتسمية مسار
    // الخطأ (لإعادة التثبيت عند الاستئناف)؛ وفي
    // الدالة العادية كلاهما None.
    slot: Option<usize>,
    err_label: Option<String>,
    has_except: bool,
}

struct Ctx {
    scope_var: String,
    in_function: bool,
    // المولدات (الاجتماع 101 §116): الجسم دالة مولد
    // (آلة حالة) — يؤثر في emit_try والحلقات والخروج
    // والاستدعاءات الداخلية.
    in_generator: bool,
    func_end: String,
    loop_stack: Vec<LoopCtx>,
    try_stack: Vec<TryCtx>,
    // الوحدة الجاري توليدها (لتعليم دوال مستواها الأعلى).
    module_name: Option<String>,
    module_scope_var: Option<String>,
    // عمق تداخل الدوال (0 = المستوى الأعلى للوحدة/البرنامج).
    func_depth: usize,
    // فهرس ملف المصدر الجاري توليده في جدول
    // nv_source_files ([0] الملف الرئيسي) — يضبطه
    // الكود المولّد في nv_cur_file_idx عند كل جملة.
    file_idx: usize,
    // الدفعة الأخيرة DEF (البنود 77 و78): إعلانات
    // النطاق للدالة الجارية — (عام، نطاق)؛ فارغة
    // في المستوى الأعلى وداخل لامدا. تُملأ عند
    // إصدار FuncDef من جسمها، وتُورَّث في نسخ
    // Ctx الخاصة بـ finally في emit_try.
    global_names: HashSet<String>,
    nonlocal_names: HashSet<String>,
}

impl Ctx {
    fn top(scope_var: &str, func_end: &str) -> Self {
        Ctx {
            scope_var: scope_var.to_string(),
            in_function: false,
            in_generator: false,
            func_end: func_end.to_string(),
            loop_stack: Vec::new(),
            try_stack: Vec::new(),
            module_name: None,
            module_scope_var: None,
            func_depth: 0,
            file_idx: 0,
            global_names: HashSet::new(),
            nonlocal_names: HashSet::new(),
        }
    }
}

// ---------- المولدات (آلة حالة) ----------
// الاجتماع 101 §116: سياق دالة مولد واحدة — عدّادات
// الحالة (عدادات/حالات/معالجات) ونقاط الولد المسجلة
// (لإعادة التثبيت عند الاستئناف). يُدفع عند دخول دالة
// مولد ويُسحب عند خروجها (كدخول دالة متداخلة).
struct YieldPoint {
    state: usize,
    resume_label: String,
    // المحاولات المحيطة بنقطة الولد (من الخارج إلى
    // الداخل): فتحة المعالج + وجود ماعدا + تسمية مسار
    // الخطأ (للقفز إليها عند خطأ أثناء المقطع).
    tries: Vec<(usize, bool, String)>,
}

struct GenFnCtx {
    gen_name: String,
    next_state: usize,
    next_counter: usize,
    next_slot: usize,
    next_try: usize,
    max_live: usize,
    yield_points: Vec<YieldPoint>,
}

impl GenFnCtx {
    fn new(gen_name: String) -> Self {
        GenFnCtx {
            gen_name,
            next_state: 1,
            next_counter: 0,
            next_slot: 0,
            next_try: 0,
            max_live: 0,
            yield_points: Vec::new(),
        }
    }
    // الأعداد النهائية لـ nv_func_new: الحالات =
    // لقطات لكل + tmpsave (أقصى مؤقتات حية عند ولد).
    fn ncounters(&self) -> usize {
        self.next_counter
    }
    fn nslots(&self) -> usize {
        self.next_slot + self.max_live
    }
    fn ntmpsave(&self) -> usize {
        self.max_live
    }
    fn ntries(&self) -> usize {
        self.next_try
    }
}

// ---------- المولد ----------

pub struct Gen {
    funcs: String,
    next_func: usize,
    next_mod: usize,
    tmp: usize,
    live: Vec<String>,
    modules: HashMap<String, ModuleInfo>,
    import_stack: Vec<String>,
    program_dir: PathBuf,
    // ملفات المصدر بترتيب جدول nv_source_files الذي
    // يولَّد في الكود ([0] الملف الرئيسي ثم كل وحدة
    // مستوردة) — العرض بشرطة مائلة كما في المفسر.
    files: Vec<String>,
    // المولدات (الاجتماع 101 §116): مكدس سياقات دوال
    // المولدات الجاري توليدها، وعدّاد دوال آلة الحالة.
    gen_stack: Vec<GenFnCtx>,
    next_gen: usize,
}

impl Gen {
    pub fn new(program_dir: PathBuf, main_file: String) -> Self {
        Gen {
            funcs: String::new(),
            next_func: 0,
            next_mod: 0,
            tmp: 0,
            live: Vec::new(),
            modules: HashMap::new(),
            import_stack: Vec::new(),
            program_dir,
            files: vec![main_file],
            gen_stack: Vec::new(),
            next_gen: 0,
        }
    }

    fn fresh_func(&mut self) -> String {
        let id = self.next_func;
        self.next_func += 1;
        format!("nv_f{}", id)
    }

    // المولدات (الاجتماع 101 §116): اسم دالة آلة حالة
    // جديد (static int nv_gN(NvGen *G)).
    fn fresh_gen_func(&mut self) -> String {
        let id = self.next_gen;
        self.next_gen += 1;
        format!("nv_g{}", id)
    }

    fn fresh_label(&mut self, prefix: &str) -> String {
        let id = self.next_func;
        self.next_func += 1;
        format!("_{}{}", prefix, id)
    }

    // --- المتغيرات المؤقتة والجذور ---
    // كل نتيجة تعبير تعيش في متغير C محلي؛ والقيم الحية
    // تُجذَّر حول كل استدعاء قد يخصص (فيجمع القمامة).

    fn new_temp(&mut self) -> String {
        let id = self.tmp;
        self.tmp += 1;
        format!("_t{}", id)
    }

    /// جذّر كل القيم الحية الآن؛ يعيد عدد المدفوعات.
    fn root_live(&mut self, out: &mut String) -> usize {
        let n = self.live.len();
        for (i, t) in self.live.iter().enumerate() {
            out.push_str(&format!(
                "size_t _ri{}_{} = nv_root_push_idx(); *nv_root_slot(_ri{}_{}) = {};\n",
                self.tmp, i, self.tmp, i, t
            ));
        }
        self.tmp += 1;
        n
    }

    fn unroot(&mut self, out: &mut String, n: usize) {
        if n > 0 {
            out.push_str(&format!("nv_root_pop_n({});\n", n));
        }
    }

    /// قيّم تعبيرا إلى متغير مؤقت حي؛ يعيد اسمه.
    fn eval_into_temp(&mut self, e: &Expr, ctx: &mut Ctx, out: &mut String) -> String {
        let t = self.new_temp();
        let val = self.emit_expr(e, ctx, out);
        out.push_str(&format!("NvValue {} = {};\n", t, val));
        self.live.push(t.clone());
        t
    }

    /// حرر متغيرا مؤقتا (أزله من الحية).
    fn release(&mut self, t: &str) {
        if let Some(pos) = self.live.iter().position(|x| x == t) {
            self.live.remove(pos);
        }
    }

    /// حرر كل المؤقتات بعد نقطة (نهاية جملة).
    fn checkpoint_live(&self) -> usize {
        self.live.len()
    }

    fn restore_live(&mut self, n: usize) {
        self.live.truncate(n);
    }

    /// ادخل دالة C متداخلة: المؤقتات الحية في الخارج لا
    /// تنتمي إلى الدالة الجديدة (أسماؤها غير معلنة فيها).
    fn enter_nested_fn(&mut self) -> Vec<String> {
        std::mem::take(&mut self.live)
    }

    fn exit_nested_fn(&mut self, saved: Vec<String>) {
        self.live = saved;
    }

    // ---------- المولدات (آلة حالة) ----------
    // الاجتماع 101 §116: مساعدات تخفيض المولدات.

    /// هل يحوي تعبير استدعاء `ولد`/`ولد من` (بعد
    /// التفكيك) — للامدا (جسمها تعبير واحد). مرآة
    /// expr_has_yield في ast.rs (خاصة هناك)؛ ولا
    /// ينزل إلى لامدا متداخلة.
    fn expr_has_yield(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { callee, args, kwargs, .. } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if name == crate::ast::YIELD_CALL || name == crate::ast::YIELD_FROM_CALL {
                        return true;
                    }
                }
                self.expr_has_yield(callee)
                    || args.iter().any(|a| self.expr_has_yield(a))
                    || kwargs.iter().any(|(_, v)| self.expr_has_yield(v))
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr_has_yield(left) || self.expr_has_yield(right)
            }
            ExprKind::Unary { expr: inner, .. } => self.expr_has_yield(inner),
            ExprKind::AssignExpr { value, .. } => self.expr_has_yield(value),
            ExprKind::List(elems) => elems.iter().any(|el| self.expr_has_yield(el)),
            ExprKind::Dict(entries) => entries.iter().any(|(_, v)| self.expr_has_yield(v)),
            ExprKind::Index { target, index } => {
                self.expr_has_yield(target) || self.expr_has_yield(index)
            }
            ExprKind::Dot { target, .. } => self.expr_has_yield(target),
            ExprKind::Create { args, kwargs, .. } => {
                args.iter().any(|a| self.expr_has_yield(a))
                    || kwargs.iter().any(|(_, v)| self.expr_has_yield(v))
            }
            ExprKind::Lambda { .. } => false,
            ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Nil
            | ExprKind::Ident(_) => false,
        }
    }

    /// خصّص عدّاد حلقة (بينما/كرر/لكل) في دالة المولد.
    fn gen_alloc_counter(&mut self) -> usize {
        let g = self.gen_stack.last_mut().expect("gen_alloc_counter بلا سياق مولد");
        let c = g.next_counter;
        g.next_counter += 1;
        c
    }

    /// خصّص حالة قيمة (لقطة لكل) في دالة المولد.
    fn gen_alloc_slot(&mut self) -> usize {
        let g = self.gen_stack.last_mut().expect("gen_alloc_slot بلا سياق مولد");
        let s = g.next_slot;
        g.next_slot += 1;
        s
    }

    /// خصّص معالج حاول (فتحة كومة) في دالة المولد.
    fn gen_alloc_try(&mut self) -> usize {
        let g = self.gen_stack.last_mut().expect("gen_alloc_try بلا سياق مولد");
        let k = g.next_try;
        g.next_try += 1;
        k
    }

    /// سجّل نقطة ولد: خصّص رقم حالة وتسميتي الاستئناف
    /// والمتابعة، واحفظ المحاولات المحيطة (من
    /// ctx.try_stack)؛ وحدّث أقصى المؤقتات الحية.
    /// يعيد (رقم الحالة، تسمية الاستئناف، تسمية المتابعة).
    fn gen_alloc_yield(&mut self, ctx: &Ctx, live: &[String]) -> (usize, String, String) {
        let resume_label = self.fresh_label("gr");
        let cont_label = self.fresh_label("gl");
        let g = self.gen_stack.last_mut().expect("gen_alloc_yield بلا سياق مولد");
        let state = g.next_state;
        g.next_state += 1;
        if live.len() > g.max_live {
            g.max_live = live.len();
        }
        let tries: Vec<(usize, bool, String)> = ctx
            .try_stack
            .iter()
            .map(|tr| {
                (
                    tr.slot.expect("محاولة في مولد بلا فتحة"),
                    tr.has_except,
                    tr.err_label.clone().expect("محاولة في مولد بلا تسمية خطأ"),
                )
            })
            .collect();
        g.yield_points.push(YieldPoint { state, resume_label: resume_label.clone(), tries });
        (state, resume_label, cont_label)
    }

    /// ابنِ توزيع الاستئناف (switch على G->state) من
    /// نقاط الولد المسجلة: كل حالة تعيد تثبيت محاولاتها
    // (من الخارج إلى الداخل، setjmp جديد لكل) ثم تقفز
    // إلى تسمية استئنافها؛ وخطأ أثناء المقطع يقفز إلى
    // مسار خطأ المحاولة الأعمق.
    fn gen_dispatch(&self, gen: &GenFnCtx, start_label: &str) -> String {
        let mut s = String::new();
        s.push_str("switch (G->state) {\n");
        s.push_str(&format!("case 0: goto {};\n", start_label));
        for yp in &gen.yield_points {
            s.push_str(&format!("case {}: {{\n", yp.state));
            let mut closings: Vec<String> = Vec::new();
            for (slot, has_except, err_label) in &yp.tries {
                s.push_str(&format!("G->tries[{}].h.prev = nv_handlers;\n", slot));
                s.push_str(&format!(
                    "G->tries[{}].h.has_except = {};\n",
                    slot,
                    if *has_except { 1 } else { 0 }
                ));
                s.push_str(&format!("nv_handlers = &G->tries[{}].h;\n", slot));
                s.push_str(&format!("G->tries[{}].cp = nv_checkpoint();\n", slot));
                s.push_str(&format!("if (setjmp(G->tries[{}].h.jb) == 0) {{\n", slot));
                closings.push(format!("}} else {{\n goto {};\n}}\n", err_label));
            }
            s.push_str(&format!("goto {};\n", yp.resume_label));
            for c in closings.iter().rev() {
                s.push_str(c);
            }
            s.push_str("}\n");
        }
        s.push_str(&format!("default: goto {};\n}}\n", start_label));
        s
    }

    /// جمّع دالة آلة حالة كاملة: الترويسة + التوزيع +
    /// تسمية البداية + الجسم + السقوط (انتهاء بلاشيء).
    fn gen_assemble(&self, gen: &GenFnCtx, start_label: &str, gbody: &str) -> String {
        let mut f = String::new();
        f.push_str(&format!("static int {}(NvGen *G) {{\n", gen.gen_name));
        f.push_str("NvScope *frame = G->frame;\n");
        f.push_str("(void)frame;\n");
        f.push_str("NvHandler *gen_saved_handlers = nv_handlers;\n");
        f.push_str(&self.gen_dispatch(gen, start_label));
        f.push_str(&format!("{}:;\n", start_label));
        f.push_str(gbody);
        f.push_str("G->retval = nv_nil();\n");
        f.push_str("G->returned_explicit = 0;\n");
        f.push_str("nv_handlers = gen_saved_handlers;\n");
        f.push_str("return 1;\n}\n");
        f
    }

    /// حفظ المؤقتات الحية في tmpsave قبل الولد.
    fn gen_save_live(&self, live: &[String], out: &mut String) {
        for (j, t) in live.iter().enumerate() {
            out.push_str(&format!("G->slots[G->tmpsave_base + {}] = {};\n", j, t));
        }
    }

    /// استعادة المؤقتات الحية من tmpsave بعد الولد.
    fn gen_restore_live(&self, live: &[String], out: &mut String) {
        for (j, t) in live.iter().enumerate() {
            out.push_str(&format!("{} = G->slots[G->tmpsave_base + {}];\n", t, j));
        }
    }

    /// `ولد قيمة` في دالة مولد: قيّم القيمة، علّق (أعد 0)،
    /// واستأنف بعدها. يعيد مؤقتا يحمل لاشيء (قيمة
    /// الاستدعاء المهملة في جملة تعبير).
    fn emit_gen_yield(&mut self, value: &Expr, ctx: &mut Ctx, out: &mut String) -> String {
        let at = self.eval_into_temp(value, ctx, out);
        let live: Vec<String> = self.live.clone();
        let (state, resume_label, cont_label) = self.gen_alloc_yield(ctx, &live);
        self.gen_save_live(&live, out);
        out.push_str(&format!("G->yielded = {};\n", at));
        out.push_str(&format!("G->state = {};\n", state));
        out.push_str("nv_handlers = gen_saved_handlers;\n");
        out.push_str("return 0;\n");
        out.push_str(&format!("{}:;\n", resume_label));
        self.gen_restore_live(&live, out);
        // الإغلاق (الاجتماع 101 §116): استئناف أثناء
        // الإغلاق لا يكمل الجسم — يقفز إلى معالج
        // المحاولة الأعمق ليشغّل أخيرا ثم ينهي.
        out.push_str("if (G->closing) nv_gen_close_jump();\n");
        out.push_str(&format!("{}:;\n", cont_label));
        self.release(&at);
        let t = self.new_temp();
        out.push_str(&format!("NvValue {} = nv_nil();\n", t));
        self.live.push(t.clone());
        t
    }

    /// `ولد من مولد` في دالة مولد: فوّض إلى الفرعي؛ كل
    /// قيمة ينتجها الفرعي تخرج من الخارجي، وانتهاؤه
    /// يجعل قيمة التعبير قيمة إرجاع الفرعي. يعيد مؤقتا
    /// يحمل قيمة التعبير بعد اكتمال التفويض.
    fn emit_gen_yield_from(&mut self, sub: &Expr, e: &Expr, ctx: &mut Ctx, out: &mut String) -> String {
        let st = self.eval_into_temp(sub, ctx, out);
        let live: Vec<String> = self.live.clone();
        let (state, resume_label, loop_label) = self.gen_alloc_yield(ctx, &live);
        out.push_str(&format!("G->delegate = {};\n", st));
        out.push_str(&format!("goto {};\n", loop_label));
        out.push_str(&format!("{}:;\n", resume_label));
        self.gen_restore_live(&live, out);
        // الإغلاق: كما في ولد — لا يستأنف الفرعي
        // (أُغلق أولا) ولا يكمل؛ يقفز إلى أخيرا.
        out.push_str("if (G->closing) nv_gen_close_jump();\n");
        out.push_str(&format!("{}:;\n", loop_label));
        let dv = self.new_temp();
        let dst = format!("_dst{}", self.tmp);
        self.tmp += 1;
        out.push_str(&format!(
            "NvValue {};\nint {} = nv_gen_step_value(G->delegate, &{}, \"ولد من\", {}, {});\n",
            dv, dst, dv, e.line, e.col
        ));
        out.push_str(&format!("if ({} == 0) {{\n", dst));
        self.gen_save_live(&live, out);
        out.push_str(&format!("G->yielded = {};\n", dv));
        out.push_str(&format!("G->state = {};\n", state));
        out.push_str("nv_handlers = gen_saved_handlers;\n");
        out.push_str("return 0;\n");
        out.push_str("}\n");
        out.push_str("G->delegate = nv_nil();\n");
        self.release(&st);
        self.live.push(dv.clone());
        dv
    }

    // ---------- التعابير ----------
    // تعيد تعبير C (غالبا اسم متغير مؤقت حي).

    fn emit_expr(&mut self, e: &Expr, ctx: &mut Ctx, out: &mut String) -> String {
        match &e.kind {
            ExprKind::Number(n) => {
                let t = self.new_temp();
                out.push_str(&format!("NvValue {} = nv_num({});\n", t, c_num(*n)));
                self.live.push(t.clone());
                t
            }
            ExprKind::Str(s) => {
                let t = self.new_temp();
                let n = self.root_live(out);
                out.push_str(&format!(
                    "NvValue {} = nv_str_cstr({});\n",
                    t,
                    c_str(s)
                ));
                self.unroot(out, n);
                self.live.push(t.clone());
                t
            }
            ExprKind::Bool(b) => {
                let t = self.new_temp();
                out.push_str(&format!(
                    "NvValue {} = nv_bool({});\n",
                    t,
                    if *b { 1 } else { 0 }
                ));
                self.live.push(t.clone());
                t
            }
            ExprKind::Nil => {
                let t = self.new_temp();
                out.push_str(&format!("NvValue {} = nv_nil();\n", t));
                self.live.push(t.clone());
                t
            }
            ExprKind::Ident(name) => {
                let t = self.new_temp();
                let n = self.root_live(out);
                // الدفعة الأخيرة DEF (البنود 77 و78):
                // القراءة موجَّهة بإعلان النطاق.
                let lfn = format!("nv_lookup_or_error{}", self.scope_suffix(name, ctx));
                out.push_str(&format!(
                    "NvValue {} = {}({}, {}, {}, {});\n",
                    t,
                    lfn,
                    ctx.scope_var,
                    c_str(name),
                    e.line,
                    e.col
                ));
                self.unroot(out, n);
                // قراءة متغير تنسخ القوائم/القواميس (دلالة المحرك).
                // وt نفسها (نسخة جديدة في كومة) يجب أن تكون
                // حية أثناء النسخة الثانية، وإلا كنستها
                // الجامعة أثناء تخصيص القائمة الجديدة.
                let t2 = self.new_temp();
                self.live.push(t.clone());
                let n2 = self.root_live(out);
                out.push_str(&format!("NvValue {} = nv_clone_value({});\n", t2, t));
                self.unroot(out, n2);
                self.release(&t);
                self.live.push(t2.clone());
                // متغير غير معرف: القراءة المباشرة لاشيء هنا؛
                // والتحقق الحقيقي في موضع الاستخدام (المحلل
                // الدلالي يرفض غير المعرف ستاتيكيا أصلا، فهذا
                // المسار دفاعي فقط).
                t2
            }
            ExprKind::List(elems) => {
                let t = self.new_temp();
                let n = self.root_live(out);
                out.push_str(&format!("NvValue {} = nv_list_new();\n", t));
                self.unroot(out, n);
                self.live.push(t.clone());
                for el in elems {
                    let et = self.eval_into_temp(el, ctx, out);
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "nv_list_push_raw({}.u.list, {});\n",
                        t, et
                    ));
                    self.unroot(out, n);
                    self.release(&et);
                }
                t
            }
            ExprKind::Dict(entries) => {
                let t = self.new_temp();
                let n = self.root_live(out);
                out.push_str(&format!("NvValue {} = nv_dict_new();\n", t));
                self.unroot(out, n);
                self.live.push(t.clone());
                for (k, v) in entries {
                    let vt = self.eval_into_temp(v, ctx, out);
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "nv_dict_set_raw({}.u.dict, {}, {});\n",
                        t,
                        c_str(k),
                        vt
                    ));
                    self.unroot(out, n);
                    self.release(&vt);
                }
                t
            }
            ExprKind::Binary { left, op, right } => self.emit_binary(left, op, right, e, ctx, out),
            ExprKind::Unary { op, expr: inner } => {
                let it = self.eval_into_temp(inner, ctx, out);
                let t = self.new_temp();
                match op {
                    UnOp::Neg => {
                        out.push_str(&format!(
                            "NvValue {} = nv_neg({}, {}, {});\n",
                            t, it, e.line, e.col
                        ));
                    }
                    UnOp::Not => {
                        out.push_str(&format!(
                            "NvValue {} = nv_not({}, {}, {});\n",
                            t, it, e.line, e.col
                        ));
                    }
                }
                self.release(&it);
                self.live.push(t.clone());
                t
            }
            ExprKind::Call { callee, args, kwargs, type_args } => {
                self.emit_call(callee, args, kwargs, type_args, e, ctx, out)
            }
            // البند 73 (`:=` — الاجتماع 83 §98): مسار
            // الإصدار الواحد — يقيّم القيمة، يسنِدها
            // كإسناد عادي (`nv_scope_assign`: أقرب ربط،
            // أو تعريف محلي)، ثم ينتج القيمة نفسها في
            // المؤقت كنتيجة التعبير.
            ExprKind::AssignExpr { name, value } => {
                let vt = self.eval_into_temp(value, ctx, out);
                let n = self.root_live(out);
                // الدفعة الأخيرة DEF (البنود 77 و78):
                // يوجَّه الإسناد بإعلان النطاق.
                let afn = format!("nv_scope_assign{}", self.scope_suffix(name, ctx));
                out.push_str(&format!(
                    "{}({}, {}, {}, {}, {});\n",
                    afn,
                    ctx.scope_var,
                    c_str(name),
                    vt,
                    e.line,
                    e.col
                ));
                self.unroot(out, n);
                vt
            }
            ExprKind::Index { target, index } => {
                let tt = self.eval_into_temp(target, ctx, out);
                let it = self.eval_into_temp(index, ctx, out);
                let t = self.new_temp();
                let n = self.root_live(out);
                out.push_str(&format!(
                    "NvValue {} = nv_index({}, {}, {}, {}, {}, {});\n",
                    t, tt, it, e.line, e.col, index.line, index.col
                ));
                self.unroot(out, n);
                self.release(&tt);
                self.release(&it);
                self.live.push(t.clone());
                t
            }
            ExprKind::Dot { target, name } => {
                let tt = self.eval_into_temp(target, ctx, out);
                let t = self.new_temp();
                let n = self.root_live(out);
                out.push_str(&format!(
                    "NvValue {} = nv_dot({}, {}, {}, {});\n",
                    t,
                    tt,
                    c_str(name),
                    e.line,
                    e.col
                ));
                self.unroot(out, n);
                self.release(&tt);
                self.live.push(t.clone());
                t
            }
            ExprKind::Create { class, args, kwargs, type_args } => {
                let mut arg_tmps = Vec::new();
                for a in args {
                    arg_tmps.push(self.eval_into_temp(a, ctx, out));
                }
                // البنود 109–112: المفتاحيات بعد الموضعية.
                let (kw_tmps, kw_names_lit) = self.eval_kwargs(kwargs, ctx, out);
                let t = self.new_temp();
                let n = self.root_live(out);
                let kw_arr = self.emit_kw_array(&kw_tmps, out);
                // الدفعة الأخيرة DEF (البنود 77 و78):
                // إنشاء الكائن بالاسم موجَّه بإعلانه.
                let crfn = format!("nv_create_by_name{}", self.scope_suffix(class, ctx));
                // البنود 145–147: المخصَّص يحمّل قيمة
                // الفئة ثم يخصّصها ثم ينشئ منها.
                if !type_args.is_empty() {
                    let lfn = format!("nv_lookup_or_error{}", self.scope_suffix(class, ctx));
                    let ct = self.new_temp();
                    out.push_str(&format!(
                        "NvValue {} = {}({}, {}, {}, {});\n",
                        ct,
                        lfn,
                        ctx.scope_var,
                        c_str(class),
                        e.line,
                        e.col
                    ));
                    let st = self.new_temp();
                    out.push_str(&format!(
                        "NvValue {} = nv_specialize({}, {}, {}, {});\n",
                        st,
                        ct,
                        c_str(&type_args.join(",")),
                        e.line,
                        e.col
                    ));
                    self.release(&ct);
                    if arg_tmps.is_empty() && kwargs.is_empty() {
                        out.push_str(&format!(
                            "NvValue {} = nv_create({}, NULL, 0, {}, {});\n",
                            t, st, e.line, e.col
                        ));
                    } else if arg_tmps.is_empty() {
                        out.push_str(&format!(
                            "NvValue {} = nv_create_kw({}, NULL, 0, {}, {}, {}, {}, {});\n",
                            t, st, kw_names_lit, kw_arr, kwargs.len(), e.line, e.col
                        ));
                    } else {
                        out.push_str(&format!(
                            "NvValue _args{}[] = {{{}}};\n",
                            self.tmp,
                            arg_tmps.join(", ")
                        ));
                        self.tmp += 1;
                        if kwargs.is_empty() {
                            out.push_str(&format!(
                                "NvValue {} = nv_create({}, _args{}, {}, {}, {});\n",
                                t, st, self.tmp - 1, arg_tmps.len(), e.line, e.col
                            ));
                        } else {
                            out.push_str(&format!(
                                "NvValue {} = nv_create_kw({}, _args{}, {}, {}, {}, {}, {}, {});\n",
                                t, st, self.tmp - 1, arg_tmps.len(), kw_names_lit, kw_arr,
                                kwargs.len(), e.line, e.col
                            ));
                        }
                    }
                    self.release(&st);
                } else if arg_tmps.is_empty() && kwargs.is_empty() {
                    out.push_str(&format!(
                        "NvValue {} = {}({}, {}, NULL, 0, {}, {});\n",
                        t,
                        crfn,
                        ctx.scope_var,
                        c_str(class),
                        e.line,
                        e.col
                    ));
                } else if arg_tmps.is_empty() {
                    out.push_str(&format!(
                        "NvValue {} = {}_kw({}, {}, NULL, 0, {}, {}, {}, {}, {});\n",
                        t,
                        crfn,
                        ctx.scope_var,
                        c_str(class),
                        kw_names_lit,
                        kw_arr,
                        kwargs.len(),
                        e.line,
                        e.col
                    ));
                } else {
                    out.push_str(&format!(
                        "NvValue _args{}[] = {{{}}};\n",
                        self.tmp,
                        arg_tmps.join(", ")
                    ));
                    self.tmp += 1;
                    if kwargs.is_empty() {
                        out.push_str(&format!(
                            "NvValue {} = {}({}, {}, _args{}, {}, {}, {});\n",
                            t,
                            crfn,
                            ctx.scope_var,
                            c_str(class),
                            self.tmp - 1,
                            arg_tmps.len(),
                            e.line,
                            e.col
                        ));
                    } else {
                        out.push_str(&format!(
                            "NvValue {} = {}_kw({}, {}, _args{}, {}, {}, {}, {}, {}, {});\n",
                            t,
                            crfn,
                            ctx.scope_var,
                            c_str(class),
                            self.tmp - 1,
                            arg_tmps.len(),
                            kw_names_lit,
                            kw_arr,
                            kwargs.len(),
                            e.line,
                            e.col
                        ));
                    }
                }
                self.unroot(out, n);
                for a in arg_tmps {
                    self.release(&a);
                }
                for k in kw_tmps {
                    self.release(&k);
                }
                self.live.push(t.clone());
                t
            }
            ExprKind::Lambda { params, param_types, body } => {
                self.emit_lambda(params, param_types, body, e, ctx, out)
            }
        }
    }

    fn emit_binary(
        &mut self,
        left: &Expr,
        op: &BinOp,
        right: &Expr,
        e: &Expr,
        ctx: &mut Ctx,
        out: &mut String,
    ) -> String {
        // و/أو بدائرة قصر (رسائل المحرك الخاصة).
        if *op == BinOp::And || *op == BinOp::Or {
            let lt = self.eval_into_temp(left, ctx, out);
            let t = self.new_temp();
            let is_and = *op == BinOp::And;
            let word = if is_and { "و" } else { "أو" };
            // القيمة الافتراضية: و -> خطأ، أو -> صحيح.
            out.push_str(&format!(
                "NvValue {} = nv_bool({});\n",
                t,
                if is_and { 0 } else { 1 }
            ));
            self.live.push(t.clone());
            let cond = if is_and {
                format!("nv_check_bool_op({}, {}, {}, {})", lt, c_str(word), left.line, left.col)
            } else {
                format!("!nv_check_bool_op({}, {}, {}, {})", lt, c_str(word), left.line, left.col)
            };
            out.push_str(&format!("if ({}) {{\n", cond));
            let mark = self.checkpoint_live();
            let rt = self.eval_into_temp(right, ctx, out);
            out.push_str(&format!(
                "{} = nv_bool(nv_check_bool_op({}, {}, {}, {}));\n",
                t, rt, c_str(word), right.line, right.col
            ));
            self.restore_live(mark);
            out.push_str("}\n");
            self.release(&lt);
            return t;
        }
        let lt = self.eval_into_temp(left, ctx, out);
        let rt = self.eval_into_temp(right, ctx, out);
        let t = self.new_temp();
        let call = match op {
            BinOp::Add => format!("nv_add({}, {}, {}, {})", lt, rt, e.line, e.col),
            BinOp::Sub => format!("nv_sub({}, {}, {}, {})", lt, rt, e.line, e.col),
            BinOp::Mul => format!("nv_mul({}, {}, {}, {})", lt, rt, e.line, e.col),
            BinOp::Div => format!("nv_div({}, {}, {}, {})", lt, rt, e.line, e.col),
            BinOp::Mod => format!("nv_mod({}, {}, {}, {})", lt, rt, e.line, e.col),
            BinOp::Eq => format!("nv_bool(nv_eq({}, {}))", lt, rt),
            BinOp::NotEq => format!("nv_bool(!nv_eq({}, {}))", lt, rt),
            BinOp::Lt => format!("nv_bool(nv_lt({}, {}, {}, {}))", lt, rt, e.line, e.col),
            BinOp::Gt => format!("nv_bool(nv_gt({}, {}, {}, {}))", lt, rt, e.line, e.col),
            BinOp::LtEq => format!("nv_bool(nv_le({}, {}, {}, {}))", lt, rt, e.line, e.col),
            BinOp::GtEq => format!("nv_bool(nv_ge({}, {}, {}, {}))", lt, rt, e.line, e.col),
            BinOp::In => format!("nv_bool(nv_is_in({}, {}, {}, {}))", lt, rt, e.line, e.col),
            BinOp::NotIn => format!("nv_bool(!nv_is_in({}, {}, {}, {}))", lt, rt, e.line, e.col),
            BinOp::And | BinOp::Or => unreachable!(),
        };
        let needs_root = !matches!(op, BinOp::Eq | BinOp::NotEq | BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq | BinOp::In | BinOp::NotIn);
        if needs_root {
            let n = self.root_live(out);
            out.push_str(&format!("NvValue {} = {};\n", t, call));
            self.unroot(out, n);
        } else {
            out.push_str(&format!("NvValue {} = {};\n", t, call));
        }
        self.release(&lt);
        self.release(&rt);
        self.live.push(t.clone());
        t
    }

    fn emit_lambda(
        &mut self,
        params: &[String],
        param_types: &[Option<String>],
        body: &Expr,
        e: &Expr,
        ctx: &mut Ctx,
        out: &mut String,
    ) -> String {
        // المولدات (الاجتماع 101 §116): لامدا تحوي ولدا
        // مولد هي الأخرى (كما في المحلل الدلالي) — جسمها
        // آلة حالة؛ وإلا دالة عادية كما قبل.
        let is_gen = self.expr_has_yield(body);
        let (cfunc_arg, gen_args) = if is_gen {
            let genfname = self.fresh_gen_func();
            // جسم الدالة المجهولة: ارجع التعبير وحده.
            let mut gbody = String::new();
            gbody.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
            let mut fctx = Ctx::top("frame", "_end");
            fctx.in_function = true;
            fctx.in_generator = true;
            fctx.module_name = ctx.module_name.clone();
            fctx.module_scope_var = ctx.module_scope_var.clone();
            fctx.func_depth = ctx.func_depth + 1;
            fctx.file_idx = ctx.file_idx;
            self.gen_stack.push(GenFnCtx::new(genfname.clone()));
            let saved_live = self.enter_nested_fn();
            let vt = self.eval_into_temp(body, &mut fctx, &mut gbody);
            gbody.push_str(&format!("G->retval = {};\n", vt));
            gbody.push_str("G->returned_explicit = 1;\n");
            gbody.push_str("nv_handlers = gen_saved_handlers;\n");
            gbody.push_str("return 1;\n");
            self.exit_nested_fn(saved_live);
            let gen = self.gen_stack.pop().expect("سياق مولد مفقود");
            let start_label = self.fresh_label("gs");
            let fbody = self.gen_assemble(&gen, &start_label, &gbody);
            self.funcs.push_str(&fbody);
            (
                format!("(NvCFunc){}", genfname),
                format!(
                    "1, {}, {}, {}, {}, {}",
                    genfname,
                    gen.ncounters(),
                    gen.nslots(),
                    gen.ntmpsave(),
                    gen.ntries()
                ),
            )
        } else {
            let fname = self.fresh_func();
            // جسم الدالة المجهولة: ارجع التعبير وحده.
            let mut fbody = String::new();
            fbody.push_str(&format!(
                "static NvValue {}(NvScope *frame, NvValue *args, int nargs, int line, int col) {{\n",
                fname
            ));
            fbody.push_str("(void)args; (void)nargs; (void)line; (void)col;\n");
            fbody.push_str("NvValue _ret = nv_nil();\n");
            fbody.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
            let mut fctx = Ctx::top("frame", "_end");
            fctx.in_function = true;
            fctx.module_name = ctx.module_name.clone();
            fctx.module_scope_var = ctx.module_scope_var.clone();
            fctx.func_depth = ctx.func_depth + 1;
            fctx.file_idx = ctx.file_idx;
            let saved_live = self.enter_nested_fn();
            let vt = self.eval_into_temp(body, &mut fctx, &mut fbody);
            fbody.push_str(&format!("_ret = {};\n", vt));
            self.exit_nested_fn(saved_live);
            fbody.push_str("nv_flow = NV_FLOW_RETURN;\n");
            fbody.push_str("_end:;\nreturn _ret;\n}\n");
            self.funcs.push_str(&fbody);
            (fname, "0, NULL, 0, 0, 0, 0".to_string())
        };
        // قيمة الدالة (تلتقط النطاق الحالي).
        let t = self.new_temp();
        let n = self.root_live(out);
        let (pnames, ptypes) = self.param_tables(params, param_types);
        let (mod_arg, mod_scope) = self.func_module_args(ctx);
        out.push_str(&format!(
            "NvValue {} = nv_func_new({}, {}, {}, {}, {}, {}, {}, {}, {}, NULL, NULL, NULL, NULL, NULL, {});\n",
            t,
            c_str("مجهولة"),
            cfunc_arg,
            ctx.scope_var,
            mod_arg,
            mod_scope,
            pnames,
            ptypes,
            "NULL",
            params.len(),
            gen_args
        ));
        self.unroot(out, n);
        self.live.push(t.clone());
        let _ = e;
        t
    }

    /// جداول أسماء/أنواع المعاملات كحرفيات C (أو NULL).
    fn param_tables(&mut self, params: &[String], param_types: &[Option<String>]) -> (String, String) {
        if params.is_empty() {
            return ("NULL".to_string(), "NULL".to_string());
        }
        let names: Vec<String> = params.iter().map(|p| c_str(p)).collect();
        let types: Vec<String> = param_types
            .iter()
            .map(|t| match t {
                Some(s) => c_str(s),
                None => "NULL".to_string(),
            })
            .collect();
        let n_id = self.tmp;
        self.tmp += 1;
        let names_lit = format!(
            "(char *[]){{{}}}",
            names.join(", ")
        );
        let types_lit = format!(
            "(char *[]){{{}}}",
            types.join(", ")
        );
        let _ = n_id;
        (names_lit, types_lit)
    }

    /// البنود 145–147: جدول معاملات النوع كحرفية C
    /// (مدخلات `اسم[:حد][=افتراضي]` مفصولة بـ `؛`) أو
    /// NULL بلا معاملات نوع.
    fn type_params_table(&self, tps: &[crate::ast::TypeParam]) -> String {
        if tps.is_empty() {
            return "NULL".to_string();
        }
        c_str(
            &tps.iter()
                .map(|tp| tp.encode())
                .collect::<Vec<_>>()
                .join("؛"),
        )
    }

    /// البنود 109–112: جدول القيم الافتراضية
    /// كحرفيات C (أو NULL) + أعلامها — تُقيَّم
    /// الافتراضيات وقت التعريف في نطاق التعريف؛
    /// ويعيد أيضا مؤقتات القيم لتحريرها بعد البناء.
    fn defaults_tables(
        &mut self,
        params: &[String],
        defaults: &[Option<Expr>],
        ctx: &mut Ctx,
        out: &mut String,
    ) -> (String, String, Vec<String>) {
        let mut vals: Vec<String> = Vec::new();
        let mut flags: Vec<String> = Vec::new();
        let mut temps: Vec<String> = Vec::new();
        let mut any = false;
        for (i, _) in params.iter().enumerate() {
            match defaults.get(i).and_then(|d| d.as_ref()) {
                Some(e) => {
                    let dt = self.eval_into_temp(e, ctx, out);
                    vals.push(dt.clone());
                    flags.push("1".to_string());
                    temps.push(dt);
                    any = true;
                }
                None => {
                    vals.push("nv_nil()".to_string());
                    flags.push("0".to_string());
                }
            }
        }
        if !any {
            return ("NULL".to_string(), "NULL".to_string(), temps);
        }
        (
            format!("(NvValue[]){{{}}}", vals.join(", ")),
            format!("(int[]){{{}}}", flags.join(", ")),
            temps,
        )
    }

    /// وسائط الوحدة لدالة تُعرَّف الآن: (اسم الوحدة أو NULL،
    /// نطاق الوحدة أو NULL). تُعلَّم دوال المستوى الأعلى
    /// للوحدة فقط (سلسلة ملتقَطة طولها 1).
    fn func_module_args(&mut self, ctx: &Ctx) -> (String, String) {
        if ctx.func_depth == 0 {
            if let (Some(m), Some(s)) = (&ctx.module_name, &ctx.module_scope_var) {
                return (c_str(m), s.clone());
            }
        }
        ("NULL".to_string(), "NULL".to_string())
    }

    /// البنود 109–112: قيّم المفتاحيات وأعد
    /// (مؤقتات قيمها، حرفية أسمائها).
    fn eval_kwargs(
        &mut self,
        kwargs: &[(String, Expr)],
        ctx: &mut Ctx,
        out: &mut String,
    ) -> (Vec<String>, String) {
        let mut tmps = Vec::new();
        for (_, v) in kwargs {
            tmps.push(self.eval_into_temp(v, ctx, out));
        }
        let names = if kwargs.is_empty() {
            "NULL".to_string()
        } else {
            format!(
                "(const char *[]){{{}}}",
                kwargs.iter().map(|(k, _)| c_str(k)).collect::<Vec<_>>().join(", ")
            )
        };
        (tmps, names)
    }

    /// يصدر مصفوفة قيم المفتاحيات (أو NULL) ويعيد اسمها.
    fn emit_kw_array(&mut self, kw_tmps: &[String], out: &mut String) -> String {
        if kw_tmps.is_empty() {
            return "NULL".to_string();
        }
        let arr = format!("_kw{}", self.tmp);
        self.tmp += 1;
        out.push_str(&format!(
            "NvValue {}[] = {{{}}};\n",
            arr,
            kw_tmps.join(", ")
        ));
        arr
    }

    fn emit_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        kwargs: &[(String, Expr)],
        type_args: &[String],
        e: &Expr,
        ctx: &mut Ctx,
        out: &mut String,
    ) -> String {
        // المولدات (الاجتماع 101 §116): اعتراض
        // الاستدعاءات الداخلية في دالة مولد — تخفيض
        // آلة-حالة. `__مولد_تعبير` لا يُعترض (مدمج
        // حقيقي في وقت التشغيل ينشئ التعبير).
        if ctx.in_generator {
            if let ExprKind::Ident(name) = &callee.kind {
                if name == crate::ast::YIELD_CALL && args.len() == 1 && kwargs.is_empty() {
                    return self.emit_gen_yield(&args[0], ctx, out);
                }
                if name == crate::ast::YIELD_FROM_CALL && args.len() == 1 && kwargs.is_empty() {
                    return self.emit_gen_yield_from(&args[0], e, ctx, out);
                }
            }
        }
        // استدعاء باسم معرّف: النطاق أولا ثم المدمجة.
        // (بلا معاملات نوع — فالمخصَّص يسلك المسار
        // العام: تقييم المستدعى ثم nv_specialize).
        let plain_ident = type_args.is_empty() && matches!(&callee.kind, ExprKind::Ident(_));
        if plain_ident {
            let ExprKind::Ident(name) = &callee.kind else {
                unreachable!()
            };
            let mut arg_tmps = Vec::new();
            for a in args {
                arg_tmps.push(self.eval_into_temp(a, ctx, out));
            }
            // البنود 109–112: المفتاحيات بعد الموضعية.
            let (kw_tmps, kw_names_lit) = self.eval_kwargs(kwargs, ctx, out);
            let t = self.new_temp();
            let n = self.root_live(out);
            let kw_arr = self.emit_kw_array(&kw_tmps, out);
            if arg_tmps.is_empty() && kwargs.is_empty() {
                // الدفعة الأخيرة DEF (البنود 77 و78):
                // استدعاء الاسم موجَّه بإعلانه.
                let cfn = format!("nv_call_ident_at{}", self.scope_suffix(name, ctx));
                out.push_str(&format!(
                    "NvValue {} = {}({}, {}, NULL, 0, {}, {}, {}, {});\n",
                    t,
                    cfn,
                    ctx.scope_var,
                    c_str(name),
                    e.line,
                    e.col,
                    callee.line,
                    callee.col
                ));
            } else if arg_tmps.is_empty() {
                // البنود 109–112: مفتاحيات بلا موضعية.
                let cfn = format!("nv_call_ident_at{}_kw", self.scope_suffix(name, ctx));
                out.push_str(&format!(
                    "NvValue {} = {}({}, {}, NULL, 0, {}, {}, {}, {}, {}, {}, {});\n",
                    t,
                    cfn,
                    ctx.scope_var,
                    c_str(name),
                    kw_names_lit,
                    kw_arr,
                    kwargs.len(),
                    e.line,
                    e.col,
                    callee.line,
                    callee.col
                ));
            } else {
                let arr = format!("_args{}", self.tmp);
                self.tmp += 1;
                out.push_str(&format!(
                    "NvValue {}[] = {{{}}};\n",
                    arr,
                    arg_tmps.join(", ")
                ));
                let cfn = format!("nv_call_ident_at{}", self.scope_suffix(name, ctx));
                if kwargs.is_empty() {
                    out.push_str(&format!(
                        "NvValue {} = {}({}, {}, {}, {}, {}, {}, {}, {});\n",
                        t,
                        cfn,
                        ctx.scope_var,
                        c_str(name),
                        arr,
                        arg_tmps.len(),
                        e.line,
                        e.col,
                        callee.line,
                        callee.col
                    ));
                } else {
                    // البنود 109–112: مسار مفتاحي.
                    out.push_str(&format!(
                        "NvValue {} = {}_kw({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {});\n",
                        t,
                        cfn,
                        ctx.scope_var,
                        c_str(name),
                        arr,
                        arg_tmps.len(),
                        kw_names_lit,
                        kw_arr,
                        kwargs.len(),
                        e.line,
                        e.col,
                        callee.line,
                        callee.col
                    ));
                }
            }
            self.unroot(out, n);
            for a in arg_tmps {
                self.release(&a);
            }
            for k in kw_tmps {
                self.release(&k);
            }
            self.live.push(t.clone());
            return t;
        }
        // استدعاء بنقطة على نص/قائمة: طريقة مدمجة.
        if let ExprKind::Dot { target, name } = &callee.kind {
            let is_plain_var = matches!(target.kind, ExprKind::Ident(_));
            let target_name = match &target.kind {
                ExprKind::Ident(nm) => Some(nm.clone()),
                _ => None,
            };
            let is_mutating = name == "أضف" || name == "أزل";
            // هدف غير متغير عادٍ مع طريقة معدِّلة: الفحص
            // ستاتيكي (العدد معروف وقت البناء؛ والعـدد أولا
            // ثم فحص الهدف — كما في المفسر).
            if is_mutating && !is_plain_var {
                if name == "أضف" && args.len() != 1 {
                    out.push_str(&format!(
                        "nv_error_fmt(NV_ERR_RUNTIME, {}, {}, \"الطريقة أضف تتوقع 1 معاملات لكن أعطيت %d\", {});\n",
                        e.line, e.col, args.len()
                    ));
                } else if name == "أزل" && args.len() > 1 {
                    out.push_str(&format!(
                        "nv_error_fmt(NV_ERR_RUNTIME, {}, {}, \"الطريقة أزل تتوقع 0 أو 1 معاملات لكن أعطيت %d\", {});\n",
                        e.line, e.col, args.len()
                    ));
                } else {
                    out.push_str(&format!(
                        "nv_error(NV_ERR_RUNTIME, \"طريقة معدلة للقائمة (أضف/أزل) تحتاج متغيرا عاديا، لا نتيجة تعبير\", {}, {});\n",
                        e.line, e.col
                    ));
                }
                let t = self.new_temp();
                out.push_str(&format!("NvValue {} = nv_nil();\n", t));
                self.live.push(t.clone());
                return t;
            }
            let tt = self.eval_into_temp(target, ctx, out);
            let mut arg_tmps = Vec::new();
            for a in args {
                arg_tmps.push(self.eval_into_temp(a, ctx, out));
            }
            // البنود 109–112: المفتاحيات بعد الموضعية.
            let (kw_tmps, kw_names_lit) = self.eval_kwargs(kwargs, ctx, out);
            let t = self.new_temp();
            let n = self.root_live(out);
            let kw_arr = self.emit_kw_array(&kw_tmps, out);
            if arg_tmps.is_empty() && kwargs.is_empty() {
                out.push_str(&format!(
                    "NvValue {} = nv_call_dot_at({}, {}, NULL, 0, {}, {}, {}, {});\n",
                    t, tt, c_str(name), e.line, e.col, callee.line, callee.col
                ));
            } else if arg_tmps.is_empty() {
                out.push_str(&format!(
                    "NvValue {} = nv_call_dot_at_kw({}, {}, NULL, 0, {}, {}, {}, {}, {}, {}, {});\n",
                    t, tt, c_str(name), kw_names_lit, kw_arr, kwargs.len(), e.line, e.col, callee.line, callee.col
                ));
            } else {
                let arr = format!("_args{}", self.tmp);
                self.tmp += 1;
                out.push_str(&format!(
                    "NvValue {}[] = {{{}}};\n",
                    arr,
                    arg_tmps.join(", ")
                ));
                if kwargs.is_empty() {
                    out.push_str(&format!(
                        "NvValue {} = nv_call_dot_at({}, {}, {}, {}, {}, {}, {}, {});\n",
                        t,
                        tt,
                        c_str(name),
                        arr,
                        arg_tmps.len(),
                        e.line,
                        e.col,
                        callee.line,
                        callee.col
                    ));
                } else {
                    out.push_str(&format!(
                        "NvValue {} = nv_call_dot_at_kw({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {});\n",
                        t,
                        tt,
                        c_str(name),
                        arr,
                        arg_tmps.len(),
                        kw_names_lit,
                        kw_arr,
                        kwargs.len(),
                        e.line,
                        e.col,
                        callee.line,
                        callee.col
                    ));
                }
            }
            self.unroot(out, n);
            for a in arg_tmps {
                self.release(&a);
            }
            for k in kw_tmps {
                self.release(&k);
            }
            // الكتابة العائدة: طريقة معدِّلة على متغير عادٍ
            // تكتب القائمة (المعدَّلة في مكانها) إلى المتغير.
            if is_mutating {
                if let Some(vn) = target_name {
                    let n2 = self.root_live(out);
                    // الدفعة الأخيرة DEF (البنود 77 و78):
                    // الكتابة العائدة إسناد يوجَّه بالإعلان.
                    let afn = format!("nv_scope_assign{}", self.scope_suffix(&vn, ctx));
                    out.push_str(&format!(
                        "{}({}, {}, {}, {}, {});\n",
                        afn,
                        ctx.scope_var,
                        c_str(&vn),
                        tt,
                        e.line,
                        e.col
                    ));
                    self.unroot(out, n2);
                }
            }
            self.release(&tt);
            self.live.push(t.clone());
            return t;
        }
        // استدعاء عام: قيّم المستدعى ثم استدعه.
        // البنود 145–147: المخصَّص يُخصَّص أولا ثم
        // يسلك مسار القيمة العام نفسه.
        let ct = self.eval_into_temp(callee, ctx, out);
        let ct = if type_args.is_empty() {
            ct
        } else {
            let st = self.new_temp();
            out.push_str(&format!(
                "NvValue {} = nv_specialize({}, {}, {}, {});\n",
                st,
                ct,
                c_str(&type_args.join(",")),
                e.line,
                e.col
            ));
            self.release(&ct);
            st
        };
        let mut arg_tmps = Vec::new();
        for a in args {
            arg_tmps.push(self.eval_into_temp(a, ctx, out));
        }
        // البنود 109–112: المفتاحيات بعد الموضعية.
        let (kw_tmps, kw_names_lit) = self.eval_kwargs(kwargs, ctx, out);
        let t = self.new_temp();
        let n = self.root_live(out);
        let kw_arr = self.emit_kw_array(&kw_tmps, out);
        if arg_tmps.is_empty() && kwargs.is_empty() {
            out.push_str(&format!(
                "NvValue {} = nv_call_at({}, NULL, 0, {}, {}, {}, {});\n",
                t, ct, e.line, e.col, callee.line, callee.col
            ));
        } else if arg_tmps.is_empty() {
            out.push_str(&format!(
                "NvValue {} = nv_call_at_kw({}, NULL, 0, {}, {}, {}, {}, {}, {}, {});\n",
                t, ct, kw_names_lit, kw_arr, kwargs.len(), e.line, e.col, callee.line, callee.col
            ));
        } else {
            let arr = format!("_args{}", self.tmp);
            self.tmp += 1;
            out.push_str(&format!(
                "NvValue {}[] = {{{}}};\n",
                arr,
                arg_tmps.join(", ")
            ));
            if kwargs.is_empty() {
                out.push_str(&format!(
                    "NvValue {} = nv_call_at({}, {}, {}, {}, {}, {}, {});\n",
                    t,
                    ct,
                    arr,
                    arg_tmps.len(),
                    e.line,
                    e.col,
                    callee.line,
                    callee.col
                ));
            } else {
                out.push_str(&format!(
                    "NvValue {} = nv_call_at_kw({}, {}, {}, {}, {}, {}, {}, {}, {}, {});\n",
                    t,
                    ct,
                    arr,
                    arg_tmps.len(),
                    kw_names_lit,
                    kw_arr,
                    kwargs.len(),
                    e.line,
                    e.col,
                    callee.line,
                    callee.col
                ));
            }
        }
        self.unroot(out, n);
        for a in arg_tmps {
            self.release(&a);
        }
        for k in kw_tmps {
            self.release(&k);
        }
        self.release(&ct);
        self.live.push(t.clone());
        t
    }
}

impl Gen {
    // ---------- الجمل ----------

    fn emit_stmts(&mut self, stmts: &[Stmt], ctx: &mut Ctx, out: &mut String) -> RioResult<()> {
        for s in stmts {
            self.emit_stmt(s, ctx, out)?;
        }
        Ok(())
    }

    fn emit_stmt(&mut self, s: &Stmt, ctx: &mut Ctx, out: &mut String) -> RioResult<()> {
        let mark = self.checkpoint_live();
        // اجتماع 33: كل جملة تضبط ملف التنفيذ الجاري
        // قبل تنفيذها، فيسمّى الملف الصحيح عند أي خطأ
        // يقع فيها أو في دالة تستدعيها — حتى بعد التقاط
        // استثناء (الاستعادة تفوتها القفزة).
        out.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
        match &s.kind {
            StmtKind::ExprStmt { expr } => {
                let _ = self.eval_into_temp(expr, ctx, out);
            }
            StmtKind::Assign {
                target,
                value,
                annotation,
                append,
            } => {
                self.emit_assign(target, value, annotation, *append, s, ctx, out);
            }
            // الدفعة الأخيرة DEF (البنود 77 و78 و104):
            // إعلان النطاق بلا إصدار في ذاته — أثره في
            // مسار الإسناد (المرحلة ب)؛ وبيان الاسم
            // المستعار بلا إصدار (المرحلة هـ).
            StmtKind::GlobalDecl { .. } | StmtKind::NonlocalDecl { .. } | StmtKind::TypeAlias { .. } => {}
            StmtKind::Print { args } => {
                let mut arg_tmps = Vec::new();
                for a in args {
                    arg_tmps.push(self.eval_into_temp(a, ctx, out));
                }
                let n = self.root_live(out);
                if arg_tmps.is_empty() {
                    out.push_str("nv_print_args(NULL, 0);\n");
                } else {
                    let arr = format!("_args{}", self.tmp);
                    self.tmp += 1;
                    out.push_str(&format!(
                        "NvValue {}[] = {{{}}};\n",
                        arr,
                        arg_tmps.join(", ")
                    ));
                    out.push_str(&format!(
                        "nv_print_args({}, {});\n",
                        arr,
                        arg_tmps.len()
                    ));
                }
                self.unroot(out, n);
                for a in arg_tmps {
                    self.release(&a);
                }
            }
            StmtKind::Return { value } => {
                if let Some(v) = value {
                    let vt = self.eval_into_temp(v, ctx, out);
                    self.emit_exit(ctx, out, "NV_FLOW_RETURN", Some(&vt))?;
                } else {
                    self.emit_exit(ctx, out, "NV_FLOW_RETURN", None)?;
                }
            }
            StmtKind::Break => {
                self.emit_exit(ctx, out, "NV_FLOW_BREAK", None)?;
            }
            StmtKind::Continue => {
                self.emit_exit(ctx, out, "NV_FLOW_CONTINUE", None)?;
            }
            StmtKind::If {
                cond,
                then_body,
                elifs,
                else_body,
            } => {
                // سلسلة متداخلة: كل شرط يُقيَّم داخل كتلة else
                // الخاصة به، فلا يقع تقييم بين } وelse أبدا.
                let ct = self.eval_into_temp(cond, ctx, out);
                out.push_str(&format!(
                    "if (nv_check_bool({}, \"شرط إذا\", {}, {})) {{\n",
                    ct, cond.line, cond.col
                ));
                self.release(&ct);
                self.emit_stmts(then_body, ctx, out)?;
                out.push_str("} else {\n");
                for (ec, eb) in elifs {
                    let et = self.eval_into_temp(ec, ctx, out);
                    out.push_str(&format!(
                        "if (nv_check_bool({}, \"شرط وإلا إذا\", {}, {})) {{\n",
                        et, ec.line, ec.col
                    ));
                    self.release(&et);
                    self.emit_stmts(eb, ctx, out)?;
                    out.push_str("} else {\n");
                }
                if let Some(eb) = else_body {
                    self.emit_stmts(eb, ctx, out)?;
                }
                for _ in elifs {
                    out.push_str("}\n");
                }
                out.push_str("}\n");
            }
            StmtKind::While { cond, body } => {
                self.emit_while(cond, body, s, ctx, out)?;
            }
            StmtKind::For {
                var,
                iterable,
                body,
            } => {
                self.emit_for(var, iterable, body, s, ctx, out)?;
            }
            StmtKind::RepeatCount { count, body } => {
                self.emit_repeat(count, body, s, ctx, out)?;
            }
            StmtKind::RepeatWhile { cond, body } => {
                self.emit_while(cond, body, s, ctx, out)?;
            }
            StmtKind::Pass => {}
            // البند 8 — الزخارف: إصدار التعريف أولا، ثم لكل
            // زخرفة من الأسفل إلى الأعلى: استدعاء الزخرفة
            // بالمعرف، وإعادة ربط الاسم بنتيجته في النطاق.
            StmtKind::Decorated { decorators, def } => {
                self.emit_stmt(def, ctx, out)?;
                let name = match &def.kind {
                    StmtKind::FuncDef { name, .. } | StmtKind::ClassDef { name, .. } => {
                        name.clone()
                    }
                    _ => {
                        return Err(RioError::parse(
                            "الزخرفة يجب أن تسبق تعريف دالة أو فئة",
                            s.line,
                            s.col,
                        ));
                    }
                };
                for dec in decorators.iter().rev() {
                    let call = Expr::new(
                        ExprKind::Call {
                            callee: Box::new(dec.clone()),
                            args: vec![Expr::new(
                                ExprKind::Ident(name.clone()),
                                def.line,
                                def.col,
                            )],
                kwargs: Vec::new(),
                type_args: Vec::new(),
            },
                        dec.line,
                        dec.col,
                    );
                    let t = self.eval_into_temp(&call, ctx, out);
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "nv_scope_define({}, {}, {});\n",
                        ctx.scope_var,
                        c_str(&name),
                        t
                    ));
                    self.unroot(out, n);
                    self.release(&t);
                }
            }
            StmtKind::FuncDef {
                name,
                params,
                param_types,
                return_type,
                defaults,
                vararg,
                kwarg,
                body,
                type_params,
            } => {
                let (dvals, dflags, dtemps) = self.defaults_tables(params, defaults, ctx, out);
                // المولدات (الاجتماع 101 §116): دالة تحوي
                // ولدا مولد — جسمها آلة حالة (static int
                // gen_N(NvGen *G))، وcfunc تحمل مؤشرها.
                let is_gen = crate::ast::body_has_yield(body);
                let (cfunc_arg, gen_args) = if is_gen {
                    let genfname = self.fresh_gen_func();
                    let mut gbody = String::new();
                    gbody.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
                    let mut fctx = Ctx::top("frame", "_end");
                    fctx.in_function = true;
                    fctx.in_generator = true;
                    fctx.module_name = ctx.module_name.clone();
                    fctx.module_scope_var = ctx.module_scope_var.clone();
                    fctx.func_depth = ctx.func_depth + 1;
                    fctx.file_idx = ctx.file_idx;
                    // الدفعة الأخيرة DEF (البنود 77 و78):
                    // إعلانات النطاق من الجسم كله.
                    let (f_global, f_nonlocal) = crate::ast::collect_scope_decls(body);
                    fctx.global_names = f_global.into_iter().collect();
                    fctx.nonlocal_names = f_nonlocal.into_iter().collect();
                    self.gen_stack.push(GenFnCtx::new(genfname.clone()));
                    let saved_live = self.enter_nested_fn();
                    self.emit_stmts(body, &mut fctx, &mut gbody)?;
                    self.exit_nested_fn(saved_live);
                    let gen = self.gen_stack.pop().expect("سياق مولد مفقود");
                    let start_label = self.fresh_label("gs");
                    let fbody = self.gen_assemble(&gen, &start_label, &gbody);
                    self.funcs.push_str(&fbody);
                    (
                        format!("(NvCFunc){}", genfname),
                        format!(
                            "1, {}, {}, {}, {}, {}",
                            genfname,
                            gen.ncounters(),
                            gen.nslots(),
                            gen.ntmpsave(),
                            gen.ntries()
                        ),
                    )
                } else {
                    let fname = self.fresh_func();
                    let mut fbody = String::new();
                    fbody.push_str(&format!(
                        "static NvValue {}(NvScope *frame, NvValue *args, int nargs, int line, int col) {{\n",
                        fname
                    ));
                    fbody.push_str("(void)args; (void)nargs; (void)line; (void)col;\n");
                    fbody.push_str("NvValue _ret = nv_nil();\n");
                    fbody.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
                    let mut fctx = Ctx::top("frame", "_end");
                    fctx.in_function = true;
                    fctx.module_name = ctx.module_name.clone();
                    fctx.module_scope_var = ctx.module_scope_var.clone();
                    fctx.func_depth = ctx.func_depth + 1;
                    fctx.file_idx = ctx.file_idx;
                    // الدفعة الأخيرة DEF (البنود 77 و78):
                    // إعلانات النطاق من الجسم كله.
                    let (f_global, f_nonlocal) = crate::ast::collect_scope_decls(body);
                    fctx.global_names = f_global.into_iter().collect();
                    fctx.nonlocal_names = f_nonlocal.into_iter().collect();
                    let saved_live = self.enter_nested_fn();
                    self.emit_stmts(body, &mut fctx, &mut fbody)?;
                    self.exit_nested_fn(saved_live);
                    fbody.push_str("_end:;\nreturn _ret;\n}\n");
                    self.funcs.push_str(&fbody);
                    (fname, "0, NULL, 0, 0, 0, 0".to_string())
                };
                let t = self.new_temp();
                let n = self.root_live(out);
                let (pnames, ptypes) = self.param_tables(params, param_types);
                let (mod_arg, mod_scope) = self.func_module_args(ctx);
                let varg = vararg.as_deref().map(c_str).unwrap_or_else(|| "NULL".to_string());
                let kwarg_lit = kwarg.as_deref().map(c_str).unwrap_or_else(|| "NULL".to_string());
                out.push_str(&format!(
                    "NvValue {} = nv_func_new({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {});\n",
                    t,
                    c_str(name),
                    cfunc_arg,
                    ctx.scope_var,
                    mod_arg,
                    mod_scope,
                    pnames,
                    ptypes,
                    return_type.as_deref().map(c_str).unwrap_or_else(|| "NULL".to_string()),
                    params.len(),
                    dvals,
                    dflags,
                    varg,
                    kwarg_lit,
                    self.type_params_table(type_params),
                    gen_args
                ));
                self.unroot(out, n);
                for dt in dtemps {
                    self.release(&dt);
                }
                let n2 = self.root_live(out);
                // الدفعة 4 — المتغيرات (اجتماع 58 §73):
                // إعادة تعريف اسم مجمد مرفوضة.
                out.push_str(&format!(
                    "nv_check_not_frozen({}, {}, {});\n",
                    c_str(name),
                    s.line,
                    s.col
                ));
                out.push_str(&format!(
                    "nv_scope_define({}, {}, {});\n",
                    ctx.scope_var,
                    c_str(name),
                    t
                ));
                self.unroot(out, n2);
                self.release(&t);
            }
            StmtKind::ClassDef {
                name,
                base,
                interfaces,
                methods,
                type_params,
            } => {
                self.emit_class(name, base, interfaces, methods, type_params, s, ctx, out)?;
            }
            StmtKind::InterfaceDef { name, methods } => {
                let t = self.new_temp();
                let n = self.root_live(out);
                out.push_str(&format!(
                    "NvValue {} = nv_iface_new({});\n",
                    t,
                    c_str(name)
                ));
                self.unroot(out, n);
                self.live.push(t.clone());
                for (mname, marity) in methods {
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "nv_iface_add_method({}, {}, {});\n",
                        t,
                        c_str(mname),
                        marity
                    ));
                    self.unroot(out, n);
                }
                let n = self.root_live(out);
                out.push_str(&format!(
                    "nv_scope_define({}, {}, {});\n",
                    ctx.scope_var,
                    c_str(name),
                    t
                ));
                self.unroot(out, n);
                self.release(&t);
            }
            StmtKind::Import {
                module,
                alias,
                names,
            } => {
                self.emit_import(module, alias, names, s, ctx, out)?;
            }
            StmtKind::Export { .. } => {
                // لا أثر وقت التشغيل (الصادرات جُمعت مسبقا من
                // المستوى الأعلى — كما في المفسر).
            }
            StmtKind::Try {
                try_body,
                except_body,
                else_body,
                finally_body,
            } => {
                self.emit_try(try_body, except_body, else_body, finally_body, s, ctx, out)?;
            }
        }
        self.restore_live(mark);
        Ok(())
    }

    // ---------- الخروج (ارجع/اكسر/تابع): أخيرا ثم القفز ----------
    // يفرغ المعالجات والأخيرا من الأعمق للأقرب، ثم يضبط
    // التدفق ويقفز إلى تسمية نهاية الدالة/الحلقة.
    fn emit_exit(
        &mut self,
        ctx: &mut Ctx,
        out: &mut String,
        flow: &str,
        ret_temp: Option<&str>,
    ) -> RioResult<()> {
        // المولدات (الاجتماع 101 §116): ارجع في دالة
        // مولد — فرّغ أخيرا كما في العادي (المعالج
        // تعبير فتحة كومة هنا)، ثم اجعل قيمة الإرجاع
        // قيمة المولد عند الاستنفاد وأنهِ (أعد 1)؛ بلا
        // _ret ولا قفز إلى نهاية الدالة. اكسر/تابع كما
        // في العادي (قفز إلى تسميات الحلقة).
        if ctx.in_generator && flow == "NV_FLOW_RETURN" {
            let tries: Vec<TryCtx> = ctx.try_stack.clone();
            for tr in tries.iter().rev() {
                if let Some(fin) = &tr.finally_body {
                    let fmark = self.checkpoint_live();
                    let mut fctx = Ctx {
                        scope_var: ctx.scope_var.clone(),
                        in_function: ctx.in_function,
                        in_generator: ctx.in_generator,
                        func_end: ctx.func_end.clone(),
                        loop_stack: ctx.loop_stack.clone(),
                        try_stack: Vec::new(),
                        module_name: ctx.module_name.clone(),
                        module_scope_var: ctx.module_scope_var.clone(),
                        func_depth: ctx.func_depth,
                        file_idx: ctx.file_idx,
                        // الدفعة الأخيرة DEF: إعلانات الدالة
                        // الجارية تُورَّث في أخيرا.
                        global_names: ctx.global_names.clone(),
                        nonlocal_names: ctx.nonlocal_names.clone(),
                    };
                    self.emit_stmts(fin, &mut fctx, out)?;
                    self.restore_live(fmark);
                }
                out.push_str(&format!("nv_handlers = {}.prev;\n", tr.handler));
            }
            if let Some(vt) = ret_temp {
                out.push_str(&format!("G->retval = {};\n", vt));
                out.push_str("G->returned_explicit = 1;\n");
            } else {
                out.push_str("G->retval = nv_nil();\n");
                out.push_str("G->returned_explicit = 0;\n");
            }
            out.push_str("nv_handlers = gen_saved_handlers;\n");
            out.push_str("return 1;\n");
            return Ok(());
        }
        // احفظ قيمة الإرجاع (إن وجدت) في _ret أولا.
        if let Some(vt) = ret_temp {
            out.push_str(&format!("_ret = {};\n", vt));
        }
        // فرّغ المعالجات: لكل محاولة (من الأعمق) شغّل
        // أخيرا ثم أزل معالجها (الخروج العادي لا longjmp،
        // فالإزالة يدوية هنا).
        let tries: Vec<TryCtx> = ctx.try_stack.clone();
        for tr in tries.iter().rev() {
            if let Some(fin) = &tr.finally_body {
                let fmark = self.checkpoint_live();
                let mut fctx = Ctx {
                    scope_var: ctx.scope_var.clone(),
                    in_function: ctx.in_function,
                    in_generator: ctx.in_generator,
                    func_end: ctx.func_end.clone(),
                    loop_stack: ctx.loop_stack.clone(),
                    try_stack: Vec::new(),
                    module_name: ctx.module_name.clone(),
                    module_scope_var: ctx.module_scope_var.clone(),
                    func_depth: ctx.func_depth,
                    file_idx: ctx.file_idx,
                    // الدفعة الأخيرة DEF: إعلانات الدالة
                    // الجارية تُورَّث في أخيرا.
                    global_names: ctx.global_names.clone(),
                    nonlocal_names: ctx.nonlocal_names.clone(),
                };
                self.emit_stmts(fin, &mut fctx, out)?;
                self.restore_live(fmark);
            }
            out.push_str(&format!("nv_handlers = {}.prev;\n", tr.handler));
        }
        out.push_str(&format!("nv_flow = {};\n", flow));
        // قفز إلى نهاية الدالة (ارجع) أو نهاية/رأس الحلقة.
        match flow {
            "NV_FLOW_RETURN" => {
                out.push_str(&format!("goto {};\n", ctx.func_end));
            }
            "NV_FLOW_BREAK" => {
                let l = ctx.loop_stack.last().unwrap();
                out.push_str(&format!("goto {};\n", l.end));
            }
            "NV_FLOW_CONTINUE" => {
                let l = ctx.loop_stack.last().unwrap();
                out.push_str(&format!("goto {};\n", l.cont));
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    // ---------- الحلقات ----------

    fn emit_while(&mut self, cond: &Expr, body: &[Stmt], s: &Stmt, ctx: &mut Ctx, out: &mut String) -> RioResult<()> {
        let head = self.fresh_label("lh");
        let end = self.fresh_label("le");
        // المولدات (الاجتماع 101 §116): عدّاد التكرار
        // حالة (G->counters) لا متغير C محلي — فيبقى
        // عبر الولد؛ ويُصفَّر عند كل دخول إلى الحلقة.
        let iter_var = if ctx.in_generator {
            let c = self.gen_alloc_counter();
            out.push_str(&format!("G->counters[{}] = 0;\n", c));
            format!("G->counters[{}]", c)
        } else {
            out.push_str(&format!("long _iter{} = 0;\n", self.tmp));
            self.tmp += 1;
            format!("_iter{}", self.tmp - 1)
        };
        ctx.loop_stack.push(LoopCtx { head: head.clone(), end: end.clone(), cont: head.clone() });
        out.push_str(&format!("{}:;\n", head));
        // الشرط (في كل دورة).
        let ct = self.eval_into_temp(cond, ctx, out);
        out.push_str(&format!(
            "if (!nv_check_bool({}, \"شرط الحلقة\", {}, {})) goto {};\n",
            ct, cond.line, cond.col, end
        ));
        self.release(&ct);
        out.push_str(&format!(
            "if (++{} > 1000000) nv_error(NV_ERR_RUNTIME, \"تم تجاوز حد التكرار، هل الحلقة لا تنتهي؟\", {}, {});\n",
            iter_var, cond.line, cond.col
        ));
        self.emit_stmts(body, ctx, out)?;
        // تدفق عادٍ: ارجع إلى الرأس.
        out.push_str(&format!("goto {};\n", head));
        out.push_str(&format!("{}:;\n", end));
        ctx.loop_stack.pop();
        let _ = s;
        Ok(())
    }

    fn emit_for(&mut self, var: &str, iter: &Expr, body: &[Stmt], s: &Stmt, ctx: &mut Ctx, out: &mut String) -> RioResult<()> {
        let head = self.fresh_label("lh");
        let end = self.fresh_label("le");
        // المولدات (الاجتماع 101 §116): لكل فوق مولد
        // يظهر في أي دالة — وفي المستوى الأعلى أيضا
        // (مولدات-أساسية) — فالتوزيع مولد/لقطة في كل
        // الوضعين، والتخزين فقط يختلف: فتحة وعدّاد حالة
        // (G->slots/G->counters) في دالة مولد — فيبقيا
        // عبر الولد — ومحليا C في غيرها (لا ولد هناك).
        // فتحة واحدة تكفي: الفرعان متنافيان (المولد أو
        // اللقطة)، والوسم يميزهما.
        let is_gen = ctx.in_generator;
        let it = self.eval_into_temp(iter, ctx, out);
        let (slot, ctr) = if is_gen {
            let k = self.gen_alloc_slot();
            let c = self.gen_alloc_counter();
            (format!("G->slots[{}]", k), format!("G->counters[{}]", c))
        } else {
            let gs = format!("_gs{}", self.tmp);
            self.tmp += 1;
            let gi = format!("_gi{}", self.tmp);
            self.tmp += 1;
            out.push_str(&format!("NvValue {};\n", gs));
            out.push_str(&format!("size_t {} = 0;\n", gi));
            (gs, gi)
        };
        let n = self.root_live(out);
        out.push_str(&format!(
            "if ({}.tag == NV_GEN) {{ {} = {}; }} else {{ {} = nv_for_snapshot({}, {}, {}); }}\n",
            it, slot, it, slot, it, s.line, s.col
        ));
        self.unroot(out, n);
        self.release(&it);
        if is_gen {
            out.push_str(&format!("{} = 0;\n", ctr));
        } else {
            // الفتحة المحلية C تُجذَّر طوال جسم الحلقة
            // (كما كانت اللقطة قبل) — فيحفظها الجامع.
            self.live.push(slot.clone());
        }
        let cont = self.fresh_label("lc");
        ctx.loop_stack.push(LoopCtx { head: head.clone(), end: end.clone(), cont: cont.clone() });
        out.push_str(&format!("{}:;\n", head));
        let vt = self.new_temp();
        out.push_str(&format!("NvValue {};\n", vt));
        out.push_str(&format!("if ({}.tag == NV_GEN) {{\n", slot));
        let dn = format!("_done{}", self.tmp);
        self.tmp += 1;
        out.push_str(&format!(
            "int {} = nv_gen_step_for({}, &{}, {}, {});\n",
            dn, slot, vt, s.line, s.col
        ));
        out.push_str(&format!("if ({}) goto {};\n", dn, end));
        out.push_str("} else {\n");
        out.push_str(&format!(
            "if ({} >= {}.u.list->len) goto {};\n",
            ctr, slot, end
        ));
        out.push_str(&format!(
            "{} = {}.u.list->items[{}];\n",
            vt, slot, ctr
        ));
        out.push_str("}\n");
        // اربط متغير الحلقة.
        self.live.push(vt.clone());
        let n = self.root_live(out);
        out.push_str(&format!(
            "nv_scope_define({}, {}, {});\n",
            ctx.scope_var,
            c_str(var),
            vt
        ));
        self.unroot(out, n);
        self.release(&vt);
        self.emit_stmts(body, ctx, out)?;
        out.push_str(&format!("{}:;\n", cont));
        out.push_str(&format!(
            "if ({}.tag != NV_GEN) {}++;\n",
            slot, ctr
        ));
        out.push_str(&format!("goto {};\n", head));
        out.push_str(&format!("{}:;\n", end));
        ctx.loop_stack.pop();
        if !is_gen {
            self.release(&slot);
        }
        let _ = s;
        Ok(())
    }

    fn emit_repeat(&mut self, count: &Expr, body: &[Stmt], s: &Stmt, ctx: &mut Ctx, out: &mut String) -> RioResult<()> {
        let head = self.fresh_label("lh");
        let end = self.fresh_label("le");
        let ct = self.eval_into_temp(count, ctx, out);
        let n = self.root_live(out);
        // المولدات (الاجتماع 101 §116): العدد والفهرس
        // عدّادا حالة (G->counters) لا متغيرا C محليين
        // — فيبقيا عبر الولد؛ ويُصفَّر الفهرس عند كل دخول.
        let (rep_var, idx) = if ctx.in_generator {
            let crep = self.gen_alloc_counter();
            let cidx = self.gen_alloc_counter();
            out.push_str(&format!(
                "G->counters[{}] = nv_repeat_count({}, {}, {});\n",
                crep, ct, s.line, s.col
            ));
            self.unroot(out, n);
            self.release(&ct);
            out.push_str(&format!("G->counters[{}] = 0;\n", cidx));
            (format!("G->counters[{}]", crep), format!("G->counters[{}]", cidx))
        } else {
            out.push_str(&format!(
                "long _rep{} = nv_repeat_count({}, {}, {});\n",
                self.tmp, ct, s.line, s.col
            ));
            self.tmp += 1;
            self.unroot(out, n);
            self.release(&ct);
            let rep_var = format!("_rep{}", self.tmp - 1);
            let idx = format!("_ri{}", self.tmp);
            self.tmp += 1;
            out.push_str(&format!("long {} = 0;\n", idx));
            (rep_var, idx)
        };
        let cont = self.fresh_label("lc");
        ctx.loop_stack.push(LoopCtx { head: head.clone(), end: end.clone(), cont: cont.clone() });
        out.push_str(&format!("{}:;\n", head));
        out.push_str(&format!("if ({} >= {}) goto {};\n", idx, rep_var, end));
        self.emit_stmts(body, ctx, out)?;
        out.push_str(&format!("{}:;\n", cont));
        out.push_str(&format!("{}++;\n", idx));
        out.push_str(&format!("goto {};\n", head));
        out.push_str(&format!("{}:;\n", end));
        ctx.loop_stack.pop();
        let _ = s;
        Ok(())
    }

    // ---------- التعيين ----------

    /// الدفعة الأخيرة DEF (البنود 77 و78): لاحقة
    /// التوجيه بالإعلان — تُلحَق باسم دالة النطاق
    /// (إسناد/قراءة/استدعاء/إنشاء/فتحة/خلية): عام
    /// إلى جذر السلسلة، ونطاق إلى أقرب ربط محيط،
    /// وإلا أقرب ربط (بلا لاحقة).
    fn scope_suffix(&self, name: &str, ctx: &Ctx) -> &'static str {
        if ctx.global_names.contains(name) {
            "_global"
        } else if ctx.nonlocal_names.contains(name) {
            "_nonlocal"
        } else {
            ""
        }
    }

    fn emit_assign(
        &mut self,
        target: &AssignTarget,
        value: &Expr,
        annotation: &Option<String>,
        append: bool,
        s: &Stmt,
        ctx: &mut Ctx,
        out: &mut String,
    ) {
        let vt = self.eval_into_temp(value, ctx, out);
        // فحص النوع المعلن قبل التعيين (رسالة المحرك).
        if let Some(ann) = annotation {
            let var_name = match target {
                AssignTarget::Var(n) => n.clone(),
                _ => String::new(),
            };
            out.push_str(&format!(
                "nv_check_assign_type({}, {}, {}, {}, {});\n",
                vt,
                c_str(ann),
                c_str(&var_name),
                s.line,
                s.col
            ));
        }
        match target {
            AssignTarget::Var(name) => {
                let n = self.root_live(out);
                if append {
                    // الدفعة 4 — المتغيرات (اجتماع 58
                    // §73): الإلحاق — القديم من النطاق
                    // أو الهوية من نوع الجديد، ثم `+`.
                    let cell = format!("_cell{}", self.tmp);
                    self.tmp += 1;
                    let old = format!("_old{}", self.tmp);
                    self.tmp += 1;
                    let joined = format!("_new{}", self.tmp);
                    self.tmp += 1;
                    // الدفعة الأخيرة DEF (البنود 77 و78):
                    // القيمة القديمة للإلحاق من الربط الموجَّه.
                    let cellfn = format!("nv_scope_lookup_cell{}", self.scope_suffix(name, ctx));
                    out.push_str(&format!(
                        "NvCell *{} = {}({}, {});\n",
                        cell,
                        cellfn,
                        ctx.scope_var,
                        c_str(name)
                    ));
                    out.push_str(&format!("NvValue {};\n", old));
                    out.push_str(&format!("if ({} == NULL) {{\n", cell));
                    out.push_str(&format!(
                        "if ({}.tag == NV_NUM) {} = nv_num(0);\n",
                        vt, old
                    ));
                    out.push_str(&format!(
                        "else if ({}.tag == NV_STR) {} = nv_str_cstr(\"\");\n",
                        vt, old
                    ));
                    out.push_str(&format!(
                        "else if ({}.tag == NV_LIST) {} = nv_list_new();\n",
                        vt, old
                    ));
                    out.push_str(&format!(
                        "else if ({}.tag == NV_DICT) {} = nv_dict_new();\n",
                        vt, old
                    ));
                    out.push_str(&format!(
                        "else nv_error_fmt(NV_ERR_TYPE, {}, {}, \"لا يمكن الإلحاق بقيمة %s\", nv_type_name({}));\n",
                        s.line, s.col, vt
                    ));
                    out.push_str(&format!(
                        "}} else {{ {} = {}->val; }}\n",
                        old, cell
                    ));
                    out.push_str(&format!(
                        "NvValue {} = nv_add({}, {}, {}, {});\n",
                        joined, old, vt, s.line, s.col
                    ));
                    // جذّر الناتج قبل التعيين (قد يخصص
                    // التعيين فيجمع — ككل مؤقت حي).
                    self.live.push(joined.clone());
                    let n2 = self.root_live(out);
                    // الدفعة الأخيرة DEF (البنود 77 و78).
                    let afn = format!("nv_scope_assign{}", self.scope_suffix(name, ctx));
                    out.push_str(&format!(
                        "{}({}, {}, {}, {}, {});\n",
                        afn,
                        ctx.scope_var,
                        c_str(name),
                        joined,
                        s.line,
                        s.col
                    ));
                    self.unroot(out, n2);
                    self.release(&joined);
                } else {
                    // الدفعة الأخيرة DEF (البنود 77 و78).
                    let afn = format!("nv_scope_assign{}", self.scope_suffix(name, ctx));
                    out.push_str(&format!(
                        "{}({}, {}, {}, {}, {});\n",
                        afn,
                        ctx.scope_var,
                        c_str(name),
                        vt,
                        s.line,
                        s.col
                    ));
                }
                self.unroot(out, n);
                self.release(&vt);
            }
            AssignTarget::Index { target: tgt, index } => {
                // الهدف المعقد مرفوض في المحرك v1 (رسالة
                // المفسر)؛ والقيمة قُيّمت قبل هذا الرفض.
                if let ExprKind::Ident(vn) = &tgt.kind {
                    let it = self.eval_into_temp(index, ctx, out);
                    let n = self.root_live(out);
                    // الدفعة 4 — المتغيرات (اجتماع 58
                    // §73): الفهرسة في مجمد مرفوضة.
                    out.push_str(&format!(
                        "nv_check_not_frozen({}, {}, {});\n",
                        c_str(vn),
                        s.line,
                        s.col
                    ));
                    // الدفعة الأخيرة DEF (البنود 77 و78):
                    // فتحة الفهرسة من الربط الموجَّه.
                    let slotfn = format!("nv_scope_slot_ptr{}", self.scope_suffix(vn, ctx));
                    out.push_str(&format!(
                        "nv_index_assign({}({}, {}, {}, {}), {}, {}, {}, {}, {}, {});\n",
                        slotfn,
                        ctx.scope_var, c_str(vn), tgt.line, tgt.col,
                        it, vt, index.line, index.col, tgt.line, tgt.col
                    ));
                    self.unroot(out, n);
                    self.release(&it);
                    self.release(&vt);
                } else {
                    out.push_str(&format!(
                        "nv_error(NV_ERR_PARSE, \"تعيين الفهرسة المعقدة غير مدعوم في المحرك v1\", {}, {});\n",
                        s.line, s.col
                    ));
                }
            }
            AssignTarget::Dot { target: tgt, name } => {
                let tt = self.eval_into_temp(tgt, ctx, out);
                let n = self.root_live(out);
                out.push_str(&format!(
                    "nv_dot_assign({}, {}, {}, {}, {});\n",
                    tt,
                    c_str(name),
                    vt,
                    s.line,
                    s.col
                ));
                self.unroot(out, n);
                self.release(&tt);
                self.release(&vt);
            }
        }
    }

    // ---------- الفئات ----------

    fn emit_class(
        &mut self,
        name: &str,
        base: &Option<String>,
        interfaces: &[String],
        methods: &[Stmt],
        type_params: &[crate::ast::TypeParam],
        s: &Stmt,
        ctx: &mut Ctx,
        out: &mut String,
    ) -> RioResult<()> {
        // ابدأ الفئة (تسوية القاعدة والواجهات وقت التشغيل).
        let t = self.new_temp();
        let n = self.root_live(out);
        if let Some(b) = base {
            out.push_str(&format!(
                "NvValue {} = nv_class_begin_named({}, {}, {}, {}, {}, {});\n",
                t,
                ctx.scope_var,
                c_str(name),
                c_str(b),
                s.line,
                s.col,
                self.type_params_table(type_params)
            ));
        } else {
            out.push_str(&format!(
                "NvValue {} = nv_class_new({}, NULL, {});\n",
                t,
                c_str(name),
                self.type_params_table(type_params)
            ));
        }
        self.unroot(out, n);
        self.live.push(t.clone());
        // عرّف الفئة أولا (لتستدعي نفسها في طرائقها).
        let n = self.root_live(out);
        out.push_str(&format!(
            "nv_scope_define({}, {}, {});\n",
            ctx.scope_var,
            c_str(name),
            t
        ));
        self.unroot(out, n);
        // الطرائق (كل طريقة جملة FuncDef — استخرجها).
        for mstmt in methods {
            let m = match &mstmt.kind {
                StmtKind::FuncDef {
                    name,
                    params,
                    param_types,
                    return_type,
                    defaults,
                    vararg,
                    kwarg,
                    body,
                    type_params,
                } => (name, params, param_types, return_type, defaults, vararg, kwarg, body, type_params),
                _ => continue,
            };
            let (mname, mparams, mparam_types, mreturn_type, mdefaults, mvararg, mkwarg, mbody, mtype_params) = m;
            // المولدات (الاجتماع 101 §116): طريقة تحوي
            // ولدا مولد — جسمها آلة حالة، كالدالة العادية.
            let m_is_gen = crate::ast::body_has_yield(mbody);
            let (mcfunc_arg, mgen_args) = if m_is_gen {
                let genfname = self.fresh_gen_func();
                let mut gbody = String::new();
                gbody.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
                let mut fctx = Ctx::top("frame", "_end");
                fctx.in_function = true;
                fctx.in_generator = true;
                fctx.module_name = ctx.module_name.clone();
                fctx.module_scope_var = ctx.module_scope_var.clone();
                fctx.func_depth = ctx.func_depth + 1;
                fctx.file_idx = ctx.file_idx;
                self.gen_stack.push(GenFnCtx::new(genfname.clone()));
                let saved_live = self.enter_nested_fn();
                self.emit_stmts(mbody, &mut fctx, &mut gbody)?;
                self.exit_nested_fn(saved_live);
                let gen = self.gen_stack.pop().expect("سياق مولد مفقود");
                let start_label = self.fresh_label("gs");
                let fbody = self.gen_assemble(&gen, &start_label, &gbody);
                self.funcs.push_str(&fbody);
                (
                    format!("(NvCFunc){}", genfname),
                    format!(
                        "1, {}, {}, {}, {}, {}",
                        genfname,
                        gen.ncounters(),
                        gen.nslots(),
                        gen.ntmpsave(),
                        gen.ntries()
                    ),
                )
            } else {
                let fname = self.fresh_func();
                let mut fbody = String::new();
                fbody.push_str(&format!(
                    "static NvValue {}(NvScope *frame, NvValue *args, int nargs, int line, int col) {{\n",
                    fname
                ));
                fbody.push_str("(void)args; (void)nargs; (void)line; (void)col;\n");
                fbody.push_str("NvValue _ret = nv_nil();\n");
                fbody.push_str(&format!("nv_cur_file_idx = {};\n", ctx.file_idx));
                let mut fctx = Ctx::top("frame", "_end");
                fctx.in_function = true;
                fctx.module_name = ctx.module_name.clone();
                fctx.module_scope_var = ctx.module_scope_var.clone();
                fctx.func_depth = ctx.func_depth + 1;
                fctx.file_idx = ctx.file_idx;
                let saved_live = self.enter_nested_fn();
                self.emit_stmts(mbody, &mut fctx, &mut fbody)?;
                self.exit_nested_fn(saved_live);
                fbody.push_str("_end:;\nreturn _ret;\n}\n");
                self.funcs.push_str(&fbody);
                (fname, "0, NULL, 0, 0, 0, 0".to_string())
            };
            let (mdvals, mdflags, mdtemps) = self.defaults_tables(mparams, mdefaults, ctx, out);
            let mt = self.new_temp();
            let n = self.root_live(out);
            let (pnames, ptypes) = self.param_tables(mparams, mparam_types);
            let mvarg = mvararg.as_deref().map(c_str).unwrap_or_else(|| "NULL".to_string());
            let mkwarg_lit = mkwarg.as_deref().map(c_str).unwrap_or_else(|| "NULL".to_string());
            out.push_str(&format!(
                "NvValue {} = nv_func_new({}, {}, {}, NULL, NULL, {}, {}, {}, {}, {}, {}, {}, {}, {}, {});\n",
                mt,
                c_str(mname),
                mcfunc_arg,
                ctx.scope_var,
                pnames,
                ptypes,
                mreturn_type.as_deref().map(c_str).unwrap_or_else(|| "NULL".to_string()),
                mparams.len(),
                mdvals,
                mdflags,
                mvarg,
                mkwarg_lit,
                self.type_params_table(mtype_params),
                mgen_args
            ));
            self.unroot(out, n);
            for dt in mdtemps {
                self.release(&dt);
            }
            let n = self.root_live(out);
            out.push_str(&format!(
                "nv_class_add_method({}, {}, {});\n",
                t,
                c_str(mname),
                mt
            ));
            self.unroot(out, n);
            self.release(&mt);
        }
        // الواجهات (الفحص بعد إضافة الطرائق كلها — يتحقق
        // أن الفئة تنفذ طرق الواجهة بعدد معاملاتها).
        for iface in interfaces {
            let n = self.root_live(out);
            out.push_str(&format!(
                "nv_class_add_interface({}, {}, nv_lookup_or_nil({}, {}), {}, {});\n",
                t,
                c_str(iface),
                ctx.scope_var,
                c_str(iface),
                s.line,
                s.col
            ));
            self.unroot(out, n);
        }
        self.release(&t);
        Ok(())
    }

    // ---------- حاول/ماعدا/أخيرا ----------

    // البند 98 (`والا` بعد حاول — الاجتماع 83 §98):
    // المعامل الإضافي `else_body` — يُصدَر جسمه في
    // مسار عدم-الخطأ (setjmp==0) بعد جسم حاول
    // مباشرة وقبل finally؛ فخطأ فيه يقفز إلى
    // المعالج نفسه فيمسكه ماعدا، وإكماله العادي
    // يمر إلى أخيرا/بعد. ولا يُصدَر عند ارجع/اكسر/
    // تابع داخل حاول، لأن تلك تقفز بعيدا قبل الوصول
    // إليه. بلا مساس ببنية المعالج.
    fn emit_try(
        &mut self,
        body: &[Stmt],
        except: &Option<Vec<Stmt>>,
        else_body: &Option<Vec<Stmt>>,
        finally: &Option<Vec<Stmt>>,
        s: &Stmt,
        ctx: &mut Ctx,
        out: &mut String,
    ) -> RioResult<()> {
        // كل محاولة تفعل setjmp — حتى أخيرا وحدها — لأن
        // nv_error يقفز إلى المعالج الأعمق، وفرع الخطأ
        // هو الذي يشغّل أخيرا ثم يعيد الرفع.
        // المولدات (الاجتماع 101 §116): في دالة مولد
        // المعالج ونقطة التفتيش فتحتا كومة (G->tries[k])
        // لا متغيرا C محليين — فيبقيا عبر الولد؛ وتسمية
        // مسار الخطأ لإعادة التثبيت عند الاستئناف.
        let is_gen = ctx.in_generator;
        let (hid, cpid, hpid, slot, err_label) = if is_gen {
            let k = self.gen_alloc_try();
            let el = self.fresh_label("te");
            (
                format!("G->tries[{}].h", k),
                format!("G->tries[{}].cp", k),
                format!("G->tries[{}].h.prev", k),
                Some(k),
                Some(el),
            )
        } else {
            let hid = self.fresh_label("h");
            let cpid = self.fresh_label("cp");
            let hpid = self.fresh_label("hp");
            (hid, cpid, hpid, None, None)
        };
        if is_gen {
            out.push_str(&format!("{} = nv_checkpoint();\n", cpid));
            out.push_str(&format!("{}.prev = nv_handlers;\n", hid));
            out.push_str(&format!("{}.has_except = {};\n", hid, if except.is_some() { 1 } else { 0 }));
            out.push_str(&format!("nv_handlers = &{};\n", hid));
        } else {
            out.push_str(&format!("volatile NvHandler {};\n", hid));
            out.push_str(&format!("volatile NvCheckpoint {} = nv_checkpoint();\n", cpid));
            out.push_str(&format!("{}.prev = nv_handlers;\n", hid));
            out.push_str(&format!("NvHandler *volatile {} = {}.prev;\n", hpid, hid));
            out.push_str(&format!("{}.has_except = {};\n", hid, if except.is_some() { 1 } else { 0 }));
            out.push_str(&format!("nv_handlers = (NvHandler *)&{};\n", hid));
        }
        ctx.try_stack.push(TryCtx {
            handler: hid.clone(),
            finally_body: finally.clone(),
            slot,
            err_label: err_label.clone(),
            has_except: except.is_some(),
        });
        let has_except = except.is_some();
        out.push_str(&format!("if (setjmp((void *){}.jb) == 0) {{\n", hid));
        self.emit_stmts(body, ctx, out)?;
        // البند 98 (`والا`): بعد جسم حاول وقبل
        // نهاية مسار عدم-الخطأ — انظر توثيق emit_try.
        if let Some(els) = else_body {
            self.emit_stmts(els, ctx, out)?;
        }
        out.push_str("} else {\n");
        // المولدات: تسمية مسار الخطأ — يقفز إليها
        // توزيع الاستئناف عند خطأ أثناء مقطع مستأنف.
        if is_gen {
            out.push_str(&format!("{}:;\n", err_label.as_ref().unwrap()));
        }
        // مسار الخطأ: استعد النقاط. (nv_error أزال المعالج
        // نفسه قبل القفز، فـ nv_handlers تحته الآن.)
        out.push_str(&format!("nv_restore_checkpoint({});\n", cpid));
        // الدفعة 1: الخروج لا تمسكه ماعدا — أخيرا
        // وحدها ثم إعادة رفع الطلب إلى المعالج الأعمق.
        out.push_str("if (nv_exit_requested) {\n");
        if let Some(fin) = finally {
            let fmark = self.checkpoint_live();
            let mut fctx = Ctx {
                scope_var: ctx.scope_var.clone(),
                in_function: ctx.in_function,
                in_generator: ctx.in_generator,
                func_end: ctx.func_end.clone(),
                loop_stack: ctx.loop_stack.clone(),
                try_stack: Vec::new(),
                module_name: ctx.module_name.clone(),
                module_scope_var: ctx.module_scope_var.clone(),
                func_depth: ctx.func_depth,
                file_idx: ctx.file_idx,
                // الدفعة الأخيرة DEF: إعلانات الدالة
                // الجارية تُورَّث في أخيرا.
                global_names: ctx.global_names.clone(),
                nonlocal_names: ctx.nonlocal_names.clone(),
            };
            self.emit_stmts(fin, &mut fctx, out)?;
            self.restore_live(fmark);
        }
        out.push_str("nv_reraise_current();\n");
        out.push_str("}\n");
        // المولدات: الإغلاق لا تمسكه ماعدا — أخيرا
        // وحدها ثم إعادة رفع الطلب (كما الخروج).
        if is_gen {
            out.push_str("if (nv_gen_close_requested) {\n");
            if let Some(fin) = finally {
                let fmark = self.checkpoint_live();
                let mut fctx = Ctx {
                    scope_var: ctx.scope_var.clone(),
                    in_function: ctx.in_function,
                    in_generator: ctx.in_generator,
                    func_end: ctx.func_end.clone(),
                    loop_stack: ctx.loop_stack.clone(),
                    try_stack: Vec::new(),
                    module_name: ctx.module_name.clone(),
                    module_scope_var: ctx.module_scope_var.clone(),
                    func_depth: ctx.func_depth,
                    file_idx: ctx.file_idx,
                    // الدفعة الأخيرة DEF: إعلانات الدالة
                    // الجارية تُورَّث في أخيرا.
                    global_names: ctx.global_names.clone(),
                    nonlocal_names: ctx.nonlocal_names.clone(),
                };
                self.emit_stmts(fin, &mut fctx, out)?;
                self.restore_live(fmark);
            }
            out.push_str("nv_reraise_current();\n");
            out.push_str("}\n");
        }
        if has_except {
            // معالج فرعي يحمي ماعدا: إن أخطأت ماعدا شغّل
            // أخيرا ثم أعد الرفع إلى ما تحت هذه المحاولة.
            // المولدات: المعالج الفرعي فتحة كومة أيضا.
            let (sub, subcp, subhp) = if is_gen {
                let sk = self.gen_alloc_try();
                (
                    format!("G->tries[{}].h", sk),
                    format!("G->tries[{}].cp", sk),
                    format!("G->tries[{}].h.prev", sk),
                )
            } else {
                let sub = self.fresh_label("hs");
                let subcp = self.fresh_label("cps");
                let subhp = self.fresh_label("hps");
                (sub, subcp, subhp)
            };
            if is_gen {
                out.push_str(&format!("{} = nv_checkpoint();\n", subcp));
                out.push_str(&format!("{}.prev = nv_handlers;\n", sub));
                out.push_str(&format!("{}.has_except = 0;\n", sub));
                out.push_str(&format!("nv_handlers = &{};\n", sub));
            } else {
                out.push_str(&format!("volatile NvHandler {};\n", sub));
                out.push_str(&format!("volatile NvCheckpoint {} = nv_checkpoint();\n", subcp));
                out.push_str(&format!("{}.prev = nv_handlers;\n", sub));
                out.push_str(&format!("NvHandler *volatile {} = {}.prev;\n", subhp, sub));
                out.push_str(&format!("{}.has_except = 0;\n", sub));
                out.push_str(&format!("nv_handlers = (NvHandler *)&{};\n", sub));
            }
            out.push_str(&format!("if (setjmp((void *){}.jb) == 0) {{\n", sub));
            let ebody = except.as_ref().unwrap();
            // الدفعة 1: الخطأ الممسوك رمز خروج 1 —
            // يُضبط قبل جسم ماعدا، فتقرأه
            // `رمز_الخروج()` داخله.
            out.push_str("nv_last_exit_code = 1;\n");
            self.emit_stmts(ebody, ctx, out)?;
            out.push_str("} else {\n");
            out.push_str(&format!("nv_restore_checkpoint({});\n", subcp));
            if let Some(fin) = finally {
                let fmark = self.checkpoint_live();
                let mut fctx = Ctx {
                    scope_var: ctx.scope_var.clone(),
                    in_function: ctx.in_function,
                    in_generator: ctx.in_generator,
                    func_end: ctx.func_end.clone(),
                    loop_stack: ctx.loop_stack.clone(),
                    try_stack: Vec::new(),
                    module_name: ctx.module_name.clone(),
                    module_scope_var: ctx.module_scope_var.clone(),
                    func_depth: ctx.func_depth,
                    file_idx: ctx.file_idx,
                    // الدفعة الأخيرة DEF: إعلانات الدالة
                    // الجارية تُورَّث في أخيرا.
                    global_names: ctx.global_names.clone(),
                    nonlocal_names: ctx.nonlocal_names.clone(),
                };
                self.emit_stmts(fin, &mut fctx, out)?;
                self.restore_live(fmark);
            }
            // (المعالج الفرعي أزيله nv_error أصلا؛ والرفع
            // يقفز إلى ما تحت المحاولة الحالية.)
            out.push_str("nv_reraise_current();\n");
            out.push_str("}\n");
            out.push_str(&format!("nv_handlers = {};\n", subhp));
        } else {
            // بلا ماعدا: أخيرا ثم أعد الرفع.
            if let Some(fin) = finally {
                let fmark = self.checkpoint_live();
                let mut fctx = Ctx {
                    scope_var: ctx.scope_var.clone(),
                    in_function: ctx.in_function,
                    in_generator: ctx.in_generator,
                    func_end: ctx.func_end.clone(),
                    loop_stack: ctx.loop_stack.clone(),
                    try_stack: Vec::new(),
                    module_name: ctx.module_name.clone(),
                    module_scope_var: ctx.module_scope_var.clone(),
                    func_depth: ctx.func_depth,
                    file_idx: ctx.file_idx,
                    // الدفعة الأخيرة DEF: إعلانات الدالة
                    // الجارية تُورَّث في أخيرا.
                    global_names: ctx.global_names.clone(),
                    nonlocal_names: ctx.nonlocal_names.clone(),
                };
                self.emit_stmts(fin, &mut fctx, out)?;
                self.restore_live(fmark);
            }
            out.push_str("nv_reraise_current();\n");
        }
        out.push_str("}\n");
        // المسار العادي (أو بعد ماعدا ناجحة): أخيرا ثم أزل المعالج.
        if let Some(fin) = finally {
            let fmark = self.checkpoint_live();
            let mut fctx = Ctx {
                scope_var: ctx.scope_var.clone(),
                in_function: ctx.in_function,
                in_generator: ctx.in_generator,
                func_end: ctx.func_end.clone(),
                loop_stack: ctx.loop_stack.clone(),
                try_stack: Vec::new(),
                module_name: ctx.module_name.clone(),
                module_scope_var: ctx.module_scope_var.clone(),
                func_depth: ctx.func_depth,
                file_idx: ctx.file_idx,
                // الدفعة الأخيرة DEF: إعلانات الدالة
                // الجارية تُورَّث في أخيرا.
                global_names: ctx.global_names.clone(),
                nonlocal_names: ctx.nonlocal_names.clone(),
            };
            self.emit_stmts(fin, &mut fctx, out)?;
            self.restore_live(fmark);
        }
        out.push_str(&format!("nv_handlers = {};\n", hpid));
        ctx.try_stack.pop();
        let _ = s;
        Ok(())
    }
}

impl Gen {
    // ---------- الاستيراد ----------

    fn emit_import(
        &mut self,
        module: &str,
        alias: &Option<String>,
        names: &Option<Vec<String>>,
        s: &Stmt,
        ctx: &mut Ctx,
        out: &mut String,
    ) -> RioResult<()> {
        // الأصلية أولا (لا يظللها ملف أبدا — كما في المفسر).
        if crate::stdlib::native_module(module).is_some() {
            let mt = self.new_temp();
            let n = self.root_live(out);
            out.push_str(&format!(
                "NvValue {} = *nv_native_module({});\n",
                mt,
                c_str(module)
            ));
            self.unroot(out, n);
            self.live.push(mt.clone());
            match names {
                Some(ns) => {
                    for nm in ns {
                        let et = self.new_temp();
                        let n = self.root_live(out);
                        out.push_str(&format!(
                            "NvValue {} = nv_module_export({}, {}, {}, {});\n",
                            et,
                            mt,
                            c_str(nm),
                            s.line,
                            s.col
                        ));
                        self.unroot(out, n);
                        let n = self.root_live(out);
                        out.push_str(&format!(
                            "nv_scope_define({}, {}, {});\n",
                            ctx.scope_var,
                            c_str(nm),
                            et
                        ));
                        self.unroot(out, n);
                        self.release(&et);
                    }
                }
                None => {
                    let bind = alias.clone().unwrap_or_else(|| module.to_string());
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "nv_scope_define({}, {}, {});\n",
                        ctx.scope_var,
                        c_str(&bind),
                        mt
                    ));
                    self.unroot(out, n);
                }
            }
            self.release(&mt);
            return Ok(());
        }
        // وحدة ملف: حلّ المسار وقت البناء (الترتيب نفسه).
        let info = self.ensure_module(module, s.line, s.col, ctx.file_idx)?;
        // غلاف معالج حول تهيئة الوحدة: خطأ مستواها الأعلى
        // يُسبق بـ «في وحدة X: » ثم يُعاد رفعه، كما في
        // المفسر حرفيا (الاستيراد المتداخل يضاعف البادئة
        // كما هناك). النمط نفسه في emit_try.
        let mh = self.fresh_label("mh");
        let mhp = self.fresh_label("mhp");
        let prefix = format!("في وحدة {}: ", module);
        out.push_str(&format!(
            "{{ volatile NvHandler {}; {}.prev = nv_handlers; NvHandler *volatile {} = {}.prev; {}.has_except = 0; nv_handlers = (NvHandler *)&{}; if (setjmp((void *){}.jb) == 0) {{ ",
            mh, mh, mhp, mh, mh, mh, mh
        ));
        let bind = alias.clone().unwrap_or_else(|| module.to_string());
        out.push_str(&format!(
            "if (!{}) {{ NvValue _mv = {}(); {} = _mv; {} = 1; }} ",
            info.loaded_flag, info.init_fn, info.val_var, info.loaded_flag
        ));
        out.push_str(&format!(
            "}} else {{ nv_prefix_error({}); nv_reraise_current(); }} nv_handlers = {}; }}\n",
            c_str(&prefix),
            mhp
        ));
        match names {
            Some(ns) => {
                for nm in ns {
                    let et = self.new_temp();
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "NvValue {} = nv_module_export({}, {}, {}, {});\n",
                        et,
                        info.val_var,
                        c_str(nm),
                        s.line,
                        s.col
                    ));
                    self.unroot(out, n);
                    let n = self.root_live(out);
                    out.push_str(&format!(
                        "nv_scope_define({}, {}, {});\n",
                        ctx.scope_var,
                        c_str(nm),
                        et
                    ));
                    self.unroot(out, n);
                    self.release(&et);
                }
            }
            None => {
                let n = self.root_live(out);
                out.push_str(&format!(
                    "nv_scope_define({}, {}, {});\n",
                    ctx.scope_var,
                    c_str(&bind),
                    info.val_var
                ));
                self.unroot(out, n);
            }
        }
        Ok(())
    }

    /// اضمن توليد دالة تهيئة وحدة ملف؛ يعيد معلوماتها.
    /// cur_file_idx: ملف الجملة المستورِدة (تُسنَد إليه
    /// أخطاء «غير موجودة» والدائرية والقراءة كما في المفسر).
    fn ensure_module(
        &mut self,
        module: &str,
        line: usize,
        col: usize,
        cur_file_idx: usize,
    ) -> RioResult<ModuleInfo> {
        if let Some(info) = self.modules.get(module) {
            return Ok(ModuleInfo {
                init_fn: info.init_fn.clone(),
                loaded_flag: info.loaded_flag.clone(),
                val_var: info.val_var.clone(),
                file_idx: info.file_idx,
            });
        }
        if self.import_stack.contains(&module.to_string()) {
            let mut cycle = self.import_stack.clone();
            cycle.push(module.to_string());
            return Err(RioError::runtime(
                format!("استيراد دائري: {}", cycle.join(" ← ")),
                line,
                col,
            )
            .with_file_if_none(Some(self.files[cur_file_idx].clone())));
        }
        let found = packages::find_module_file(&self.program_dir, module).map_err(|msg| {
            RioError::new(ErrorKind::Io, msg, line, col)
                .with_file_if_none(Some(self.files[cur_file_idx].clone()))
        })?;
        // ملف على القرص أولا، ثم المدمج (كما في المفسر وVM:
        // packages.rs: مصدر_مدمج ملاذ أخير بعد فشل بحث
        // القرص كله) — وإلا خطأ «وحدة غير موجودة».
        // العرض للمدمج «مدمج/<وحدة>.نيفا» كما في المفسر حرفيا.
        let (source, display) = match found.found {
            Some(p) => {
                let src = std::fs::read_to_string(&p).map_err(|e| {
                    RioError::new(
                        ErrorKind::Io,
                        format!("تعذر قراءة الوحدة {}: {}", module, crate::error::io_error_arabic(&e)),
                        line,
                        col,
                    )
                    .with_file_if_none(Some(self.files[cur_file_idx].clone()))
                })?;
                (src, crate::permissions::slash_display(&p))
            }
            None => match crate::packages::مصدر_مدمج(module) {
                Some(src) => (src.to_string(), format!("مدمج/{}.نيفا", module)),
                None => {
                    let searched = found
                        .searched
                        .iter()
                        .map(|p| crate::permissions::slash_display(p))
                        .collect::<Vec<_>>()
                        .join("؛ ");
                    return Err(RioError::module_not_found(module, &searched, line, col)
                        .with_file_if_none(Some(self.files[cur_file_idx].clone())));
                }
            },
        };
        // سجّل العرض في جدول ملفات المصدر (أو أعد فهرسه).
        let file_idx = match self.files.iter().position(|f| f == &display) {
            Some(i) => i,
            None => {
                self.files.push(display.clone());
                self.files.len() - 1
            }
        };
        let tokens = tokenize(&source).map_err(|e| {
            RioError::new(
                e.kind,
                format!("في وحدة {}: {}", module, e.message),
                e.line,
                e.col,
            )
            .with_file(display.clone())
        })?;
        let mut parser = Parser::new(tokens);
        let program = parser.parse_program().map_err(|e| {
            RioError::new(
                e.kind,
                format!("في وحدة {}: {}", module, e.message),
                e.line,
                e.col,
            )
            .with_file(display.clone())
        })?;
        // الصادرات: من جمل صدّر في المستوى الأعلى فقط.
        let mut exports: Vec<String> = Vec::new();
        for stmt in &program {
            if let StmtKind::Export { names } = &stmt.kind {
                for n in names {
                    if !exports.contains(n) {
                        exports.push(n.clone());
                    }
                }
            }
        }
        let id = self.next_mod;
        self.next_mod += 1;
        let info = ModuleInfo {
            init_fn: format!("nv_mod{}", id),
            loaded_flag: format!("nv_mod_loaded_{}", id),
            val_var: format!("nv_mod_val_{}", id),
            file_idx,
        };
        self.modules.insert(
            module.to_string(),
            ModuleInfo {
                init_fn: info.init_fn.clone(),
                loaded_flag: info.loaded_flag.clone(),
                val_var: info.val_var.clone(),
                file_idx,
            },
        );
        self.import_stack.push(module.to_string());
        let mut body = String::new();
        body.push_str(&format!(
            "static NvValue {}(void) {{\n",
            info.init_fn
        ));
        // ضبط الملف عند دخول تهيئة الوحدة: أخطاء
        // مستواها الأعلى تسمّي ملفها كما في المفسر.
        body.push_str(&format!("nv_cur_file_idx = {};\n", file_idx));
        body.push_str(&format!(
            "nv_add_global_root_ptr(&{});\n",
            info.val_var
        ));
        body.push_str("NvScope *_scope = nv_scope_new(NULL);\n");
        body.push_str("size_t _ri = nv_root_push_idx();\n");
        body.push_str(&format!(
            "NvValue _mod = nv_module_new({}, _scope);\n",
            c_str(module)
        ));
        body.push_str("*nv_root_slot(_ri) = _mod;\n");
        let mut mctx = Ctx::top("_scope", "_mend");
        mctx.module_name = Some(module.to_string());
        mctx.module_scope_var = Some("_scope".to_string());
        mctx.func_depth = 0;
        mctx.file_idx = file_idx;
        let saved_live = self.enter_nested_fn();
        self.emit_stmts(&program, &mut mctx, &mut body)
            .map_err(|e| e.with_file_if_none(Some(display.clone())))?;
        // ابنِ قاموس الصادرات (الأسماء الموجودة فقط) — ما
        // زال داخل جسم الوحدة، فالحية فارغة إلا ext.
        let ext = self.new_temp();
        let n = self.root_live(&mut body);
        body.push_str(&format!("NvValue {} = nv_dict_new();\n", ext));
        self.unroot(&mut body, n);
        self.live.push(ext.clone());
        body.push_str("NvCell *_ec = NULL;\n");
        for ename in &exports {
            let n = self.root_live(&mut body);
            body.push_str(&format!(
                "_ec = nv_scope_lookup_cell(_scope, {});\n",
                c_str(ename)
            ));
            body.push_str(&format!(
                "if (_ec) nv_dict_set_raw({}.u.dict, {}, _ec->val);\n",
                ext,
                c_str(ename)
            ));
            self.unroot(&mut body, n);
        }
        body.push_str(&format!("_mod.u.module->exports = {}.u.dict;\n", ext));
        self.release(&ext);
        body.push_str("nv_root_pop();\n");
        body.push_str("return _mod;\n");
        body.push_str("}\n");
        self.exit_nested_fn(saved_live);
        self.funcs.push_str(&body);
        self.import_stack.pop();
        Ok(info)
    }
}

// ---------- السائق الأعلى ----------

/// ولّد مصدر C كاملا من برنامج نيفا (محلل دلاليا).
/// main_file: عرض مسار الملف الرئيسي بشرطة مائلة كما
/// في المفسر — تُسنَد إليه أخطاء الملف الرئيسي، ويصير
/// [0] في جدول ملفات المصدر المولّد.
pub fn generate_native_c(source: &str, program_dir: &Path, main_file: &str) -> RioResult<String> {
    let main_file = main_file.to_string();
    let tokens =
        tokenize(source).map_err(|e| e.with_file_if_none(Some(main_file.clone())))?;
    let mut parser = Parser::new(tokens);
    let program = parser
        .parse_program()
        .map_err(|e| e.with_file_if_none(Some(main_file.clone())))?;
    let mut analyzer = SemanticAnalyzer::new();
    analyzer
        .analyze_program(&program)
        .map_err(|e| e.with_file_if_none(Some(main_file.clone())))?;
    let mut gen = Gen::new(program_dir.to_path_buf(), main_file);
    let mut body = String::new();
    body.push_str("static void nv_prog_body(NvScope *top) {\n");
    body.push_str("nv_cur_file_idx = 0;\n");
    let mut ctx = Ctx::top("top", "_pend");
    let mark = gen.checkpoint_live();
    gen.emit_stmts(&program, &mut ctx, &mut body)
        .map_err(|e| e.with_file_if_none(Some(gen.files[0].clone())))?;
    gen.restore_live(mark);
    body.push_str("_pend:;\n}\n");
    // إعلانات أمامية (الدوال المولدة تُستدعى قبل تعريفها
    // أحيانا — كدالة تستدعي دالة لاحقة في البرنامج).
    let mut out = String::new();
    out.push_str("#include \"niva_rt.h\"\n");
    out.push_str("#include <stdio.h>\n");
    // جدول ملفات المصدر (اجتماع 33: كل خطأ وقت تشغيل
    // يسمّي ملفه كما في المفسر) — بلا static، يربطه
    // وقت التشغيل عبر extern؛ و[0] الملف الرئيسي.
    out.push_str("const char *nv_source_files[] = {");
    for (i, f) in gen.files.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&c_str(f));
    }
    out.push_str("};\n");
    out.push_str(&format!(
        "const int nv_n_source_files = {};\n",
        gen.files.len()
    ));
    for i in 0..gen.next_func {
        out.push_str(&format!(
            "static NvValue nv_f{}(NvScope *frame, NvValue *args, int nargs, int line, int col);\n",
            i
        ));
    }
    // المولدات (الاجتماع 101 §116): إعلانات أمامية
    // لدوال آلة الحالة (قد تُستدعى قبل تعريفها).
    for i in 0..gen.next_gen {
        out.push_str(&format!("static int nv_g{}(NvGen *G);\n", i));
    }
    for i in 0..gen.next_mod {
        out.push_str(&format!("static NvValue nv_mod{}(void);\n", i));
        out.push_str(&format!("static int nv_mod_loaded_{} = 0;\n", i));
        out.push_str(&format!("static NvValue nv_mod_val_{};\n", i));
    }
    out.push_str(&gen.funcs);
    out.push_str(&body);
    out.push_str("int main(int argc, char **argv) {\n");
    out.push_str("    return nv_main(argc, argv, nv_prog_body);\n");
    out.push_str("}\n");
    Ok(out)
}

// ---------- بناء الثنائي عبر cc ----------

/// ترجم سطر خطأ cc واحد إلى عربية (الأنماط المعروفة)؛
/// وما لا يُعرف يُسقط (يُحفظ السجل كاملا في ملف).
fn translate_cc_line(line: &str, out: &mut Vec<String>) {
    let l = line.trim();
    if l.is_empty() {
        return;
    }
    // undefined reference to `X'
    if let Some(pos) = l.find("undefined reference to") {
        let rest = &l[pos + "undefined reference to".len()..];
        let sym = rest.trim().trim_matches(|c| c == '`' || c == '\'' || c == '"');
        out.push(format!("مرجع غير معرف: {}", sym));
        return;
    }
    if l.contains("No such file or directory") {
        out.push("ملف أو مجلد غير موجود".to_string());
        return;
    }
    if l.contains("Permission denied") {
        out.push("رفض الإذن".to_string());
        return;
    }
    if l.contains("No space left on device") {
        out.push("لا مساحة متبقية على الجهاز".to_string());
        return;
    }
    if l.contains("cannot find -l") {
        out.push("مكتبة ربط مفقودة".to_string());
        return;
    }
    // سطر مجهول: لا يُعرض إنجليزيا أبدا.
}

/// تعليمات تثبيت cc حسب المنصة (عربية كاملة).
fn cc_install_hint() -> &'static str {
    if cfg!(target_os = "android") {
        "ثبّت المترجم بالأمر: pkg install clang"
    } else if cfg!(target_os = "windows") {
        "ثبّت LLVM (ومعه clang) ثم أضفه إلى PATH، أو ثبّت MinGW بديلا"
    } else if cfg!(target_os = "macos") {
        "ثبّت أدوات المطور بالأمر: xcode-select --install"
    } else {
        "ثبّت المترجم بالأمر: apt install gcc"
    }
}

/// بيان ويندوز يجعل صفحة أكواد العملية UTF-8
/// (activeCodePage) — تكافؤ C على ويندوز، التشغيل
/// 42706100129: واجهات الملفات الضيقة في وقت
/// التشغيل C تحوّل المسارات عبر صفحة ANSI (1252
/// افتراضيا) فتضيع أسماء الملفات والأدوات العربية
/// (مكان_الاداة يرجع لاشيء ونسخ/لمس الملفات
/// العربية تفشل)؛ وبهذا البيان تصبح UTF-8 فيطابق
/// الأصلي المفسر. يُضمَّن في كل ثنائي أصلي يُبنى
/// على ويندوز.
#[cfg(windows)]
const NATIVE_UTF8_MANIFEST: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\">\n  <assemblyIdentity version=\"1.0.0.0\" name=\"niva\" type=\"win32\"/>\n  <application>\n    <windowsSettings>\n      <activeCodePage xmlns=\"http://schemas.microsoft.com/SMI/2019/WindowsSettings\">UTF-8</activeCodePage>\n    </windowsSettings>\n  </application>\n</assembly>\n";

/// اكتب البيان وملف الموارد وضمّنهما إلى ملف موارد
/// (‎.res بصيغة COFF) جاهز للربط — ويندوز فقط.
/// windres وحده (يأتي مع MinGW نفسه، مع cc) — وهو
/// المسار الوحيد المثبت حيا (اجتماع 80 §95)؛ وعند
/// غيابه أو فشله يرجع خطأ عربيا صريحا يسمّي
/// MinGW/windres أداة البيان — ولا ثنائي بلا بيان
/// أبدا (فالثنائي بلا البيان يفشل في المسارات
/// العربية). اجتماع 73 §88 شرط 5 بصيغته المعاد
/// صوغها في اجتماع 80 §95.
#[cfg(windows)]
fn embed_utf8_manifest(
    tmp: &std::path::Path,
) -> RioResult<std::path::PathBuf> {
    let manifest = tmp.join("niva.manifest");
    std::fs::write(&manifest, NATIVE_UTF8_MANIFEST).map_err(|e| {
        RioError::new(
            ErrorKind::Io,
            format!("تعذر كتابة niva.manifest: {}", crate::error::io_error_arabic(&e)),
            0,
            0,
        )
    })?;
    let rc = tmp.join("niva.rc");
    std::fs::write(&rc, "1 24 \"niva.manifest\"\n").map_err(|e| {
        RioError::new(
            ErrorKind::Io,
            format!("تعذر كتابة niva.rc: {}", crate::error::io_error_arabic(&e)),
            0,
            0,
        )
    })?;
    let res = tmp.join("niva.res");
    // windres وحده.
    let wr = std::process::Command::new("windres")
        .args(windres_args(&rc, &res))
        .current_dir(tmp)
        .output();
    match wr {
        Ok(o) if o.status.success() => Ok(res),
        Ok(o) => Err(RioError::new(
            ErrorKind::Io,
            format!(
                "فشل تضمين بيان UTF-8: windres: {}. ثبّت MinGW كاملا (يأتي مع windres وcc).",
                String::from_utf8_lossy(&o.stderr)
            ),
            0,
            0,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(RioError::new(
            ErrorKind::Io,
            "windres غير موجود — لا يمكن تضمين بيان UTF-8 في الثنائي الأصلي. ثبّت MinGW كاملا (يأتي مع windres وcc).".to_string(),
            0,
            0,
        )),
        Err(e) => Err(RioError::new(
            ErrorKind::Io,
            format!(
                "فشل تضمين بيان UTF-8: تعذر تشغيل windres: {}. ثبّت MinGW كاملا (يأتي مع windres وcc).",
                e
            ),
            0,
            0,
        )),
    }
}

/// وسائط استدعاء windres لتحويل ملف الموارد (‎.rc)
/// إلى ملف موارد (‎.res بصيغة COFF) — دالة نقية
/// قابلة للاختبار بلا ويندوز؛ الصيغة المثبتة حيا:
/// `--input-format=rc -i <rc> --output-format=coff
/// -o <res>` (اجتماع 80 §95). عامة كـ
/// select_native_compiler لتبقى حية على المنصات
/// التي لا تستدعيها.
pub fn windres_args(rc: &std::path::Path, res: &std::path::Path) -> Vec<String> {
    vec![
        "--input-format=rc".to_string(),
        "-i".to_string(),
        rc.to_string_lossy().into_owned(),
        "--output-format=coff".to_string(),
        "-o".to_string(),
        res.to_string_lossy().into_owned(),
    ]
}

/// ---------- اختيار مترجم البناء الأصلي ----------
///
/// اجتماع 73 §88 قرار clang: على ويندوز الافتراضي
/// clang عند -O2؛ وإن غاب clang أو فشل رجع البناء
/// تلقائيا إلى cc عند -O0 الآمنة؛ والنظام وmacOS
/// وأندرويد كما هي (cc عند -O0)؛ وGCC لا يعمل أبدا
/// عند -O2. القرار هنا دالة نقية قابلة للاختبار
/// (مدخلاتها: المنصة، وحالة clang، ومتغير التجاوز)
/// لأن فرع ويندوز لا ينفذ على النظام؛ والاستدعاء
/// الفعلي وحده مغطى بـ#[cfg(windows)] في build_native.

/// حالة clang على الجهاز (مدخل نقي للاختيار).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClangStatus {
    /// موجود ويعمل.
    Available,
    /// غائب.
    Missing,
    /// موجود لكن استدعاؤه فشل.
    Failed,
}

/// نتيجة اختيار المترجم: البرنامج، ومستوى التحسين،
/// وهل يمرَّر هدف MinGW، وهل يُطبع سطر الرجوع.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeCompilerChoice {
    pub program: String,
    pub opt: &'static str,
    pub windows_target: bool,
    pub fallback_notice: bool,
}

/// اختر مترجم البناء الأصلي.
/// - التجاوز (NIVA_CC) يسبق الكشف التلقائي: قيمة
///   clang تعني clang، وأي اسم آخر يعني ذلك البرنامج
///   عند -O0 دائما (أبدا -O2 لغير clang على ويندوز).
/// - بلا تجاوز: ويندوز + clang موجود = clang عند -O2
///   مع هدف MinGW؛ وويندوز + clang غائب أو فاشل = cc
///   عند -O0 مع سطر رجوع؛ وغير ويندوز = cc عند -O0.
pub fn select_native_compiler(
    windows: bool,
    clang: ClangStatus,
    override_cc: Option<&str>,
) -> NativeCompilerChoice {
    if let Some(raw) = override_cc {
        let name = raw.trim();
        if !name.is_empty() {
            if name.eq_ignore_ascii_case("clang") {
                return NativeCompilerChoice {
                    program: "clang".to_string(),
                    opt: if windows { "-O2" } else { "-O0" },
                    windows_target: windows,
                    fallback_notice: false,
                };
            }
            return NativeCompilerChoice {
                program: name.to_string(),
                opt: "-O0",
                windows_target: false,
                fallback_notice: false,
            };
        }
    }
    if windows && clang == ClangStatus::Available {
        return NativeCompilerChoice {
            program: "clang".to_string(),
            opt: "-O2",
            windows_target: true,
            fallback_notice: false,
        };
    }
    NativeCompilerChoice {
        program: "cc".to_string(),
        opt: "-O0",
        windows_target: false,
        fallback_notice: windows && clang != ClangStatus::Available,
    }
}

/// تجاوز المترجم الصريح بمتغير البيئة NIVA_CC:
/// سطر واحد، لا خيار واجهة؛ قيمة فارغة تُهمل.
fn native_compiler_override_from(value: Option<String>, allow_override: bool) -> Option<String> {
    if !allow_override {
        return None;
    }
    match value {
        Some(v) => {
            let t = v.trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        }
        None => None,
    }
}

fn native_compiler_override() -> Option<String> {
    native_compiler_override_from(std::env::var("NIVA_CC").ok(), cfg!(debug_assertions))
}

/// هل يبدأ البرنامج (فحص --version يُشغَّل)؟ يكفي
/// بدء التشغيل نفسه — فالمترجم المعطوب الذي يفشل
/// عند البناء يلتقطه الرجوع التلقائي في build_native.
fn program_available(program: &str) -> bool {
    matches!(
        std::process::Command::new(program)
            .arg("--version")
            .output(),
        Ok(_)
    )
}

/// سطر الرجوع الواحد حين يغيب clang على ويندوز:
/// سرعة منخفضة + كيف يثبّت clang.
const CLANG_MISSING_NOTICE: &str = "تنبيه: clang غير موجود — يُبنى الثنائي بالمترجم cc على -O0 بسرعة منخفضة. ثبّت LLVM (ومعه clang) ثم أضفه إلى PATH.";
/// سطر الرجوع الواحد حين يفشل clang على ويندوز.
const CLANG_FAILED_NOTICE: &str = "تنبيه: فشل clang — يُبنى الثنائي بالمترجم cc على -O0 بسرعة منخفضة. ثبّت LLVM (ومعه clang) ثم أضفه إلى PATH.";

/// ابنِ ثنائيا أصليا من ملف مصدر نيفا إلى مسار الخرج.
/// يكتب C المولد + ملفات وقت التشغيل إلى مجلد مؤقت،
/// ثم يشغّل مترجم النظام المختار (اجتماع 73 §88:
/// clang عند -O2 على ويندوز، وcc عند -O0 غيرها،
/// مع رجوع تلقائي إلى cc عند غياب clang أو فشله).
/// كل الرسائل عربية.
fn oom_retry_args(stage: u32) -> &'static [&'static str] {
    match stage {
        1 => &[
            "--param=ggc-min-expand=2",
            "--param=ggc-min-heapsize=256",
            "-fno-inline-small-functions",
            "--param=max-inline-insns-single=5",
        ],
        2 => &[
            "--param=ggc-min-expand=2",
            "--param=ggc-min-heapsize=256",
            "-fno-inline-small-functions",
            "--param=max-inline-insns-single=5",
            "-O1",
        ],
        3 => &[
            "--param=ggc-min-expand=2",
            "--param=ggc-min-heapsize=256",
            "-O0",
        ],
        _ => &["--param=ggc-min-expand=10", "--param=ggc-min-heapsize=1024"],
    }
}

fn build_retry_log_line(reason: &str, attempt: u32, detail: &str) -> String {
    format!("NIVA-BUILD-RETRY reason={} attempt={} {}", reason, attempt, detail)
}

pub fn build_native(source_path: &Path, out_path: &Path) -> RioResult<()> {
    let source = std::fs::read_to_string(source_path).map_err(|e| {
        RioError::new(
            ErrorKind::Io,
            format!("تعذر قراءة الملف {}: {}", source_path.display(), crate::error::io_error_arabic(&e)),
            0,
            0,
        )
    })?;
    // مسار مطلق لمجلد البرنامج: رسائل البحث عن الوحدات
    // تعرض مسارات مطلقة كما في المفسر (لا نسبية).
    let abs_source = std::fs::canonicalize(source_path)
        .unwrap_or_else(|_| source_path.to_path_buf());
    let program_dir = abs_source
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let main_display = crate::permissions::slash_display(&abs_source);
    let c_source = generate_native_c(&source, &program_dir, &main_display)?;
    // مجلد مؤقت للبناء.
    let tmp = std::env::temp_dir().join(format!("niva-build-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| {
        RioError::new(ErrorKind::Io, format!("تعذر إنشاء مجلد البناء: {}", crate::error::io_error_arabic(&e)), 0, 0)
    })?;
    let write = |name: &str, content: &str| -> RioResult<std::path::PathBuf> {
        let p = tmp.join(name);
        std::fs::write(&p, content).map_err(|e| {
            RioError::new(ErrorKind::Io, format!("تعذر كتابة {}: {}", name, crate::error::io_error_arabic(&e)), 0, 0)
        })?;
        Ok(p)
    };
    let prog_c = write("برنامج.c", &c_source)?;
    let rt_h = write("niva_rt.h", include_str!("crt/niva_rt.h"))?;
    let rt_c = write("niva_rt.c", include_str!("crt/niva_rt.c"))?;
    let std_c = write("niva_std.c", include_str!("crt/niva_std.c"))?;
    let net_c = write("niva_net.c", include_str!("crt/niva_net.c"))?;
    let _ = rt_h;
    // المترجم يُختار بعد البيان أدناه (اختيار المترجم
    // في اجتماع 73 §88 — انظر select_native_compiler).
    // ويندوز فقط: بيان UTF-8 في الثنائي (انظر
    // NATIVE_UTF8_MANIFEST) — بلا بيان تضيع
    // المسارات العربية في الثنائي الأصلي.
    #[cfg(windows)]
    let res_arg = Some(embed_utf8_manifest(&tmp)?);
    #[cfg(not(windows))]
    let res_arg: Option<std::path::PathBuf> = None;
    // اختيار المترجم (اجتماع 73 §88): التجاوز أولا،
    // ثم الكشف التلقائي؛ وويندوز وحده يبدّل إلى clang
    // عند -O2، وغيره كما كان (cc عند -O0).
    let on_windows = cfg!(windows);
    let override_cc = native_compiler_override();
    let override_is_clang = matches!(
        override_cc.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("clang")
    );
    let clang_status = if on_windows && (override_cc.is_none() || override_is_clang) {
        if program_available("clang") {
            ClangStatus::Available
        } else {
            ClangStatus::Missing
        }
    } else {
        ClangStatus::Missing
    };
    let mut choice =
        select_native_compiler(on_windows, clang_status, override_cc.as_deref());
    if choice.fallback_notice {
        eprintln!("{}", CLANG_MISSING_NOTICE);
    }
    // تحقق من وجود المترجم المختار أولا.
    if !program_available(&choice.program) {
        if choice.program == "clang" {
            // سباق نادر (اختفى بين الفحص والاستدعاء):
            // رجوع تلقائي إلى cc عند -O0.
            choice = select_native_compiler(
                on_windows,
                ClangStatus::Failed,
                override_cc.as_deref(),
            );
            eprintln!("{}", build_retry_log_line("clang-unavailable", 1, CLANG_FAILED_NOTICE));
        } else {
            return Err(RioError::new(
                ErrorKind::Io,
                format!(
                    "المترجم {} غير موجود — لا يمكن بناء ثنائي أصلي. {}",
                    choice.program,
                    cc_install_hint()
                ),
                0,
                0,
            ));
        }
    }
    let out_arg = out_path.to_string_lossy().to_string();
    let builder_engine = std::env::current_exe()
        .map(|exe| {
            format!(
                "-DNV_BUILDER_ENGINE=\"{}\"",
                exe.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
            )
        })
        .unwrap_or_default();
    // محاولة البناء؛ وإن فشل clang على ويندوز فمحاولة
    // واحدة أخيرة بـcc عند -O0 (رجوع تلقائي إلزامي
    // §88 شرط 2 — ولا يفشل بناء مستخدم أبدا بسبب
    // غياب clang أو فشله؛ وGCC لا يعمل أبدا عند -O2).
    let mut retried = false;
    let mut oom_stage = 0u32;
    let mut retry_attempt = 0u32;
    let output = loop {
        let mut cc_cmd = std::process::Command::new(&choice.program);
        if choice.windows_target {
            // clang عبر LLVM يستهدف MSVC افتراضيا؛
            // ومكتبات نيفا (-lm -lpthread و.res) ABI
            // MinGW — فالهدف هنا إلزامي وإلا ربط
            // مكتبات خاطئة (§88 شرط 4).
            cc_cmd.arg("--target=x86_64-pc-windows-gnu");
        }
        if !builder_engine.is_empty() {
            cc_cmd.arg(&builder_engine);
        }
        cc_cmd
            // الافتراضي على ويندوز clang عند -O2
            // (اجتماع 73 §88: التكافؤ الكامل اجتاز
            // تحت clang عند -O2 بـ75/75 تشغيلا نظيفا
            // مقابل انهيار GCC ‏13/25‏)؛ و-O0 تبقى
            // البديل الآمن (رجوع تلقائي + NIVA_CC=cc).
            .arg(choice.opt);
        if choice.program != "clang" {
            for arg in oom_retry_args(oom_stage) {
                cc_cmd.arg(arg);
            }
        }
        cc_cmd
            // gnu11 لا c11 الصارم (اجتماع 35 §50): يفتح
            // إعلانات memmem وstrcasestr على ماك (clang
            // يخفيها تحت __STRICT_ANSI__ مع c11)؛ والنظام
            // أخضر كما كان (_GNU_SOURCE معرّف أصلا).
            .arg("-std=gnu11")
            .arg("-fwrapv")
            .arg("-fno-strict-aliasing")
            .arg("-o")
            .arg(&out_arg)
            .arg(&prog_c)
            .arg(&rt_c)
            .arg(&std_c)
            .arg(&net_c);
        if let Some(res) = &res_arg {
            cc_cmd.arg(res);
        }
        let run = cc_cmd
            .arg("-lm")
            .arg("-lpthread")
            .output();
        match run {
            Ok(o) if o.status.success() => break o,
            Ok(o) if choice.program == "clang" && on_windows && !retried => {
                choice = select_native_compiler(
                    on_windows,
                    ClangStatus::Failed,
                    override_cc.as_deref(),
                );
                retry_attempt += 1;
                eprintln!("{}", build_retry_log_line("clang-failed", retry_attempt, CLANG_FAILED_NOTICE));
                retried = true;
                let _ = o;
                continue;
            }
            Ok(o)
                if choice.program != "clang"
                    && oom_stage < 3
                    && String::from_utf8_lossy(&o.stderr).contains("out of memory") =>
            {
                oom_stage += 1;
                retry_attempt += 1;
                let detail = match oom_stage {
                    1 => "ggc=2/256 inline=limited",
                    2 => "ggc=2/256 inline=limited opt=-O1",
                    _ => "ggc=2/256 opt=-O0",
                };
                eprintln!("{}", build_retry_log_line("compiler-out-of-memory", retry_attempt, detail));
                continue;
            }
            Ok(o) => break o,
            Err(e) if choice.program == "clang" && on_windows && !retried => {
                choice = select_native_compiler(
                    on_windows,
                    ClangStatus::Failed,
                    override_cc.as_deref(),
                );
                retry_attempt += 1;
                eprintln!("{}", build_retry_log_line("clang-spawn-error", retry_attempt, CLANG_FAILED_NOTICE));
                retried = true;
                let _ = e;
                continue;
            }
            Err(e) => {
                return Err(RioError::new(
                    ErrorKind::Io,
                    format!("تعذر تشغيل المترجم {}: {}", choice.program, crate::error::io_error_arabic(&e)),
                    0,
                    0,
                ));
            }
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let mut translated: Vec<String> = Vec::new();
        for line in stderr.lines() {
            translate_cc_line(line, &mut translated);
        }
        // احفظ السجل الخام للتشخيص (لا يُعرض).
        let log_path = tmp.join("cc-سجل.txt");
        let _ = std::fs::write(&log_path, &stderr);
        let mut msg = String::from("فشل بناء الثنائي الأصلي");
        if !translated.is_empty() {
            msg.push_str(": ");
            msg.push_str(&translated.join("؛ "));
        }
        // ضمّن أول سطور السجل الخام في الرسالة نفسها:
        // عدّاء CI بلا cc عامل يفشل بسطر «ملف أو مجلد
        // غير موجود» بلا أي سبب ظاهر، ومسار ملف مؤقت
        // يختفي مع المجلد — فالسبب يجب أن يظهر في
        // سجلات CI نفسها. الترجمة العربية أولا، والسجل
        // الخام (إنجليزي المترجم) تشخيص فقط بعده.
        let log_lines: Vec<&str> = stderr.lines().collect();
        if !log_lines.is_empty() {
            msg.push_str("\nسجل المترجم:");
            let shown = log_lines.len().min(30);
            for l in &log_lines[..shown] {
                msg.push('\n');
                msg.push_str(l);
            }
            if log_lines.len() > shown {
                msg.push_str(&format!(
                    "\n… ({} سطرا أخرى في السجل)",
                    log_lines.len() - shown
                ));
            }
        }
        msg.push_str(&format!(
            "\n(سجل البناء الكامل في {})",
            log_path.display()
        ));
        return Err(RioError::new(ErrorKind::Runtime, msg, 0, 0));
    }
    // تنظيف المؤقت (أبقِ سجل cc عند الفشل فقط).
    let _ = std::fs::remove_dir_all(&tmp);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(out_path, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::NATIVE_UTF8_MANIFEST;

    #[test]
    fn t0019() {
        assert!(
            NATIVE_UTF8_MANIFEST.contains("activeCodePage"),
            "got: {}",
            NATIVE_UTF8_MANIFEST
        );
        assert!(
            NATIVE_UTF8_MANIFEST.contains(">UTF-8<"),
            "got: {}",
            NATIVE_UTF8_MANIFEST
        );
        assert!(
            NATIVE_UTF8_MANIFEST.contains("manifestVersion=\"1.0\""),
            "got: {}",
            NATIVE_UTF8_MANIFEST
        );
    }
}

/// اختبارات اختيار المترجم (اجتماع 73 §88 شرط 8):
/// الدالة نقية فتُختبر على كل منصة بلا ويندوز —
/// clang موجود، وغائب، وموجود لكنه فشل، والتجاوز.
#[cfg(test)]
mod native_compiler_tests {
    use super::{native_compiler_override_from, select_native_compiler, ClangStatus};

    #[test]
    fn t1231() {
        assert_eq!(
            native_compiler_override_from(Some("/tmp/evil-cc".to_string()), false),
            None
        );
        assert_eq!(
            native_compiler_override_from(Some(" clang ".to_string()), true),
            Some("clang".to_string())
        );
        assert_eq!(native_compiler_override_from(Some("  ".to_string()), true), None);
    }


    #[test]
    fn t0020() {
        let c = select_native_compiler(true, ClangStatus::Available, None);
        assert_eq!(c.program, "clang", "got: {:?}", c);
        assert_eq!(c.opt, "-O2", "got: {:?}", c);
        assert!(c.windows_target, "got: {:?}", c);
        assert!(!c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0021() {
        let c = select_native_compiler(true, ClangStatus::Missing, None);
        assert_eq!(c.program, "cc", "got: {:?}", c);
        assert_eq!(c.opt, "-O0", "got: {:?}", c);
        assert!(!c.windows_target, "got: {:?}", c);
        assert!(c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0022() {
        let c = select_native_compiler(true, ClangStatus::Failed, None);
        assert_eq!(c.program, "cc", "got: {:?}", c);
        assert_eq!(c.opt, "-O0", "got: {:?}", c);
        assert!(!c.windows_target, "got: {:?}", c);
        assert!(c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0023() {
        let c = select_native_compiler(true, ClangStatus::Available, Some("cc"));
        assert_eq!(c.program, "cc", "got: {:?}", c);
        assert_eq!(c.opt, "-O0", "got: {:?}", c);
        assert!(!c.windows_target, "got: {:?}", c);
        assert!(!c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0024() {
        let c = select_native_compiler(true, ClangStatus::Missing, Some("clang"));
        assert_eq!(c.program, "clang", "got: {:?}", c);
        assert_eq!(c.opt, "-O2", "got: {:?}", c);
        assert!(c.windows_target, "got: {:?}", c);
        assert!(!c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0025() {
        let c = select_native_compiler(true, ClangStatus::Available, Some("gcc"));
        assert_eq!(c.program, "gcc", "got: {:?}", c);
        assert_eq!(c.opt, "-O0", "got: {:?}", c);
        assert!(!c.windows_target, "got: {:?}", c);
        assert!(!c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0026() {
        let c = select_native_compiler(false, ClangStatus::Available, None);
        assert_eq!(c.program, "cc", "got: {:?}", c);
        assert_eq!(c.opt, "-O0", "got: {:?}", c);
        assert!(!c.windows_target, "got: {:?}", c);
        assert!(!c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0027() {
        let c = select_native_compiler(false, ClangStatus::Missing, Some("clang"));
        assert_eq!(c.program, "clang", "got: {:?}", c);
        assert_eq!(c.opt, "-O0", "got: {:?}", c);
        assert!(!c.windows_target, "got: {:?}", c);
        assert!(!c.fallback_notice, "got: {:?}", c);
    }

    #[test]
    fn t0028() {
        let c = select_native_compiler(true, ClangStatus::Available, Some("   "));
        assert_eq!(c.program, "clang", "got: {:?}", c);
        assert_eq!(c.opt, "-O2", "got: {:?}", c);
        let c = select_native_compiler(true, ClangStatus::Available, Some(""));
        assert_eq!(c.program, "clang", "got: {:?}", c);
    }
}

/// اختبارات صيغة windres (اجتماع 80 §95): الدالة
/// نقية فتُختبر على كل منصة بلا ويندوز — الصيغة المثبتة
/// حيا حرفيا `--input-format=rc -i <rc>
/// --output-format=coff -o <res>`.
#[cfg(test)]
mod manifest_windres_tests {
    use super::windres_args;
    use std::path::Path;

    #[test]
    fn t0029() {
        let args = windres_args(Path::new("/tmp/niva.rc"), Path::new("/tmp/niva.res"));
        assert_eq!(args.len(), 6, "got: {:?}", args);
        assert_eq!(args[0], "--input-format=rc", "got: {:?}", args);
        assert_eq!(args[1], "-i", "got: {:?}", args);
        assert_eq!(args[2], "/tmp/niva.rc", "got: {:?}", args);
        assert_eq!(args[3], "--output-format=coff", "got: {:?}", args);
        assert_eq!(args[4], "-o", "got: {:?}", args);
        assert_eq!(args[5], "/tmp/niva.res", "got: {:?}", args);
    }

    #[test]
    fn t0030() {
        let args = windres_args(
            Path::new("/tmp/بناء/niva.rc"),
            Path::new("/tmp/بناء/niva.res"),
        );
        assert_eq!(args.len(), 6, "got: {:?}", args);
        assert_eq!(args[2], "/tmp/بناء/niva.rc", "got: {:?}", args);
        assert_eq!(args[5], "/tmp/بناء/niva.res", "got: {:?}", args);
    }
}

#[cfg(test)]
mod build_retry_tests {
    use super::{build_retry_log_line, oom_retry_args};

    #[test]
    fn oom_retry_stages_downgrade_progressively() {
        assert_eq!(
            oom_retry_args(0),
            &["--param=ggc-min-expand=10", "--param=ggc-min-heapsize=1024"]
        );
        assert!(oom_retry_args(1).contains(&"--param=ggc-min-heapsize=256"));
        assert!(oom_retry_args(1).contains(&"-fno-inline-small-functions"));
        assert!(!oom_retry_args(1).iter().any(|a| a.starts_with("-O")));
        assert_eq!(oom_retry_args(2).last(), Some(&"-O1"));
        assert_eq!(oom_retry_args(3).last(), Some(&"-O0"));
    }

    #[test]
    fn retry_log_line_names_reason_and_attempt() {
        assert_eq!(
            build_retry_log_line("compiler-out-of-memory", 2, "ggc=2/256 opt=-O1"),
            "NIVA-BUILD-RETRY reason=compiler-out-of-memory attempt=2 ggc=2/256 opt=-O1"
        );
    }
}
