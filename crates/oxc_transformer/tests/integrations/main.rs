mod comments;
mod enum_eval;
mod es_target;
mod helper_call;
mod needs_transform;
mod runtime_helpers;
mod source_map;
mod targets;

use std::path::Path;

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_diagnostics::Diagnostics;
use oxc_parser::Source;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};

/// # Panics
/// Panics if there are parse errors.
pub fn codegen(source_text: &str, source_type: SourceType) -> String {
    let allocator = Allocator::default();
    let ret = Source::from_str(source_text, source_type, &allocator).parse();
    assert!(ret.diagnostics.is_empty());
    Codegen::new()
        .with_options(CodegenOptions { single_quote: true, ..CodegenOptions::default() })
        .build(&ret.program)
        .code
}

pub(crate) fn test(source_text: &str, options: &TransformOptions) -> Result<String, Diagnostics> {
    test_with_source_type(source_text, SourceType::default(), options)
}

pub(crate) fn test_with_source_type(
    source_text: &str,
    source_type: SourceType,
    options: &TransformOptions,
) -> Result<String, Diagnostics> {
    let allocator = Allocator::default();
    let ret = Source::from_str(source_text, source_type, &allocator).parse();
    let mut program = ret.program;
    let scoping = SemanticBuilder::new().build(&program).semantic.into_scoping();
    let ret = Transformer::new(&allocator, Path::new(""), options)
        .build_with_scoping(scoping, &mut program);
    if !ret.diagnostics.is_empty() {
        return Err(ret.diagnostics);
    }
    let code = Codegen::new()
        .with_options(CodegenOptions { single_quote: true, ..CodegenOptions::default() })
        .build(&program)
        .code;
    Ok(code)
}

#[test]
fn rejecting_unlowered_tsrx_preserves_the_program() {
    let allocator = Allocator::default();
    let source = "const view: View = <p>@for (const x of xs; key x.id) { <Row /> }</p>;";
    let mut program = Source::from_str(source, SourceType::tsrx(), &allocator).parse().program;
    let scoping = SemanticBuilder::new().build(&program).semantic.into_scoping();
    let scope_count = scoping.scopes_len();
    let original = Codegen::new().build(&program).code;

    let result =
        Transformer::new(&allocator, Path::new("view.tsrx"), &TransformOptions::enable_all())
            .build_with_scoping(scoping, &mut program);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.scoping.scopes_len(), scope_count);
    assert_eq!(Codegen::new().build(&program).code, original);
}
