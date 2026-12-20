use crate::react_compiler_hir::{
    EvaluationOrder, InstructionKind, InstructionValue, ReactiveFunction, ReactiveInstruction,
    ReactiveScopeBlock, ReactiveTerminal, ReactiveTerminalStatement, ReactiveValue, RfFeatures,
    environment::Environment,
};

use super::visitors::ReactiveFunctionVisitor;

pub fn scan_reactive_features<'a>(
    func: &ReactiveFunction<'a>,
    env: &Environment<'a>,
) -> RfFeatures {
    let mut state = State::default();
    Scanner(env).visit_block(&func.body, &mut state);
    state.features
}

struct Scanner<'e, 'a>(&'e Environment<'a>);

#[derive(Default)]
struct State {
    features: RfFeatures,
    in_scope: bool,
}

impl<'a> ReactiveFunctionVisitor<'a> for Scanner<'_, 'a> {
    type State = State;

    fn env(&self) -> &Environment<'a> {
        self.0
    }

    fn visit_scope(&self, scope: &ReactiveScopeBlock<'a>, state: &mut State) {
        if state.features.contains(RfFeatures::HAS_SCOPES) {
            state.features.insert(RfFeatures::HAS_MULTI_SCOPES);
        }
        state.features.insert(RfFeatures::HAS_SCOPES);
        let was_in_scope = std::mem::replace(&mut state.in_scope, true);
        self.traverse_scope(scope, state);
        state.in_scope = was_in_scope;
    }

    fn visit_terminal(&self, stmt: &ReactiveTerminalStatement<'a>, state: &mut State) {
        if stmt.label.is_some() || matches!(stmt.terminal, ReactiveTerminal::Label { .. }) {
            state.features.insert(RfFeatures::HAS_LABELS);
        }
        match &stmt.terminal {
            ReactiveTerminal::Break { .. } | ReactiveTerminal::Continue { .. } => {
                state.features.insert(RfFeatures::HAS_BREAK_OR_CONTINUE);
            }
            ReactiveTerminal::Return { .. } if state.in_scope => {
                state.features.insert(RfFeatures::HAS_EARLY_RETURNS_IN_SCOPE);
            }
            _ => {}
        }
        self.traverse_terminal(stmt, state);
    }

    fn visit_instruction(&self, instruction: &ReactiveInstruction<'a>, state: &mut State) {
        self.visit_value(instruction.id, &instruction.value, state);
    }

    fn visit_value(&self, id: EvaluationOrder, value: &ReactiveValue<'a>, state: &mut State) {
        let ReactiveValue::Instruction(instr) = value else {
            self.traverse_value(id, value, state);
            return;
        };
        // Instruction operands cannot contribute structural features.
        match instr {
            InstructionValue::Destructure { .. } => {
                state.features.insert(RfFeatures::HAS_DESTRUCTURING)
            }
            InstructionValue::StartMemoize { .. } => {
                state.features.insert(RfFeatures::HAS_START_MEMOIZE)
            }
            InstructionValue::DeclareContext { lvalue, .. }
                if matches!(
                    lvalue.kind,
                    InstructionKind::HoistedConst
                        | InstructionKind::HoistedLet
                        | InstructionKind::HoistedFunction
                ) =>
            {
                state.features.insert(RfFeatures::HAS_HOISTED_CTX);
            }
            InstructionValue::StoreContext { .. } if state.in_scope => {
                state.features.insert(RfFeatures::HAS_HOISTED_CTX)
            }
            _ => {}
        }
    }
}
