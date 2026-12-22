// Exercise the seams between the template grammar and OXC's JS/TS parser.
import assert from "node:assert/strict";
import test from "node:test";

import { compile as reference } from "@tsrx/react";
import { transformSync } from "oxc-transform-react";

import { compile } from "../react/index.mjs";

function compare(source) {
  const file = "grammar.tsrx";
  let expected;
  try {
    expected = reference(source, file);
  } catch (cause) {
    assert.throws(() => compile(source, file), `Should reject ${source} (${cause.message})`);
    return;
  }
  const { errors, ...result } = expected;
  assert.deepEqual(errors, []);
  const { frontend, virtualModules, ...actual } = compile(source, file);
  assert.ok(frontend.program);
  assert.equal(virtualModules.size, 0);
  assert.deepEqual(actual, result, source);
  assert.deepEqual(
    transformSync("output.tsx", actual.code, { reactCompiler: false }).errors,
    [],
    source,
  );
}

const forms = {
  block: "@{ <b/> }",
  if: "@if (flag) { <b/> }",
  for: "@for (const row of rows) { <b/> }",
  switch: "@switch (flag) { @case true: { <b/> } }",
  try: "@try { <b/> } @catch { <b/> }",
  static: "<b/>",
  dynamic: "<{tag}/>",
  fragment: "<>txt</>",
};

for (const [name, form] of Object.entries(forms)) {
  test(`${name} in JS, TS and template expression positions`, () => {
    for (const context of [
      "const v = _;",
      "function f() { return _ }",
      "f(_);",
      "const v = [_];",
      "const v = <X v={_}/>;",
      "const f = () => @{ const v = _; <p/> }",
      "export default _;",
      "const v = { prop: _ };",
      "function f(){_;}",
      "class F { v = _; }",
      "const v = <X>_</X>",
      "const v = <X>{_}</X>",
      "x => _ ?? fallback",
      "x => (_).v",
      "x => _ as T",
      "x => _ satisfies T",
      "async () => await _",
      "function* f(){yield _}",
      "const f = () => ({ v: _ })",
    ]) {
      compare(context.replace("_", form));
    }
  });
  test(`${name} followed by an operator`, () => {
    for (const context of [
      "x => _()",
      "x => _ .v",
      "x => _[0]",
      "x => _!",
      "x => _?.()",
      "x => _<T>",
      "x => _ / 2",
      "x => new _",
      "class F extends _ {}",
    ]) {
      compare(context.replace("_", form));
    }
  });
}

for (const [name, newline] of [
  ["LF", "\n"],
  ["CRLF and line comment", "\r\n// comment\n"],
  ["inside block comment", "/*\n*/"],
]) {
  test(`semicolon insertion before output (${name})`, () => {
    for (const setup of [
      "const v = fn",
      "const v = fn<T>",
      "const v = fn<T>(x)",
      "const v = fn?.(x)",
      "const v: T = x",
      "const v = x as T",
      "const v = x satisfies T",
      "const v = (x as T)",
      "const v = x < n",
      "trace(x)",
      "if(x) trace(x)",
      "if(x) return null",
      "const v = !x",
      "const v = /foo/i",
      "const v = <p/>",
      "const v = n++",
      "const v = (\nx\n < n\n)",
    ]) {
      compare(`export function A() @{ ${setup}${newline}<main/> }`);
    }
  });
}

for (const [name, form] of Object.entries(forms)) {
  if (!form.includes("<b/>") || name === "static") continue;
  test(`setup statement eligibility inside ${name}`, () => {
    for (const setup of [
      "let x=0; x++;",
      "return null;",
      "return <b/>;",
      "continue;",
      "break;",
      "{ let x=0; }",
      "if(x) return null;",
      "function q() { return 1 }",
      "var x=1;",
      "const n=1; let n=2;",
      "try { trace(); } finally{}",
      "for(let i=0;i<2;i++) { break; }",
      "const x = <>txt</>;",
      "<div/>;",
      "{x;}",
      "{}",
      "/*x*/;",
    ]) {
      compare(`function A() @{ ${form.replace("<b/>", setup + " <b/>")} }`);
    }
  });
}

test("iteration bindings and optional headers", () => {
  for (const head of [
    "let x of xs",
    "var x of xs",
    "await using x of xs",
    "using x of xs",
    "const [x,y=1] of xs",
    "x of xs",
    "const x: string of xs",
    "let {x,...r} of xs",
    "const x of xs;",
    "const x of xs; key x;",
    "const x of xs; index n;",
    "const x of xs; index n; key n",
    "const x of xs; key n; index n",
    "const x of xs; key (x,n)",
    "const x of xs; key x, n",
    "const x of xs; key () => x",
    "const x of xs; index n: number",
    "const x of xs; index $index",
  ]) {
    compare(`function A() @{ @for (${head}) { <b/> } }`);
  }
});

for (const [name, form] of Object.entries(forms)) {
  if (!form.startsWith("@")) continue;
  test(`${name} as the left operand inside delimiters`, () => {
    for (const context of [
      "const x = [_];",
      "const x = {v:_};",
      "f(_);",
      "function f(v=_){}",
      "(v=_)=>v;",
      "const x=<X>{_}</X>",
      "const x=<X a={_}/>",
      "`a${_}`;",
      "class X{a=_;}",
      "for(;_;);",
      "for(let x of _);",
      "switch (_){default:break;}",
      "if (_) {}",
      "const x = (_)",
      "new (_);",
      "const x={[_]:1};",
      "do {} while(_);",
      "while(_){}",
    ]) {
      for (const operator of [" / 2", " < limit", " < T > (x)"]) {
        compare(context.replace("_", form + operator));
      }
    }
  });
  test(`${name} followed by a separate statement`, () => {
    for (const context of [
      "let v = _",
      "if (ok) _",
      "if (ok) use; else _",
      "while (ok) _",
      "for(;;) _",
      "export default _",
      "function f(){return _\n}",
    ]) {
      for (const statement of ["/re/.test(input)", "<X/>;", "[];", "(fn)()"]) {
        compare(context.replace("_", form + "\n" + statement));
      }
    }
  });
}

test("statement-position JSX and a parenthesized call are distinct", () => {
  for (const source of [
    "<b/>(fn)",
    "(<b/>)(fn)",
    "if (ok) <b/>(fn)",
    "if (ok) (<b/>)(fn)",
    "if (ok) <b/>; else <a/>;",
    "<b/> as T",
    "<b/> + x",
    "<b/>.x",
    "<b/>[1];",
    "@{}<T>y",
    "<div/>;<i/>",
    "<b/><><span/></>",
    "<style/>; <script/>;",
  ]) {
    compare(source);
  }
});
