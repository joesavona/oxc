import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { transformSync } from "oxc-transform-react";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

import { compile } from "../react/index.mjs";
import { load } from "./runtime.mjs";

test("React Compiler optimizes the lowered component and React renders each branch", async (t) => {
  const source = readFileSync(new URL("./fixtures/inventory.tsrx", import.meta.url), "utf8");
  const { code } = compile(source, "inventory.tsrx");
  const js = transformSync("inventory.tsx", code, {
    reactCompiler: { reportCompilationOutcomes: true },
  });
  assert.deepEqual(js.errors, []);
  assert.deepEqual(
    js.compilationOutcomes.map((o) => o.kind),
    ["compiled"],
  );

  const { Inventory } = await load(t, js.code);
  const render = (status, rows = []) =>
    renderToStaticMarkup(createElement(Inventory, { status, rows }));
  assert.equal(render(-1), "<p>Offline</p>");
  assert.equal(render(0), "<p>Loading</p>");
  assert.equal(render(1), "<ul><li>No rows</li></ul>");
  assert.equal(
    render(1, [
      { id: 7, title: "One" },
      { id: 3, title: "<two>" },
    ]),
    '<ul><li data-id="7">1. One</li><li data-id="3">2. &lt;two&gt;</li></ul>',
  );
});

test("the key reads the enclosing binding even when body setup shadows it", async (t) => {
  const source = `
    export const rows = (id, data, log) => <ul>@for (const row of data; key (log.push("key"), id + row.id)) {
      log.push("body");
      const { id } = row;
      const $getKey1 = "unrelated";
      const details = { id };
      @if (id) { const id = "nested"; <li {id} title={details.id}>{$getKey1}</li> }
    }</ul>;
  `;
  const { code } = compile(source, "rows.tsrx");
  const js = transformSync("rows.tsx", code, { reactCompiler: false });
  assert.deepEqual(js.errors, []);
  const { rows } = await load(t, js.code);
  const log = [];
  const [child] = rows("outer:", [{ id: "inner" }], log).props.children;
  assert.deepEqual(log, ["body", "key"]);
  assert.equal(child.key, "outer:inner");
  assert.equal(child.props.id, "nested");
  assert.equal(child.props.title, "inner");
  assert.equal(child.props.children, "unrelated");
});

test("direct eval in the key and body sees its respective bindings", async (t) => {
  const source = `
    export const rows = id => <ul>@for (const row of [1]; key eval("id")) {
      const id = "inner";
      <li>{eval("id")}</li>
    }</ul>;
  `;
  const { code } = compile(source, "eval.tsrx");
  const js = transformSync("eval.tsx", code, { reactCompiler: false });
  assert.deepEqual(js.errors, []);
  const { rows } = await load(t, js.code);
  const [child] = rows("outer").props.children;
  assert.equal(child.key, "outer");
  assert.equal(child.props.children, "inner");
});
