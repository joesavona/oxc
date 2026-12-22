//! A downstream diagnostic using the authored key and its resolved symbol.
//! Run `cargo run -p oxc_semantic --example tsrx -- [path]`.
#![expect(clippy::print_stdout)]

use std::{env, error::Error, fs};

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_diagnostics::OxcDiagnostic;
use oxc_parser::Source;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType};

fn main() -> Result<(), Box<dyn Error>> {
    let source = match env::args_os().nth(1) {
        Some(path) => fs::read_to_string(path)?,
        None => "const view = <ul>\n  @for (const row of rows; index i; key i) {\n    <li>{row.name}</li>\n  }\n</ul>;".to_owned(),
    };
    let allocator = Allocator::default();
    let parsed = Source::from_str(&source, SourceType::tsrx(), &allocator).parse();
    if let Some(error) = parsed.diagnostics.into_iter().next() {
        return Err(error.render_with_source_code(&source).into());
    }
    let result = SemanticBuilder::new_compiler().with_build_nodes(true).build(&parsed.program);
    if let Some(error) = result.diagnostics.into_iter().next() {
        return Err(error.render_with_source_code(&source).into());
    }

    let semantic = result.semantic;
    for node in semantic.nodes().iter() {
        let AstKind::TSRXForExpression(node) = node.kind() else { continue };
        let Some(key) = &node.iteration.key else { continue };
        let Some(index) = &node.iteration.index else { continue };
        let Some(id) = key.get_identifier_reference() else { continue };
        let reference = semantic.scoping().get_reference(id.reference_id());
        if reference.symbol_id() == Some(index.symbol_id()) {
            let warning = OxcDiagnostic::warn("Reordering the rows changes this key")
                .with_label(key.span())
                .with_help("Use a stable identifier from the row.");
            println!("{}", warning.render_with_source_code(&source));
        }
    }
    Ok(())
}
