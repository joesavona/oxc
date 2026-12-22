import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { SourceMap } from "node:module";
import { join } from "node:path";
import test from "node:test";
import { pathToFileURL } from "node:url";

import { transformSync } from "oxc-transform-react";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { compile, lower, parseSync } from "../react/index.mjs";
import { splitModules } from "../react/modules.mjs";

// Exercise the paths as emitted, including the NodeNext .tsx → .js mapping.
async function execute(t, output) {
  const dir = mkdtempSync(join(import.meta.dirname, "modules-"));
  t.after(() => rmSync(dir, { recursive: true }));
  for (const [filename, { code }] of [["entry.tsx", output], ...output.virtualModules]) {
    const js = transformSync(filename, code);
    assert.deepEqual(js.errors, [], filename + "\n" + code);
    writeFileSync(join(dir, filename.replace(/\.tsx$/, ".js")), js.code);
  }
  return import(pathToFileURL(join(dir, "entry.js")));
}

test("submodules link by resolved symbol, including forward and shadowed references", async (t) => {
  const source = `
    // 🪴
    import { value, bump } from service;
    module state { export const value = -1; }
    export module service {
      import * as inner from state;
      module state {
        // This comment belongs to the inner state file.
        export let value = 0;
        export const bump = () => ++value;
      }
      import { value as count } from state;
      export { count as value };
      export const bump = inner.bump;
    }
    module unused { throw new Error("unreferenced"); }
    export { value, bump };
  `;
  const frontend = parseSync(source);
  const original = structuredClone(frontend);
  const { program, semantic, comments } = frontend;
  const state = semantic.symbols.filter((symbol) => symbol.name === "state");
  assert.equal(state.length, 2);
  assert.notEqual(state[0].scope, state[1].scope);
  assert.deepEqual(state.map((s) => s.references.length).sort(), [0, 2]);

  const programs = splitModules(program, "entry.tsrx", semantic, comments);
  assert.equal(programs.get("entry.tsrx").comments.length, 1);
  for (const file of programs.values()) {
    for (const { start, end } of file.comments) assert.ok(start >= file.start && end <= file.end);
  }
  const output = lower(frontend, source, "entry.tsrx");
  assert.equal(output.virtualModules.size, 4);
  assert.deepEqual(frontend, original);
  const entry = await execute(t, output);
  assert.equal(entry.value, 0);
  entry.bump();
  assert.equal(entry.value, 1);
  assert.equal(entry.service.value, 1);
});

test("dotted, quoted and namespace-local modules lower to ordinary ESM and TS", async (t) => {
  const output = compile(
    `
    export module A.B { export default 7; }
    module "../../outside" { export default 8; }
    module "empty";
    import quoted from "../../outside";
    namespace App {
      export module settings { export const theme = "sun"; }
      import { theme } from settings;
      export const props = { theme };
      export function echo(theme) { return theme; }
    }
    export const theme$module = "night";
    export { App, quoted };
  `,
    "entry.tsrx",
  );
  for (const name of output.virtualModules.keys()) {
    assert.match(name, /^entry\.tsrx\.module-\d+\.tsx$/);
  }
  const { A, App, quoted, theme$module } = await execute(t, output);
  assert.equal(A.B.default, 7);
  assert.equal(quoted, 8);
  assert.deepEqual(App.props, { theme: "sun" });
  assert.equal(App.settings.theme, "sun");
  assert.equal(App.echo(42), 42);
  assert.equal(theme$module, "night");
});

test("a component in an extracted module renders and maps to its authored file", async (t) => {
  const source = `
    export namespace UI {
      module Controls {
        export function Button({children}) @{ <button>{children}</button> }
      }
      import { Button } from Controls;
      export function View({visible}) @{
        @if (visible) { <Button>Open</Button> }
      }
    }
  `;
  const output = compile(source, "entry.tsrx");
  const [controls] = output.virtualModules.values();
  assert.deepEqual(controls.map.sources, ["entry.tsrx"]);
  assert.deepEqual(controls.map.sourcesContent, [source]);
  const lines = controls.code.split("\n");
  const line = lines.findIndex((s) => s.includes("function Button"));
  const entry = new SourceMap(controls.map).findEntry(line, lines[line].indexOf("Button"));
  const authored = source.split("\n");
  assert.equal(
    entry.originalLine,
    authored.findIndex((s) => s.includes("function Button")),
  );
  assert.equal(entry.originalColumn, authored[entry.originalLine].indexOf("Button"));
  const {
    UI: { View },
  } = await execute(t, output);
  assert.equal(
    renderToStaticMarkup(createElement(View, { visible: true })),
    "<button>Open</button>",
  );
  assert.equal(renderToStaticMarkup(createElement(View, { visible: false })), "");
});

test("hoisting a namespace import preserves module evaluation order", async (t) => {
  const output = compile(
    `
    module state { export const events = []; }
    module first { import {events} from state; events.push("first"); }
    module second { import {events} from state; events.push("second"); }
    import {} from first;
    namespace N { import {} from second; }
    import {events} from state;
    export {events};
  `,
    "entry.tsrx",
  );
  const { events } = await execute(t, output);
  assert.deepEqual(events, ["first", "second"]);
});

test("ambient declarations retain TypeScript identity", () => {
  const { program, semantic } = parseSync("declare module Root { module Child {} }");
  assert.equal(program.body[0].type, "TSModuleDeclaration");
  assert.equal(program.body[0].body.body[0].type, "TSModuleDeclaration");
  assert.equal(splitModules(program, "entry.tsrx", semantic).get("entry.tsrx"), program);
});

test("import forms retain types, authored attributes and source locations", () => {
  const source = `
    module Data { export type Item = number; }
    import type from Data;
    import source from Data;
    import type from from Data;
    import type {Item} from Data;
    import {} from Data with {};
    import * as external from "Data";
  `;
  const { program, semantic } = parseSync(source);
  const imports = program.body.slice(1, 6);
  for (const decl of imports) {
    assert.equal(decl.type, "TSRXImportDeclaration");
    assert.equal(source.slice(decl.source.start, decl.source.end), "Data");
  }
  assert.deepEqual(
    imports.map((x) => x.importKind),
    ["value", "value", "type", "type", "value"],
  );
  assert.equal(imports[0].attributes, null);
  assert.deepEqual(imports.at(-1).attributes, []);
  const linked = splitModules(program, "entry.tsrx", semantic).get("entry.tsrx").body;
  assert.equal(linked.at(-1), program.body.at(-1));
  assert.equal(linked[0].source.start, imports[0].source.start);
  assert.equal(semantic.symbols.find((x) => x.name === "Data").references.length, 5);
});

test("link errors point to the authored reference", () => {
  for (const [source, name, message] of [
    ["import {v} from missing;", "missing", /does not resolve/],
    ["const object = {}; import {v} from object;", "object", /does not resolve/],
    ["const db = {}; module Data { export const v = db; }", "db", /captures/],
  ]) {
    assert.throws(
      () => compile(source, "entry.tsrx"),
      (error) => {
        assert.ok(error instanceof SyntaxError);
        assert.match(error.message, message);
        assert.equal(error.filename, "entry.tsrx");
        assert.equal(error.start, source.lastIndexOf(name));
        assert.equal(error.end, error.start + name.length);
        return true;
      },
    );
  }
});

test("platform selection runs separately on each emitted file", async (t) => {
  const source = `
    module Device {
      let target;
      if (import.meta.env.platform.ios) target = "ios";
      else if (import.meta.env.platform.android) target = "android";
      else target = "web";
      export default target;
    }
    import device from Device;
    export const result = [device, import.meta.env.platform.web];
  `;
  await Promise.all(
    ["web", "ios", "android"].map(async (platform) => {
      const output = compile(source, "entry.tsrx", { platform });
      const { result } = await execute(t, output);
      assert.deepEqual(result, [platform, platform === "web"]);
    }),
  );
});
