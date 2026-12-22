# Lower native TSRX to React

[Inventory](tests/fixtures/inventory.tsrx) renders a keyed list. You can inspect
each key and its binding before generating React code. In the example,
`id` in `key id` refers to a destructured row field. Its scope covers the
loop body. The `@empty` clause belongs to the enclosing scope.

## Try it locally

Use the repo's Rust toolchain and Node 24 or newer. Point npm at your internal mirror.
Run these commands from the repository root.

```sh
cargo build --locked -p oxc_semantic --example tsrx_frontend --features oxc_ast_visit/serialize
npm ci --prefix examples/tsrx --registry="${YARN_NPM_REGISTRY_SERVER:?Set the internal mirror URL}" --ignore-scripts --no-audit --no-fund
node examples/tsrx/compile.mjs examples/tsrx/tests/fixtures/inventory.tsrx --include-frontend
npm --prefix examples/tsrx test
```

The CLI writes JSON to stdout. `code` contains TSX for a JSX transform such
as OXC React Compiler. The result also includes `css`, `cssHash`, `map`, and
any `virtualModules`. Pass `--platform web|ios|android` to specialize platform
flags. Exact reads such as `import.meta.env.platform.web` in the remaining
code become booleans. Computed access and writes to the environment object
still use the host's runtime environment. `--include-frontend` adds the original tree, comments and scope graph.
To read the generated component, pipe the JSON to `jq -r .code`.
Set `OXC_TSRX_FRONTEND` if the executable is outside `target/debug/examples`.

The generated modules use React and, as needed, helpers from `@tsrx/react`.
Declare those dependencies in the consuming app. To resolve helpers from
`@tsrx/react-runtime`, declare that runtime and pass `{ runtimeImports: "direct" }`
to the API. The [execution test](tests/render.test.mjs) shows how to run OXC
React Compiler on the TSX and render the resulting JavaScript.

## Use the authored tree

For syntax traversal from JavaScript, the local
[oxc-parser binding](../../napi/parser/README.md#experimental-tsrx) accepts
`lang: "tsrx"` and exposes a typed `Visitor`. The example frontend also
returns the scope graph so you can resolve references before lowering.

This snippet runs as an ES module from the repository root.

```js
import { lower, parseSync } from "./examples/tsrx/react/index.mjs";

const source = "const list = @for (const item of items; key item.id) { <li/> }";
const frontend = parseSync(source);
const loop = frontend.program.body[0].declarations[0].init;
const key = loop.iteration.key;
const item = frontend.semantic.symbols.find((s) =>
  s.references.some(({ range }) => range[0] === key.object.start),
);
console.log(loop.type, source.slice(key.start, key.end)); // TSRXForExpression item.id
console.log(item.references); // includes the read of item in the key

const { code } = lower(frontend, source, "list.tsrx");
```

`program` is the native AST's ESTree serialization. AST spans, scope ranges,
declaration ranges and reference ranges are all half-open UTF-16 offsets that
work with `String.slice`. Each symbol has its declaring scope ID and resolved
references. Unresolved references are grouped by name. A compiler pass can
edit a node and pass the result to `lower`. The scope graph describes the input
at parse time and stays unchanged through lowering. If a pass changes bindings
or moves a node between scopes, update its semantic information before lowering.

## Where the backend begins

The Rust frontend parses and resolves names once. The example transfers the
result to Node over a pipe. The adapter copies the tree so platform
specialization, TSRX analysis, style extraction and React lowering can run
without modifying the caller's tree. The original source supplies positions,
comment layout and source map contents.

The example pins `@tsrx/core` 0.13.3 and `@tsrx/react` 0.5.21. The latter
ships its AST transform as an internal module. Its only import site is
[transform.mjs](react/transform.mjs). Check this path when upgrading. This
backend exposes runtime compilation in strict mode. The editor's error
recovery and Volar mappings are outside its API.

Template loops accept `for...of`. The default target preserves the pinned
React compiler’s diagnostic for async iteration.

### Preserving the scope of a loop key

```tsrx
const list = <ul>@for (const row of rows; key id) {
  const id = row.id;
  <li>{id}</li>
}</ul>;
```

The key reads the outer `id`. The child reads the local `id`, initialized
from `row.id`. The pinned TSRX React compiler can move the key expression
inside the local's scope.
When OXC's resolved references show a possible capture, the backend emits a
closure around the key in the iteration scope. Branches inside the body call
that closure when React needs the key. Local names and evaluation order stay
intact. The authored AST keeps the original key expression.

## Async iteration on the server

[Feed](tests/server/feed.tsrx) renders an async source, assigns each row a
key and awaits a label for it. Try the example with the server target enabled.

```sh
node examples/tsrx/compile.mjs examples/tsrx/tests/server/feed.tsrx --async-server
```

The equivalent API option is `{ asyncServer: true }`. This is a local target
decision for async React server code. It leaves the AST and synchronous loops
unchanged.

- Native `for await` evaluates the source once. The next pull happens after
  the current row's setup, key and rendered value have settled. A row failure
  closes the iterator before the error propagates.
- When the loop occurs in a function parameter default, initialization
  stays synchronous. The default produces a fragment whose children resolve
  asynchronously in React's server renderer. A row failure then propagates
  through React when the fragment renders.
- Indexes start at zero. Destructuring defaults can read the index. `@empty`
  runs once if a source finishes normally without yielding an item. Its
  bindings are outside the iteration scope.
- Each item goes through the existing React keyed-row lowering using a
  one-element input. This allocates temporary arrays and a callback per row.
- The component buffers its output until iteration finishes, so use a finite
  source. Memory grows with the rendered list. React renders descendant
  components separately. This option adds no per-row HTML streaming,
  cancellation protocol or client-side polyfill.

The [server tests](tests/async-server.test.mjs) check pull order with a blocked
row, cleanup after rejection, nested loops, React server output and source
maps back to the directive, key and fallback.

## Emitting lexical submodules

```tsrx
module counter {
  export let count = 0
  export function increment() { count++ }
}
import { count, increment } from counter
```

The frontend keeps two distinct nodes. In `TSRXModuleDeclaration`, the name
`counter` binds in the enclosing scope and the body has its own strict module
scope. In `TSRXImportDeclaration`, the identifier after `from` resolves to
that binding. This also works with forward references and shadowed names.
Ambient modules and `namespace` declarations keep their TypeScript AST.

The pinned React compiler has no runtime lowering for these nodes. This
example makes an explicit backend choice. Each submodule becomes a separate
ES module compiled for the same target. Naming it `server` confers no
security boundary or RPC behavior. Keep server secrets out of a client build.

Write the main output alongside the `.tsx` files in `virtualModules`. The
generated imports use sibling `.js` paths so they resolve after TSX emission.
Original external imports still resolve relative to the entry's directory.
A quoted submodule matches static imports and re-exports of its string name.
Its spelling is never interpreted as an output path.

Submodule names must be unique within a lexical scope. Separate blocks do
not merge. Imports remain live ES bindings. An unused submodule is not executed. Each submodule declares its own dependencies. An implicit capture
of an outer variable produces an error at that reference, following the
isolation rule in the published Ripple backend. See the
[linking and execution tests](tests/modules.test.mjs).

Run JavaScript optimization and declaration emit on the **lowered files**.
OXC compression, dead-code elimination and mangling preserve raw TSRX. The
single-file declaration emitter reports a diagnostic on raw TSRX.

## Verification

[Tests](tests/lowering.test.mjs) compare generated TSX, CSS, hashes and
source maps against the pinned compiler, including its published fixtures. The
[grammar matrix](tests/grammar.test.mjs) checks interactions with ordinary JS
and TS, including automatic semicolon insertion before a tag or a regex.
One test disables Acorn, edits a native node and checks that the edit reaches
the output while the input tree stays intact. The
[execution test](tests/render.test.mjs) checks that OXC React Compiler
optimizes Inventory and verifies the rendered HTML for all four states.
