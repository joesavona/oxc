//! Export an authored TSRX program and its scope graph to a JavaScript consumer.
//! Spans in both outputs are half-open UTF-16 ranges into the original source.

use std::{
    collections::BTreeMap,
    io::{self, Write},
    process::ExitCode,
};

use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_ast_visit::utf8_to_utf16::Utf8ToUtf16;
use oxc_parser::Source;
use oxc_semantic::{ScopeId, Semantic, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::reference::ReferenceId;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if let Err(error) = export() {
        let _ = writeln!(io::stderr().lock(), "{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn export() -> io::Result<()> {
    let allocator = Allocator::default();
    let parsed =
        Source::read_from_reader(io::stdin().lock(), SourceType::tsrx(), &allocator)?.parse();
    let mut program = parsed.program;
    let source = program.source_text;
    if let Some(error) = parsed.diagnostics.into_iter().next() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            error.render_with_source_code(source),
        ));
    }
    let offsets = Utf8ToUtf16::new(source);
    let range = |mut span: Span| {
        if let Some(mut converter) = offsets.converter() {
            converter.convert_span(&mut span);
        }
        [span.start, span.end]
    };
    let comments: Vec<_> = program
        .comments
        .iter()
        .map(|comment| {
            let [start, end] = range(comment.span);
            json!({
                "start": start, "end": end,
                "type": if comment.is_block() { "Block" } else { "Line" },
                "value": comment.content_span().source_text(source),
            })
        })
        .collect();
    let semantics = scope_graph(&analyze(&program)?, range);
    offsets.convert_program(&mut program);
    writeln!(
        io::stdout().lock(),
        r#"{{"program":{},"comments":{},"semantic":{semantics}}}"#,
        program.to_estree_json(true, false),
        json!(comments)
    )
}

fn analyze<'a>(program: &'a Program<'a>) -> io::Result<Semantic<'a>> {
    let result = SemanticBuilder::new_compiler().with_build_nodes(true).build(program);
    if let Some(error) = result.diagnostics.into_iter().next() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            error.render_with_source_code(program.source_text),
        ));
    }
    Ok(result.semantic)
}

fn scope_graph(semantic: &Semantic<'_>, range: impl Fn(Span) -> [u32; 2]) -> Value {
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let scopes: Vec<_> = scoping
        .scope_descendants_from_root()
        .map(|id| {
            json!({
                "id": id.index(),
                "parent": scoping.scope_parent_id(id).map(ScopeId::index),
                "range": range(nodes.get_node(scoping.get_node_id(id)).span()),
                "flags": scoping.scope_flags(id).bits(),
            })
        })
        .collect();
    let reference = |id| {
        let reference = scoping.get_reference(id);
        let node = nodes.get_node(reference.node_id());
        json!({"range": range(node.span()), "scope": node.scope_id().index(), "flags": reference.flags().bits()})
    };
    let refs = |ids: &[ReferenceId]| ids.iter().copied().map(reference).collect::<Vec<_>>();
    let symbols: Vec<_> = scoping
        .symbol_ids()
        .map(|id| {
            json!({
                "id": id.index(),
                "name": scoping.symbol_name(id),
                "scope": scoping.symbol_scope_id(id).index(),
                "range": range(scoping.symbol_span(id)),
                "flags": scoping.symbol_flags(id).bits(),
                "references": refs(scoping.get_resolved_reference_ids(id)),
            })
        })
        .collect();
    let unresolved: BTreeMap<_, _> = scoping
        .root_unresolved_references()
        .iter()
        .map(|(name, ids)| (name.as_str(), refs(ids)))
        .collect();
    json!({"scopes": scopes, "symbols": symbols, "unresolved": unresolved})
}
