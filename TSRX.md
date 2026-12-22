# Reading TSRX before lowering

In [Inventory](examples/tsrx/tests/fixtures/inventory.tsrx), `id` appears in a
destructuring pattern, in a template key, and in an attribute. A compiler can
ask Oxc which binding the key reads and underline that exact use.

```tsx
@for (const { id, title } of rows; index i; key id) {
  const label = (i + 1) + ". " + title;
  <li data-id={id}>{label}</li>
} @empty {
  <li>No rows</li>
}
```

The parser produces a `TSRXForExpression`. Its `iteration.key` is an identifier
at UTF-16 offsets 290–292 in Inventory. That reference resolves to the binding
at 256–258. The row and index are visible in the key and the body. The body
has its own scope for `label`. The empty clause has a sibling scope where
none of those locals are visible.

## Try the frontend

Use `SourceType::tsrx()` in Rust, or `{ lang: 'tsrx' }` in the Node parser.
This explicitly selects the TypeScript, JSX, and ES module grammars plus the
TSRX productions. Filename inference is unchanged. The text in
`<p>@if (x) {x}</p>` still follows ordinary JSX rules in a TSX file.

To see how a Rust consumer can diagnose an unstable key, run the
[semantic example](crates/oxc_semantic/examples/tsrx.rs).

```sh
cargo run --locked -p oxc_semantic --example tsrx
```

The [React example](examples/tsrx/README.md) also returns the original
ESTree, comments, scopes, symbols, and resolved references alongside the
lowered TSX, CSS, and source maps. It includes an execution test that runs
Oxc React Compiler and renders the result.

## What the parser preserves

The grammar baseline is the published @tsrx/core 0.13.3 with @tsrx/react
0.5.21. The following nodes are available to Rust visitors and ESTree
consumers. Each node has a span in the original file.

| Authored syntax                                     | What a compiler can read                                                                                                                                                               |
| --------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `@{ … }` as a value or child                        | `TSRXCodeBlock` owns a scoped `TSRXRenderBlock`, with setup statements and an optional final render.                                                                                   |
| `function f() @{ … }` and arrow or method shorthand | `TSRXFunctionBody` holds the directive prologue, setup, and render in the parameter scope. Use `FunctionBody::as_tsrx_function_body()`. The sole statement slot carries the shorthand. |
| `@if`, `@else if`, `@else`                          | `TSRXIfExpression` holds the test and consequent. A `TSRXElseClause` spans the whole alternate, including its keyword.                                                                 |
| `@for`, `@for await`, `@empty`                      | `TSRXForExpression`, `TSRXForIteration`, and `TSRXEmptyClause` retain the async flag, binding pattern, iterable, index, key, and fallback.                                             |
| `@switch`, `@case`, `@default`                      | `TSRXSwitchExpression` and `TSRXSwitchCase` preserve arm order. Each scoped `TSRXCaseBlock` retains the interleaving of setup statements and render children.                          |
| `@try`, `@pending`, `@catch`                        | `TSRXTryExpression`, `TSRXPendingClause`, and `TSRXCatchClause` distinguish loading and error handling. The typed error and reset bindings share a scope with the `TSRXCatchBody`.     |
| Bare element statement                              | `TSRXElementStatement` preserves a grammar distinction. `<a/>(x)` contains two statements. `(<a/>)(x)` calls the element.                                                              |
| Dynamic tags and shorthand props                    | `TSRXDynamicName` retains both opening and closing expressions. `TSRXShorthandAttribute` keeps the property name separate from its renameable reference.                               |
| Raw elements and template comments                  | `TSRXStyleElement` retains the stylesheet and its apply attributes. `TSRXScriptElement` retains script text. `TSRXRawText` and `TSRXTemplateComment` retain verbatim bytes.            |
| Lexical modules and imports from bindings           | `TSRXModuleDeclaration` and its `TSModuleBlock` preserve nested module scopes. The source of a `TSRXImportDeclaration` is a reference that resolves through Oxc's symbol table.        |

In `<section>@if (ready) { <Report/> }</section>`, a visitor sees a
`JSXElement` containing a `TSRXIfExpression`. Its consequent renders
another `JSXElement`. This naming rule also applies outside JSX children,
so `const view = @if (ready) { <Report/> }` has the same conditional node.

Definitions are in [tsrx.rs](crates/oxc_ast/src/ast/tsrx.rs),
[tsrx_elements.rs](crates/oxc_ast/src/ast/tsrx_elements.rs), and
[tsrx_modules.rs](crates/oxc_ast/src/ast/tsrx_modules.rs). Ordinary TypeScript
types, patterns, expressions, and platform flag reads use their existing
nodes. For example, a flag accessed through a member expression can be
inspected before platform specialization.

## Boundary with a build toolchain

Oxc parses the source once. TSRX productions call the existing expression,
statement, binding, type, and JSX parsers. Rust spans remain byte offsets.
UTF-16 conversion, token export, and source printing visit fields in lexical
order. Name resolution can use a different order. In particular it resolves
the iterable in the enclosing scope before entering an iteration.

The Rust printer can emit TSRX from the tree. In the JS printer, use
`{ tsrx: true }` to retain parentheses and statement boundaries required by
the grammar. The formatter preserves template layout, applies the configured
line endings, and formats the surrounding TypeScript.

The frontend stops at syntax and binding analysis. Runtime decisions belong
to the consuming compiler. For example, Oxc retains style text and its span
so a CSS parser can report an error at the authored location. It leaves the
control-flow graph absent for raw TSRX. Serializing pending, success, and
error paths into one path would give a misleading graph.

Run the stock transformer and React Compiler after target-specific lowering.
The source can then be processed as TSX, including compression, mangling,
and declaration emit. See the example for its choices about asynchronous
server rendering and linking lexical modules.

## Upstream review

The public API cost is the addition of variants to exhaustive enums,
including Expression, Statement, JSXChild, Declaration, ModuleDeclaration,
and AstKind. Opting out protects existing source syntax. Downstream Rust
matches and typed ESTree consumers will still see the added variants when
they upgrade.

Review the schema and [scope assertions](crates/oxc_semantic/tests/integration/scopes.rs)
first. Then review the [parser](crates/oxc_parser/src/jsx/tsrx.rs), paying
particular attention to the transition back to JSX text after a closing
brace and automatic semicolon insertion before a tag or regex. The visitor,
builder, traversal, and raw-transfer changes follow from that schema. The
downstream React example can be reviewed separately.
