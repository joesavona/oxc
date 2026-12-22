import { builders as b, findFirstTopLevelAwait } from "@tsrx/core";

import { lowerAsyncLoops } from "./async-server.mjs";
import { platformDefines } from "./platform.mjs";

function visit(node, fn, inParams = false) {
  fn(node, inParams);
  const isFunction =
    node.type === "FunctionExpression"
    || node.type === "FunctionDeclaration"
    || node.type === "ArrowFunctionExpression";
  const asyncLoop = node.type === "JSXForExpression" && node.await;
  for (const [field, value] of Object.entries(node)) {
    const nested = isFunction ? field === "params" : inParams && !asyncLoop;
    if (Array.isArray(value)) {
      for (const child of value) if (child?.type) visit(child, fn, nested);
    } else if (value?.type) visit(value, fn, nested);
  }
}

export function prepareReactProgram(ast, semantic, platform, asyncServer) {
  const foldFlag = platformDefines(platform);
  const asyncLoops = [];
  const bodies = new Map();
  const used = new Set();
  visit(ast, (node, inParams) => {
    foldFlag?.(node);
    if (asyncServer && node.type === "JSXForExpression" && node.await) {
      asyncLoops.push({ loop: node, inParams });
    }
    if (typeof node.name === "string") used.add(node.name);
    if (node.type === "JSXForExpression" && (node.key || node.index)) {
      bodies.set(node.body.start, node);
    }
  });
  if (bodies.size) protectKeys(bodies, used, semantic);
  if (asyncLoops.length) lowerAsyncLoops(asyncLoops, used);
}

function protectKeys(bodies, used, { scopes, symbols, unresolved }) {
  // A React key can end up inside a branch several scopes below its authored
  // header. Detect free references that would be captured in those scopes.
  const refs = new Map();
  for (const [name, reads] of Object.entries(unresolved)) {
    for (const read of reads) refs.set(read.range[0], { name });
  }
  for (const symbol of symbols) {
    for (const read of symbol.references) refs.set(read.range[0], symbol);
  }
  const free = new Map();
  const conflicts = new Set();
  for (const loop of bodies.values()) {
    const key = loop.key ?? loop.index;
    const names = new Set(loop.key ? [] : [loop.index.name]);
    visit(key, (node) => {
      if (node.type === "CallExpression" && node.callee.name === "eval") {
        conflicts.add(loop); // The set of names it reads may only be known at runtime.
      }
      const binding = refs.get(node.start);
      if (
        binding
        && (!binding.range || binding.range[0] < key.start || binding.range[0] >= key.end)
      ) {
        names.add(binding.name);
      }
    });
    free.set(loop, names);
  }
  for (const { name, scope } of symbols) {
    for (let id = scope; id !== null; id = scopes[id].parent) {
      const [start, end] = scopes[id].range;
      const loop = bodies.get(start);
      if (loop?.body.end === end && free.get(loop).has(name)) conflicts.add(loop);
    }
  }
  let n = 0;
  for (const loop of conflicts) {
    let name;
    do {
      name = "$getKey" + ++n;
    } while (used.has(name));
    used.add(name);
    isolateBody(loop, name);
  }
}

const at = ({ start, end, loc }) => ({ start, end, loc });

// Preserve the body scope and close over the key just outside it. Calling
// the closure at the original emission site preserves evaluation order.
function isolateBody(loop, name) {
  const { body } = loop;
  const key = loop.key ?? { ...loop.index };
  const id = () => b.id(name, key);
  const async = Boolean(findFirstTopLevelAwait(key, false));
  const render = body.body.at(-1)?.type.startsWith("JSX") ? body.body.pop() : null;
  body.body = [
    b.const(id(), b.arrow([], key, async, undefined, key)),
    { type: "JSXCodeBlock", ...at(body), body: body.body, render, metadata: { path: [] } },
  ];
  const read = b.set_location(b.call(id()), key);
  loop.key = async ? b.set_location(b.await(read), key) : read;
}
