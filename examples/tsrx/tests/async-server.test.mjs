import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { SourceMap } from "node:module";
import test from "node:test";

import { transformSync } from "oxc-transform-react";
import { createElement } from "react";
import { renderToReadableStream } from "react-dom/server";

import { lower, parseSync } from "../react/index.mjs";
import { load } from "./runtime.mjs";

const source = readFileSync(new URL("./server/feed.tsrx", import.meta.url), "utf8");
function build(input) {
  const frontend = parseSync(input);
  const original = structuredClone(frontend);
  const out = lower(frontend, input, "feed.tsrx", { asyncServer: true });
  assert.deepEqual(frontend, original);
  const js = transformSync("feed.tsx", out.code);
  assert.deepEqual(js.errors, []);
  return { ...out, js: js.code };
}
const compiled = build(source);

test("does not pull the next item until row setup settles", async (t) => {
  const { Feed } = await load(t, compiled.js);
  const gate = Promise.withResolvers();
  const started = Promise.withResolvers();
  const calls = [];
  async function* events() {
    calls.push("first");
    yield { id: "a" };
    calls.push("second");
    yield {};
    calls.push("done");
  }
  async function label(id, i) {
    calls.push("start:" + i);
    started.resolve();
    await gate.promise;
    calls.push("end:" + i);
    return id;
  }
  const pending = Feed({ events: events(), prefix: "outer:", label });
  await started.promise;
  assert.deepEqual(calls, ["first", "start:0"]);
  gate.resolve();
  const rows = await pending;
  assert.deepEqual(
    rows.map(({ key, props }) => [key, props.children]),
    [
      ["outer:a", "Event a"],
      ["outer:1", "Event 1"],
    ],
  );
  assert.deepEqual(calls, ["first", "start:0", "end:0", "second", "start:1", "end:1", "done"]);
});

test("awaits iterator cleanup before propagating a row failure", async (t) => {
  const { Feed } = await load(t, compiled.js);
  const failure = new Error("row failed");
  const calls = [];
  async function* events() {
    try {
      yield {};
      assert.fail("pulled after failure");
    } finally {
      await Promise.resolve();
      calls.push("closed");
    }
  }
  await assert.rejects(
    Feed({
      events: events(),
      prefix: "",
      label: (_, i) => {
        calls.push(i);
        return Promise.reject(failure);
      },
    }),
    (error) => error === failure,
  );
  assert.deepEqual(calls, [0, "closed"]);
});

test("a failed source is distinct from an empty source", async (t) => {
  const { Feed } = await load(t, compiled.js);
  const failure = new Error("source failed");
  const events = { [Symbol.asyncIterator]: () => ({ next: () => Promise.reject(failure) }) };
  const calls = [];
  const label = (input, i) => {
    calls.push(i);
    return Promise.resolve(input);
  };
  await assert.rejects(Feed({ events, label }), (error) => error === failure);
  assert.deepEqual(calls, []);
  const [fallback] = await Feed({ events: [], label, prefix: "empty" });
  assert.equal(fallback.type, "em");
  assert.equal(fallback.props.children, "empty");
  assert.deepEqual(calls, [-1]);
});

test("React server renders a sync source of promises in order", async (t) => {
  const { Feed } = await load(t, compiled.js);
  const view = createElement(Feed, {
    events: [Promise.resolve({}), Promise.resolve({ id: "<two>" })],
    prefix: "",
    label: (id) => Promise.resolve(id),
  });
  const html = await new Response(await renderToReadableStream(view)).text();
  assert.equal(html, "<p>Event 0</p><p>Event &lt;two&gt;</p>");
});

test("generated loop, fallback and row expressions map to the authored file", () => {
  const map = new SourceMap(JSON.parse(compiled.map.toString()));
  const pos = (text, fragment) => {
    assert.ok(text.includes(fragment), fragment);
    const lines = text.slice(0, text.indexOf(fragment)).split("\n");
    return [lines.length - 1, lines.at(-1).length];
  };
  for (const [emitted, authored] of [
    ["for await", "@for await"],
    ["if (!", "@empty"],
    ["label(id, position)", "label(id, position)"],
    ["prefix + id", "prefix + id"],
  ]) {
    const { originalSource, originalLine, originalColumn } = map.findEntry(
      ...pos(compiled.code, emitted),
    );
    assert.equal(originalSource, "feed.tsrx");
    assert.deepEqual([originalLine, originalColumn], pos(source, authored), authored);
  }
});

test("implicit index keys advance across rows, even when a branch shadows the index", async (t) => {
  const { js } = build(`
    export async function List(rows) @{
      @for await (const row of rows; index i) {
        @if (row) { const i = "body"; <i>{i}</i> }
      }
    }
  `);
  const { List } = await load(t, js);
  const children = await List([1, 2]);
  assert.deepEqual(
    children.map((row) => [row.key, row.props.children]),
    [
      ["0", "body"],
      ["1", "body"],
    ],
  );
});

test("nested async loops close inside out when a key throws", async (t) => {
  const { js } = build(`
    export async function Grid(rows, key) @{
      @for await (const cells of rows) {
        @for await (const value of cells; key key(value)) { <b>{value}</b> }
      }
    }
  `);
  const { Grid } = await load(t, js);
  const log = [];
  async function* stream(name, item) {
    try {
      yield item;
    } finally {
      log.push(name);
    }
  }
  const failure = new Error("bad key");
  await assert.rejects(
    Grid(stream("outer", stream("inner", 0)), () => {
      throw failure;
    }),
    (error) => error === failure,
  );
  assert.deepEqual(log, ["inner", "outer"]);
});

test("a nonempty source producing null does not render @empty", async (t) => {
  const { js } = build(`
    export async function Hidden() @{
      @for await (const row of [false]) {
        @if (row) { <i/> }
      } @empty {
        throw new Error("used the fallback");
      }
    }
  `);
  const { Hidden } = await load(t, js);
  assert.deepEqual(await Hidden(), [null]);
});

test("React resolves a loop created during synchronous parameter initialization", async (t) => {
  const { js } = build(`
    export async function List(rows, content = @for await (const id of rows; key id) {
      <i>{id}</i>
    }) { return content; }
  `);
  const { List } = await load(t, js);
  const content = await List([Promise.resolve(2), 3]);
  const html = await new Response(await renderToReadableStream(content)).text();
  assert.equal(html, "<i>2</i><i>3</i>");
});
