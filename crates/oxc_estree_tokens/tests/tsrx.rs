use oxc_allocator::Allocator;
use oxc_ast_visit::utf8_to_utf16::Utf8ToUtf16;
use oxc_estree_tokens::{ESTreeTokenOptionsTS, to_estree_tokens_json, update_tokens};
use oxc_parser::{ParseOptions, Source, config::TokensParserConfig};
use oxc_span::SourceType;

#[test]
fn template_tokens_escape_raw_bodies_and_follow_source_order() {
    let source = r#"const view = <main>
        @for (const { tag = "p" } of ["q"]; key tag) {
            <{tag} {tag}>/* "\n" */<script>"🦀"</script><style></style></{tag}>
        }
    </main>;"#;
    let allocator = Allocator::default();
    let mut parsed = Source::from_str(source, SourceType::tsrx(), &allocator)
        .parse_with_config(ParseOptions::default(), TokensParserConfig);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let spans = Utf8ToUtf16::new(source);
    let tokens = to_estree_tokens_json(
        &parsed.tokens,
        &parsed.program,
        source,
        &spans,
        ESTreeTokenOptionsTS,
    );
    assert!(tokens.contains(r#"/* \"\\n\" */"#), "{tokens}");
    assert!(tokens.contains(r#"\"🦀\""#), "{tokens}");
    assert!(tokens.find(r#"\"p\""#).unwrap() < tokens.find(r#"\"q\""#).unwrap());
    update_tokens(&mut parsed.tokens, &parsed.program, &spans, ESTreeTokenOptionsTS);
    let last = parsed.tokens.last().unwrap();
    assert_eq!(last.end() as usize, source.encode_utf16().count());
}
