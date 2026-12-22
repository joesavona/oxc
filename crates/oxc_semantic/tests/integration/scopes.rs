use oxc_ast::AstKind;
use oxc_semantic::{ScopeFlags, SymbolFlags};

use crate::util::{Expect, SemanticTester};

#[test]
fn test_only_program() {
    let tester = SemanticTester::js("let x = 1;");
    tester.has_root_symbol("x").in_scope(ScopeFlags::Top).test();

    let semantic = tester.build();
    let scopes = semantic.scoping();
    let root = semantic.scoping().root_scope_id();

    // ScopeTree contains a single root scope
    assert_eq!(scopes.scopes_len(), 1);
    assert!(!scopes.scopes_is_empty());

    // Root scope is associated with the Program
    let root_node_id = scopes.get_node_id(root);
    let root_node = semantic.nodes().get_node(root_node_id);
    assert!(matches!(root_node.kind(), AstKind::Program(_)));

    // ancestors
    assert_eq!(scopes.scope_ancestors(root).count(), 1);
    assert!(scopes.scope_parent_id(root).is_none());
}

#[test]
fn test_top_level_strict() {
    // Module with top-level "use strict"
    SemanticTester::js(
        r#"
    "use strict";
    function foo() {
        return 1
    }
    "#,
    )
    .has_root_symbol("foo")
    .in_scope(ScopeFlags::Top | ScopeFlags::StrictMode)
    // .expect(expect_strict)
    .test();

    // Module without top-level "use strict"
    SemanticTester::js(
        r"
    function foo() {
        return 1
    }
    ",
    )
    .has_root_symbol("foo")
    .in_scope(ScopeFlags::Top | ScopeFlags::StrictMode)
    .test();

    // Script with top-level "use strict"
    SemanticTester::js(
        r#"
    "use strict";
    function foo() {
        return 1
    }
    "#,
    )
    .with_script(true)
    .has_root_symbol("foo")
    .in_scope(ScopeFlags::Top | ScopeFlags::StrictMode)
    .test();

    // Script without top-level "use strict"
    SemanticTester::js(
        r"
    function foo() {
        return 1
    }
    ",
    )
    .with_script(true)
    .has_root_symbol("foo")
    .in_scope(ScopeFlags::Top)
    .not_in_scope(ScopeFlags::StrictMode)
    .test();
}

#[test]
fn test_function_level_strict() {
    let tester = SemanticTester::js(
        r#"
    function foo() {
        "use strict";
        let x = 1;
        return x
    }
    "#,
    )
    .with_script(true);

    tester
        .has_some_symbol("x")
        .in_scope(ScopeFlags::StrictMode | ScopeFlags::Function)
        .expect(|(semantic, symbol_id)| -> Result<(), &'static str> {
            let scope_id = semantic.symbol_scope(symbol_id);
            let Some(parent_scope_id) = semantic.scoping().scope_parent_id(scope_id) else {
                return Err("Expected x's scope to have a parent");
            };
            let parent_flags = semantic.scoping().scope_flags(parent_scope_id);
            if parent_flags.contains(ScopeFlags::Top) {
                Ok(())
            } else {
                Err("Expected x to be in a top-level function declaration.")
            }
        })
        .test();
    tester.has_some_symbol("foo").not_in_scope(ScopeFlags::StrictMode).test();
}

#[test]
fn test_switch_case() {
    SemanticTester::js(
        "
            const foo = 1;
            switch (foo) {
                case 1:
                    const foo = 2;
            }
        ",
    )
    .has_root_symbol("foo")
    .has_number_of_references(1)
    .test();
}

#[test]
fn test_function_parameters() {
    let tester = SemanticTester::js(
        "
            const foo = 2;
            const c = 0;
            function func(a = foo, b = c, c = 0) {
                const foo = 0;
            }
        ",
    );

    tester.has_root_symbol("foo").has_number_of_references(1).test();
    // b = c should reference the third parameter, so root symbol `c`` should have 0 reference
    tester.has_root_symbol("c").has_number_of_references(0).test();
}

#[test]
fn test_catch_clause_parameters() {
    SemanticTester::js(
        "
            const a = 0;
            try {
            } catch ({ [a]: b }) {
                const a = 1;
            }
        ",
    )
    .has_root_symbol("a")
    .has_number_of_references(1)
    .test();
}

#[test]
fn test_catch_parameter_redeclaration_reported_once() {
    // The `let` clashes with both the hoisted `var` and the catch parameter.
    let tester = SemanticTester::js("try {} catch (e) { var e; let e; }");
    assert_eq!(tester.build_with_errors().diagnostics.len(), 1);
}

#[test]
fn test_enums() {
    let test = SemanticTester::ts(
        "
        enum A {
            X,
            Y,
            Z
        }",
    );
    test.has_root_symbol("A").contains_flags(SymbolFlags::RegularEnum).test();
    test.has_some_symbol("X").contains_flags(SymbolFlags::EnumMember).test();

    let semantic = test.build();
    let program = semantic
        .nodes()
        .iter()
        .find(|node| matches!(node.kind(), AstKind::Program(_)))
        .expect("No program node found");
    assert_eq!(program.scope_id(), semantic.scoping().root_scope_id());

    let (enum_node, enum_decl) = semantic
        .nodes()
        .iter()
        .find_map(|node| {
            let e = node.kind().as_ts_enum_declaration()?;
            Some((node, e))
        })
        .expect("Expected TS test case to have an enum declaration for A.");

    assert_eq!(
        enum_node.scope_id(),
        program.scope_id(),
        "Expected `enum A` to be created in the top-level scope."
    );
    let enum_body_scope_id = enum_decl.body.scope_id.get().expect("Enum body has no scope id");
    assert_ne!(
        enum_node.scope_id(),
        enum_body_scope_id,
        "Enum body nodes should contain the scope ID they create, not the scope ID they're created in."
    );
    assert_eq!(enum_decl.body.members.len(), 3);
}

#[test]
fn var_hoisting() {
    SemanticTester::js(
        "
            try {} catch (e) {
                var e = 0;
            }
        ",
    )
    .has_root_symbol("e")
    // `e` was hoisted to the top scope so the symbol's scope is also the top scope
    .in_scope(ScopeFlags::Top)
    .test();
}

#[test]
fn test_ts_conditional_types() {
    SemanticTester::ts("type A<T> = T extends string ? T : false;")
        .has_some_symbol("T")
        .has_number_of_references(2)
        .test();

    // Conditional types create a new scope after check_type.
    SemanticTester::ts(
        "type S<A> = A extends (infer B extends number ? string : never) ? B : false;",
    )
    .has_some_symbol("B")
    .has_number_of_references(1)
    .test();

    // Inferred type parameter is only available within true branch
    SemanticTester::ts("type S<A> = A extends infer R ? never : R")
        .has_some_symbol("R")
        .has_number_of_references(0)
        .test();
}

#[test]
fn test_eval() {
    let direct_evals = ["eval('')", "function foo() { eval('') }"];
    for code in direct_evals {
        let tester = SemanticTester::js(code);
        let semantic = tester.build();
        assert!(semantic.scoping().root_scope_flags().contains_direct_eval());
    }

    let indirect_evals = [
        "eval?.('')",
        "(0, eval)('')",
        "const myEval = eval; myEval('')",
        "const obj = { eval }; obj.eval('x + y')",
    ];
    for code in indirect_evals {
        let tester = SemanticTester::js(code);
        let semantic = tester.build();
        assert!(!semantic.scoping().root_scope_flags().contains_direct_eval());
    }
}

#[test]
fn template_key_and_fallback_resolve_against_different_scopes() {
    use oxc_span::{GetSpan, SourceType};

    let source = r#"
        const item = rows;
        const i = 0;
        const label = prefix;
        const view = <ul title="🦀">
            @for (const { item } of item; index i; key item.id + label + i) {
                const label = item.name;
                <Row label={label} index={i} />
            } @empty { <Fallback value={item} index={i} /> }
            <After value={item} />
        </ul>;
    "#;
    let tester = SemanticTester::new(source, SourceType::tsrx());
    let semantic = tester.build();
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let node = nodes
        .iter()
        .find_map(|node| match node.kind() {
            AstKind::TSRXForExpression(node) => Some(node),
            _ => None,
        })
        .unwrap();
    let iteration = &node.iteration;
    let key = iteration.key.as_ref().unwrap().span();

    // A downstream compiler can label exactly the authored key, even with
    // non-ASCII source preceding it and a fallback after it.
    assert_eq!(key.source_text(source), "item.id + label + i");
    let fallback = node.empty.as_ref().unwrap();
    assert_eq!(node.span.end, fallback.span.end);
    assert_eq!(iteration.body.setup.len(), 1);
    assert!(iteration.body.render.is_some());

    let id = iteration.scope_id.get().unwrap();
    let item = scoping.get_binding(id, "item".into()).unwrap();
    let index = iteration.index.as_ref().unwrap().symbol_id.get().unwrap();
    let outer_item = scoping.get_root_binding("item".into()).unwrap();
    let outer_index = scoping.get_root_binding("i".into()).unwrap();
    let starts = |symbol| {
        let mut offsets = scoping
            .get_resolved_references(symbol)
            .map(|r| nodes.get_node(r.node_id()).span().start as usize)
            .collect::<Vec<_>>();
        offsets.sort_unstable();
        offsets
    };
    let pos = |text: &str| source.find(text).unwrap();
    assert_eq!(starts(item), [key.start as usize, pos("item.name")]);
    assert_eq!(starts(index), [pos("i) {"), pos("i} />")]);
    assert_eq!(starts(outer_item), [pos("item; index"), pos("item} index"), pos("item} />")]);
    // Setup declarations do not capture names in the header.
    let outer_label = scoping.get_root_binding("label".into()).unwrap();
    let body_label = scoping.get_binding(iteration.body.scope_id(), "label".into()).unwrap();
    assert_eq!(starts(outer_label), [pos("label + i")]);
    assert_eq!(starts(body_label), [pos("label} index")]);
    assert_eq!(starts(outer_index), [pos("i} /> }")]);
    assert_eq!(
        scoping.scope_parent_id(fallback.body.scope_id.get().unwrap()),
        scoping.scope_parent_id(id)
    );
}

#[test]
fn template_tag_and_shorthand_resolve_inside_the_render_block() {
    use oxc_span::SourceType;

    let source = "
        const Tag = fallback;
        const view = <main>
            @for (const Tag of tags; index row) {
                <{Tag} {row}>
                    <script>Tag[row];</script>
                    <style>Tag { color: red }</style>
                    /* Tag[row] */
                </{Tag}>
            }
        </main>;
    ";
    let tester = SemanticTester::new(source, SourceType::tsrx());
    let semantic = tester.build();
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let iteration = nodes.iter().find_map(|n| n.kind().as_tsrx_for_iteration()).unwrap();
    let outer_tag = scoping.get_root_binding("Tag".into()).unwrap();
    assert_eq!(scoping.get_resolved_references(outer_tag).count(), 0);
    let tag = scoping.get_binding(iteration.scope_id(), "Tag".into()).unwrap();
    let row = iteration.index.as_ref().unwrap().symbol_id();
    let references = |symbol| {
        scoping
            .get_resolved_references(symbol)
            .map(|r| {
                nodes.get_node(r.node_id()).kind().as_identifier_reference().unwrap().span.start
                    as usize
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(references(tag), [source.find("Tag}").unwrap(), source.rfind("Tag}").unwrap()]);
    assert_eq!(references(row), [source.find("row}").unwrap()]);
    let raw = nodes
        .iter()
        .filter_map(|n| n.kind().as_tsrx_raw_text())
        .map(|text| {
            assert_eq!(text.value, text.span.source_text(source));
            text.value.as_str()
        })
        .collect::<Vec<_>>();
    assert_eq!(raw, ["Tag[row];", "Tag { color: red }"]);
}

#[test]
fn template_branches_preserve_source_and_binding_identity() {
    use oxc_ast::ast::TSRXIfAlternate;
    use oxc_span::SourceType;
    let source = r#"
        function Status(value) @{
            const label = "🦀";
            @try {
                @if (value.visible) { const value = label; <i>{value}</i> }
                @else if (value.ready) { @{ <b>{value}</b> } }
                @else {}
            } @pending {
                @switch (value.kind) {
                    @case "a": { const value = "a"; <u>{value}</u> }
                    @default: { <p>{value}</p> }
                }
            } @catch ({value = retry, log = label}: Error, retry) {
                const label = value;
                <button onClick={retry}>{value}</button>
            }
        }"#;
    let tester = SemanticTester::new(source, SourceType::tsrx());
    let semantic = tester.build();
    let scopes = semantic.scoping();
    let nodes = semantic.nodes();
    // Check where each use resolves, including after a sibling shadows it.
    for (reference, declaration) in [
        ("value.visible", "value)"),
        ("label; <", "label ="),
        ("value}</i>", "value = label"),
        ("value}</b>", "value)"),
        ("value.kind", "value)"),
        ("value}</u>", "value = \"a\""),
        ("value}</p>", "value)"),
        ("value}</button>", "value = retry"),
        ("retry}", "retry)"),
        ("retry, log", "retry)"),
        ("label}: Error", "label ="),
    ] {
        let start = source.find(reference).unwrap();
        let id = nodes
            .iter()
            .find_map(|node| match node.kind() {
                AstKind::IdentifierReference(n) if n.span.start as usize == start => {
                    n.reference_id.get()
                }
                _ => None,
            })
            .unwrap();
        let symbol = scopes.get_reference(id).symbol_id().unwrap();
        assert_eq!(
            scopes.symbol_span(symbol).start as usize,
            source.find(declaration).unwrap(),
            "{reference}"
        );
    }
    let function = nodes
        .iter()
        .find_map(|n| if let AstKind::Function(f) = n.kind() { Some(f) } else { None })
        .unwrap();
    assert!(function.body.as_ref().unwrap().as_tsrx_function_body().is_some());
    assert!(scopes.get_binding(function.scope_id.get().unwrap(), "label".into()).is_some());
    let branch = nodes
        .iter()
        .find_map(|n| if let AstKind::TSRXIfExpression(b) = n.kind() { Some(b) } else { None })
        .unwrap();
    let clause = branch.alternate.as_ref().unwrap();
    assert!(clause.span.source_text(source).starts_with("@else if"));
    let TSRXIfAlternate::If(next) = &clause.body else { panic!() };
    assert!(next.span.source_text(source).starts_with("if (value.ready)"));
}

#[test]
fn template_boundaries_confine_declarations_and_jumps() {
    for (source, errors) in [
        ("function f(x) @{ const x = 0; }", true),
        ("function f(x) @{ @{ const x = 0; } }", false),
        ("@try {} @catch(e, e) {}", true),
        ("@try {} @catch(e, reset) {const reset = 1;}", true),
        ("@try {} @catch(e, reset) {@{const reset = 1;}}", false),
        ("out: while (ok) { use(@if(ok) { break out; }); }", true),
        ("@if(ok) { out: while (ok) { break out; } }", false),
        ("@{ var x; }", true),
        ("function f() @{ var x; @{ function g(){ var x; } } }", false),
    ] {
        let tester = SemanticTester::new(source, oxc_span::SourceType::tsrx());
        assert_eq!(!tester.build_with_errors().diagnostics.is_empty(), errors, "{source}");
    }
}
