use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::error::RioResult;
use crate::vm::{CompiledProgram, Instr, Vm};

pub const MAIN_UNIT: &str = "main";
pub const NO_CODE_LINE_POLICY: &str = "nearest-after";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineEntry {
    pub unit: String,
    pub pc: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Default)]
pub struct LineTable {
    entries: Vec<LineEntry>,
}

impl LineTable {
    pub fn from_compiled(compiled: &CompiledProgram) -> Self {
        let mut entries = Vec::new();
        push_unit(&mut entries, MAIN_UNIT, &compiled.code);
        let mut names: Vec<&String> = compiled.functions.keys().collect();
        names.sort();
        for name in names {
            push_unit(&mut entries, name, &compiled.functions[name].code);
        }
        let mut ids: Vec<&u64> = compiled.closures.keys().collect();
        ids.sort();
        for id in ids {
            push_unit(
                &mut entries,
                &format!("closure#{}", id),
                &compiled.closures[id].code,
            );
        }
        Self { entries }
    }

    pub fn entries(&self) -> &[LineEntry] {
        &self.entries
    }

    pub fn units(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for entry in &self.entries {
            if seen.insert(entry.unit.clone()) {
                out.push(entry.unit.clone());
            }
        }
        out
    }

    pub fn source_at(&self, unit: &str, pc: usize) -> Option<(usize, usize)> {
        self.entries
            .iter()
            .find(|entry| entry.unit == unit && entry.pc == pc)
            .map(|entry| (entry.line, entry.column))
    }

    pub fn bytecode_at(&self, line: usize) -> Vec<&LineEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.line == line)
            .collect()
    }

    pub fn executable_lines(&self) -> BTreeSet<usize> {
        self.entries.iter().map(|entry| entry.line).collect()
    }

    pub fn is_executable_line(&self, line: usize) -> bool {
        self.entries.iter().any(|entry| entry.line == line)
    }

    pub fn resolve_breakpoint(&self, requested_line: usize) -> Option<usize> {
        self.executable_lines()
            .into_iter()
            .find(|line| *line >= requested_line)
    }
}

fn push_unit(entries: &mut Vec<LineEntry>, unit: &str, code: &[Instr]) {
    for (pc, instr) in code.iter().enumerate() {
        entries.push(LineEntry {
            unit: unit.to_string(),
            pc,
            line: instr.line,
            column: instr.col,
        });
    }
}

pub fn editor_column(line_text: &str, byte_offset: usize) -> Option<usize> {
    if byte_offset > line_text.len() || !line_text.is_char_boundary(byte_offset) {
        return None;
    }
    Some(line_text[..byte_offset].chars().count() + 1)
}

pub fn byte_offset(line_text: &str, column: usize) -> Option<usize> {
    if column == 0 {
        return None;
    }
    let mut count = 0usize;
    for (offset, _) in line_text.char_indices() {
        count += 1;
        if count == column {
            return Some(offset);
        }
    }
    if column == count + 1 {
        return Some(line_text.len());
    }
    None
}

pub fn utf16_column(line_text: &str, column: usize) -> Option<usize> {
    let offset = byte_offset(line_text, column)?;
    Some(
        line_text[..offset]
            .chars()
            .map(|c| c.len_utf16())
            .sum::<usize>()
            + 1,
    )
}

pub fn byte_column(line_text: &str, column: usize) -> Option<usize> {
    byte_offset(line_text, column).map(|offset| offset + 1)
}

pub fn visual_column_rtl(line_text: &str, column: usize) -> Option<usize> {
    if column == 0 {
        return None;
    }
    let chars: Vec<char> = line_text.chars().collect();
    if column > chars.len() + 1 {
        return None;
    }
    let has_ltr = chars
        .iter()
        .any(|c| c.is_ascii_alphanumeric() || ('\u{00C0}'..='\u{024F}').contains(c));
    if has_ltr {
        return None;
    }
    Some(chars.len() + 2 - column)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepCommand {
    Continue,
    StepInto,
    StepOver,
    StepOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Breakpoint,
    Step,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopRecord {
    pub reason: StopReason,
    pub line: usize,
    pub column: usize,
    pub pc: usize,
    pub depth: usize,
    pub function_name: String,
}

#[derive(Debug, Clone, Copy)]
struct PendingStep {
    command: StepCommand,
    start_line: usize,
    start_depth: usize,
    started: bool,
}

pub struct DebugSession {
    requested: BTreeMap<usize, Option<usize>>,
    breakpoints: BTreeSet<usize>,
    stops: Vec<StopRecord>,
    pending: Option<PendingStep>,
    breakpoint_keys: Vec<(usize, usize, String)>,
    on_stop: Option<Box<dyn FnMut(&StopRecord) -> StepCommand>>,
}

impl DebugSession {
    pub fn new(table: &LineTable, requested_lines: &[usize]) -> Self {
        let mut requested = BTreeMap::new();
        let mut breakpoints = BTreeSet::new();
        for line in requested_lines {
            let resolved = table.resolve_breakpoint(*line);
            if let Some(resolved_line) = resolved {
                breakpoints.insert(resolved_line);
            }
            requested.insert(*line, resolved);
        }
        Self {
            requested,
            breakpoints,
            stops: Vec::new(),
            pending: None,
            breakpoint_keys: Vec::new(),
            on_stop: None,
        }
    }

    pub fn set_initial_command(&mut self, command: StepCommand) {
        self.pending = match command {
            StepCommand::Continue | StepCommand::StepOut => None,
            StepCommand::StepInto | StepCommand::StepOver => Some(PendingStep {
                command,
                start_line: 0,
                start_depth: 0,
                started: false,
            }),
        };
    }

    pub fn set_on_stop<F>(&mut self, callback: F)
    where
        F: FnMut(&StopRecord) -> StepCommand + 'static,
    {
        self.on_stop = Some(Box::new(callback));
    }

    pub fn requested_resolutions(&self) -> &BTreeMap<usize, Option<usize>> {
        &self.requested
    }

    pub fn resolved_breakpoints(&self) -> &BTreeSet<usize> {
        &self.breakpoints
    }

    pub fn stops(&self) -> &[StopRecord] {
        &self.stops
    }

    pub fn on_instruction(
        &mut self,
        pc: usize,
        line: usize,
        column: usize,
        depth: usize,
        function_name: &str,
    ) {
        let key = (line, depth, function_name.to_string());
        self.breakpoint_keys.retain(|(key_line, key_depth, key_frame)| {
            depth > *key_depth
                || (depth == *key_depth
                    && (function_name != key_frame.as_str() || line == *key_line))
        });
        let breakpoint_hit =
            self.breakpoints.contains(&line) && !self.breakpoint_keys.contains(&key);
        let step_hit = match self.pending {
            None => false,
            Some(pending) if !pending.started => true,
            Some(pending) => match pending.command {
                StepCommand::Continue => false,
                StepCommand::StepInto => line != pending.start_line,
                StepCommand::StepOver => {
                    depth <= pending.start_depth && line != pending.start_line
                }
                StepCommand::StepOut => depth < pending.start_depth,
            },
        };
        if !breakpoint_hit && !step_hit {
            return;
        }
        let record = StopRecord {
            reason: if breakpoint_hit {
                StopReason::Breakpoint
            } else {
                StopReason::Step
            },
            line,
            column,
            pc,
            depth,
            function_name: function_name.to_string(),
        };
        if self.breakpoints.contains(&line) && !self.breakpoint_keys.contains(&key) {
            self.breakpoint_keys.push(key);
        }
        self.stops.push(record.clone());
        self.pending = None;
        let command = match self.on_stop.as_mut() {
            Some(callback) => callback(&record),
            None => StepCommand::Continue,
        };
        if command != StepCommand::Continue {
            self.pending = Some(PendingStep {
                command,
                start_line: line,
                start_depth: depth,
                started: true,
            });
        }
    }
}

pub fn compile_source(source: &str) -> RioResult<CompiledProgram> {
    let tokens = crate::lexer::tokenize(source)?;
    let program = crate::parser::Parser::new(tokens).parse_program()?;
    let mut analyzer = crate::semantic::SemanticAnalyzer::new();
    analyzer.analyze_program(&program)?;
    crate::vm::Compiler::compile_program(&program)
}

pub fn run_compiled(
    compiled: CompiledProgram,
    session: Rc<RefCell<DebugSession>>,
) -> (String, RioResult<()>) {
    crate::network::set_network_allowed(false);
    crate::processes::set_process_policy(
        std::path::PathBuf::new(),
        false,
        std::path::PathBuf::new(),
    );
    let mut vm = Vm::new(compiled, std::path::PathBuf::new());
    vm.debug_session = Some(session);
    match vm.run() {
        Ok(()) => (vm.output.clone(), Ok(())),
        Err(error) => (vm.output.clone(), Err(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::{tokenize, TokenKind};

    const PROGRAM: &str = "دالة حساب_المجموع_الكلي(أ، ب):\n    نتيجة = أ + ب\n    ارجع نتيجة\n\n# تعليق بلا كود\nقيمة = حساب_المجموع_الكلي(٢، ٣)؛ اطبع قيمة\nاطبع قيمة + ١\n";

    fn session_with_commands(
        requested: &[usize],
        commands: Vec<StepCommand>,
    ) -> Rc<RefCell<DebugSession>> {
        let compiled = compile_source(PROGRAM).unwrap();
        let table = LineTable::from_compiled(&compiled);
        let mut session = DebugSession::new(&table, requested);
        let mut queue = commands.into_iter();
        session.set_on_stop(move |_| queue.next().unwrap_or(StepCommand::Continue));
        Rc::new(RefCell::new(session))
    }

    fn run(session: Rc<RefCell<DebugSession>>) -> String {
        let compiled = compile_source(PROGRAM).unwrap();
        let (output, result) = run_compiled(compiled, session);
        assert!(result.is_ok(), "{:?}", result.err());
        output
    }

    #[test]
    fn t0057() {
        let compiled = compile_source(PROGRAM).unwrap();
        let table = LineTable::from_compiled(&compiled);
        assert!(table.units().contains(&MAIN_UNIT.to_string()));
        assert!(table
            .units()
            .contains(&"حساب_المجموع_الكلي".to_string()));
        for entry in table.entries() {
            assert_eq!(
                table.source_at(&entry.unit, entry.pc),
                Some((entry.line, entry.column))
            );
            assert!(table
                .bytecode_at(entry.line)
                .iter()
                .any(|found| found.unit == entry.unit && found.pc == entry.pc));
        }
        assert!(table.is_executable_line(2));
        assert!(table.is_executable_line(6));
        assert!(!table.is_executable_line(4));
        assert!(!table.is_executable_line(5));
        let call_entries = table.bytecode_at(6);
        assert!(call_entries.len() > 1);
        assert!(call_entries
            .iter()
            .any(|entry| entry.unit == MAIN_UNIT));
    }

    #[test]
    fn t0058() {
        assert_eq!(NO_CODE_LINE_POLICY, "nearest-after");
        let compiled = compile_source(PROGRAM).unwrap();
        let table = LineTable::from_compiled(&compiled);
        assert_eq!(table.resolve_breakpoint(4), Some(6));
        assert_eq!(table.resolve_breakpoint(5), Some(6));
        assert_eq!(table.resolve_breakpoint(6), Some(6));
        assert_eq!(table.resolve_breakpoint(7), Some(7));
        assert_eq!(table.resolve_breakpoint(8), None);
        assert_eq!(table.resolve_breakpoint(99), None);
    }

    #[test]
    fn t0059() {
        let line = "سلام";
        assert_eq!(editor_column(line, 0), Some(1));
        assert_eq!(editor_column(line, 2), Some(2));
        assert_eq!(editor_column(line, 4), Some(3));
        assert_eq!(editor_column(line, 1), None);
        assert_eq!(byte_offset(line, 1), Some(0));
        assert_eq!(byte_offset(line, 2), Some(2));
        assert_eq!(byte_offset(line, 3), Some(4));
        assert_eq!(byte_column(line, 2), Some(3));
        assert_eq!(utf16_column(line, 2), Some(2));
        assert_eq!(utf16_column(line, 4), Some(4));
        assert_eq!(visual_column_rtl(line, 1), Some(5));
        assert_eq!(visual_column_rtl(line, 2), Some(4));
        assert_eq!(visual_column_rtl(line, 4), Some(2));
        assert_eq!(visual_column_rtl("سلام 1", 1), None);
    }

    #[test]
    fn t0060() {
        let source = "سَلام = ١\n";
        let tokens = tokenize(source).unwrap();
        let ident = tokens
            .iter()
            .find(|token| matches!(token.kind, TokenKind::Ident(_)))
            .unwrap();
        assert_eq!((ident.line, ident.col), (1, 1));
        let equals = tokens
            .iter()
            .find(|token| token.kind == TokenKind::Eq)
            .unwrap();
        assert_eq!(equals.col, 7);
        let line = "سَلام = ١";
        assert_eq!(editor_column(line, 2), Some(2));
        assert_eq!(byte_offset(line, 2), Some(2));
        assert_eq!(byte_offset(line, 3), Some(4));
        assert_eq!(editor_column(line, byte_offset(line, 7).unwrap()), Some(7));
        assert_eq!(utf16_column(line, 7), Some(7));
        let adjacent = "اب";
        assert_eq!(byte_offset(adjacent, 2), Some(2));
        assert_eq!(editor_column(adjacent, 2), Some(2));
    }

    #[test]
    fn t0061() {
        let session = session_with_commands(&[6], vec![StepCommand::Continue]);
        let output = run(session.clone());
        assert_eq!(output, "٥\n٦\n");
        let stops = session.borrow().stops().to_vec();
        assert_eq!(stops.len(), 1);
        assert_eq!(stops[0].line, 6);
        assert_eq!(stops[0].reason, StopReason::Breakpoint);
        assert_eq!(stops[0].function_name, MAIN_UNIT);
    }

    #[test]
    fn t0062() {
        let session = session_with_commands(&[5], vec![StepCommand::Continue]);
        let output = run(session.clone());
        assert_eq!(output, "٥\n٦\n");
        let borrowed = session.borrow();
        assert_eq!(borrowed.requested_resolutions().get(&5), Some(&Some(6)));
        assert_eq!(borrowed.stops().len(), 1);
        assert_eq!(borrowed.stops()[0].line, 6);
    }

    #[test]
    fn t0063() {
        let session = session_with_commands(
            &[6],
            vec![StepCommand::StepInto, StepCommand::Continue],
        );
        let output = run(session.clone());
        assert_eq!(output, "٥\n٦\n");
        let stops = session.borrow().stops().to_vec();
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].line, 6);
        assert_eq!(stops[1].line, 2);
        assert_eq!(stops[1].depth, 1);
        assert_eq!(stops[1].function_name, "حساب_المجموع_الكلي");
        assert_eq!(stops[1].reason, StopReason::Step);
    }

    #[test]
    fn t0064() {
        let session = session_with_commands(
            &[6],
            vec![StepCommand::StepOver, StepCommand::Continue],
        );
        let output = run(session.clone());
        assert_eq!(output, "٥\n٦\n");
        let stops = session.borrow().stops().to_vec();
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].line, 6);
        assert_eq!(stops[1].line, 7);
        assert_eq!(stops[1].depth, 0);
        assert_eq!(stops[1].function_name, MAIN_UNIT);
    }

    #[test]
    fn t0065() {
        let session = session_with_commands(
            &[2],
            vec![StepCommand::StepOver, StepCommand::Continue],
        );
        let output = run(session.clone());
        assert_eq!(output, "٥\n٦\n");
        let stops = session.borrow().stops().to_vec();
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].line, 2);
        assert_eq!(stops[1].line, 3);
        assert_eq!(stops[1].depth, 1);
        assert_eq!(stops[1].function_name, "حساب_المجموع_الكلي");
    }

    #[test]
    fn t0066() {
        let session = session_with_commands(
            &[2],
            vec![StepCommand::StepOut, StepCommand::Continue],
        );
        let output = run(session.clone());
        assert_eq!(output, "٥\n٦\n");
        let stops = session.borrow().stops().to_vec();
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].line, 2);
        assert_eq!(stops[0].function_name, "حساب_المجموع_الكلي");
        assert_eq!(stops[1].line, 6);
        assert_eq!(stops[1].depth, 0);
        assert_eq!(stops[1].function_name, MAIN_UNIT);
    }

    #[test]
    fn t0067() {
        let session = session_with_commands(
            &[6],
            vec![StepCommand::StepInto, StepCommand::StepOver, StepCommand::Continue],
        );
        let debug_output = run(session);
        let (interpreter_output, interpreter_result) =
            crate::run_source_interpreter(PROGRAM);
        assert!(interpreter_result.is_ok());
        assert_eq!(debug_output, interpreter_output);
        let (vm_output, vm_result) = crate::run_source(PROGRAM);
        assert!(vm_result.is_ok());
        assert_eq!(debug_output, vm_output);
    }
}
