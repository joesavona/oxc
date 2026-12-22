//! Consumers such as accessibility checks need to distinguish displayed children
//! from JSX used to set up a render or decide which branch to take.

use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, JSXChild, Statement};
use oxc_parser::Source;
use oxc_span::{GetSpan, SourceType};

#[test]
fn tsrx_visits_only_possible_render_outputs_in_source_order() {
    let source = r"<>
        @{ const unused = <Setup />; <One /> }
        @if (test(<Condition />)) { <Two /> } @else if (other) { <Three /> } @else { <Four /> }
        @for (const x of xs; key choose(<Key />)) { <Five /> } @empty { <Six /> }
        @switch (n) { @case 1: { <Seven /> <Eight /> } @default: { <Nine /> } }
        @try { <Ten /> } @pending { <Eleven /> } @catch { <Twelve /> }
    </>";
    let allocator = Allocator::default();
    let parsed = Source::from_str(source, SourceType::tsrx(), &allocator).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Statement::TSRXElementStatement(stmt) = &parsed.program.body[0] else { panic!() };
    let Expression::JSXFragment(fragment) = &stmt.element else { panic!() };
    let mut outputs = vec![];
    for expr in fragment.children.iter().filter_map(JSXChild::as_tsrx_expression) {
        expr.any_render_output(|child| {
            outputs.push(child.span().source_text(parsed.program.source_text));
            false
        });
    }
    assert_eq!(
        outputs,
        [
            "<One />",
            "<Two />",
            "<Three />",
            "<Four />",
            "<Five />",
            "<Six />",
            "<Seven />",
            "<Eight />",
            "<Nine />",
            "<Ten />",
            "<Eleven />",
            "<Twelve />"
        ]
    );
}
