import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { compile as reference } from "@tsrx/react";
import { Parser } from "acorn";
import { transformSync } from "oxc-transform-react";

import { compile, lower, parseSync } from "../react/index.mjs";

const fixtures = fileURLToPath(new URL("./fixtures/", import.meta.url));
const upstream = fileURLToPath(
  new URL("../tests/fixtures/scoped-styles/", import.meta.resolve("@tsrx/core")),
);

for (const dir of [fixtures, upstream]) {
  const files = readdirSync(dir, { recursive: true })
    .filter((f) => f.endsWith(".tsrx"))
    .sort();
  assert.ok(files.length);
  for (const file of files) {
    test(`${dir === upstream ? "published" : "local"} / ${file}`, () => {
      const source = readFileSync(join(dir, file), "utf8");
      const { frontend, virtualModules, ...actual } = compile(source, file);
      const { errors, ...expected } = reference(source, file);
      assert.deepEqual(errors, []);
      assert.equal(virtualModules.size, 0);
      assert.ok(frontend.program);
      assert.deepEqual(actual, expected, "TSX, CSS, hashes and source maps");
      const js = transformSync("result.tsx", actual.code, { reactCompiler: false });
      assert.deepEqual(js.errors, []);
    });
  }
}

test("lowering consumes an editable native AST with Acorn disabled", (t) => {
  const source =
    "/* unchanged input */ export const A = () => <b>@if (enabled) { <i {title}/> }</b>";
  const unavailable = new Error("Acorn disabled");
  t.mock.method(Parser.prototype, "parse", () => {
    throw unavailable;
  });
  assert.throws(() => reference(source, "a.tsrx"), /Acorn disabled/);
  const frontend = parseSync(source);
  const condition = frontend.program.body[0].declaration.declarations[0].init.body.children[0];
  assert.equal(condition.type, "TSRXIfExpression");
  condition.test.name = "ready";
  condition.consequent.render.openingElement.attributes[0].argument.name = "caption";
  const edited = structuredClone(frontend);
  const { code } = lower(frontend, source, "a.tsrx");
  assert.match(code, /ready/);
  assert.match(code, /title=\{caption\}/);
  assert.deepEqual(frontend, edited);
});

test("outer item resolves in iterable and @empty, inner item in key and body", () => {
  const source =
    "/* 🌍 */\r\nexport const Card = (item) => <p>@for (const item of item; key item) { <b>{item}</b> } @empty { <i>{item}</i> }</p>";
  const { semantic, program } = parseSync(source);
  const loop = program.body[0].declaration.declarations[0].init.body.children[0];
  assert.equal(source.slice(loop.empty.start, loop.empty.end), "@empty { <i>{item}</i> }");
  const [outer, inner] = semantic.symbols
    .filter((s) => s.name === "item")
    .sort((a, b) => a.range[0] - b.range[0]);
  const starts = (symbol) => symbol.references.map((r) => r.range[0]).sort((a, b) => a - b);
  assert.equal(semantic.scopes[inner.scope].parent, outer.scope);
  assert.deepEqual(starts(outer), [loop.iteration.iterable.start, source.lastIndexOf("item")]);
  assert.deepEqual(starts(inner), [loop.iteration.key.start, source.indexOf("{item}") + 1]);
});

test("for-in and C-style loops are invalid in TSRX templates", () => {
  for (const head of ["const key in obj", "let i=0;i<3;i++"]) {
    const source = `const List = () => <ul>@for (${head}) { <li/> }</ul>`;
    assert.throws(() => parseSync(source));
    assert.throws(() => reference(source, "x.tsrx"), /supports.*for\.\.\.of/);
  }
});

test("async iteration parses but is rejected by the React target", () => {
  const source =
    "const List = async () => <ul>@for await (const item of stream) { <li>{item}</li> }</ul>";
  const frontend = parseSync(source);
  assert.equal(
    frontend.program.body[0].declarations[0].init.body.children[0].iteration.await,
    true,
  );
  const diagnostic = /React TSRX does not support .for await\.\.\.of/;
  assert.throws(() => lower(frontend, source, "x.tsrx"), diagnostic);
  assert.throws(() => reference(source, "x.tsrx"), diagnostic);
});

test("React Compiler directives remain a directive prologue in the function scope", () => {
  const source = 'export function App() @{ "use memo"; const v = read(); <i>{v}</i> }';
  const { code, frontend } = compile(source, "app.tsrx");
  const body = frontend.program.body[0].declaration.body.body[0];
  assert.equal(body.type, "TSRXFunctionBody");
  assert.equal(body.directives[0].directive, "use memo");
  assert.equal(code, reference(source, "app.tsrx").code);
  const js = transformSync("app.tsx", code, {
    reactCompiler: { compilationMode: "annotation", reportCompilationOutcomes: true },
  });
  assert.deepEqual(js.errors, []);
  assert.equal(js.compilationOutcomes.at(-1).kind, "compiled");
});

test("platform defines fold value reads and preserve assignment targets", () => {
  const source = `
    export function write(object) {
      import.meta.env.platform.web = !import.meta.env.platform.ios;
      [import.meta.env.platform.android] = [import.meta.env.platform.android];
      for (import.meta.env.platform.ios of object) object[import.meta.env.platform.web] = 1;
      import.meta.env.platform.android++;
      delete import.meta.env.platform.web;
    }
  `;
  const { code } = compile(source, "writes.tsrx", { platform: "web" });
  assert.match(code, /platform\.web = !false/);
  assert.match(code, /platform\.android\] = \[false\]/);
  assert.match(code, /object\[true\] = 1/);
  assert.deepEqual(transformSync("writes.tsx", code, { reactCompiler: false }).errors, []);
});
