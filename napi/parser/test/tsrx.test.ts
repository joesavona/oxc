import { describe, expect, it } from "vitest";

import { rawTransferSupported, Visitor, visitorKeys } from "../src-js/index.js";
import { parse, parseSync, type Node, type ParserOptions } from "./parser.ts";

const source = `
  // 🪴 UTF-16 spans
  module ui {
    const banner = @{ <><h1/></> };
    export function PhotoList({items}: Props) @{
      @if (items) {
        @for (const photo of items; index i; key photo.id) {
          <{photo.Tag} {i}>/* label */{banner}</{photo.Tag}>
        } @empty {
          @switch (status) {
            @case 0: { reportEmptyList(); <style>p{color:red}</style> }
            @default: { <script>{}</script> }
          }
        }
      } @else {
        @try { <Load/> } @pending { <Spinner/> } @catch (e, reset) { <Retry {e} {reset}/> }
      }
    }
  }
  import { PhotoList } from ui with {};
  <PhotoList items={[]} />
`;

const filename = "view.tsx";
const options = { lang: "tsrx", range: true, showSemanticErrors: true } satisfies ParserOptions;

function sync(options: ParserOptions) {
  const result = parseSync(filename, source, options);
  expect(result.errors).toEqual([]);
  return result;
}

describe("native TSRX", () => {
  it("requires an explicit language option", () => {
    for (const path of ["view.tsrx", "view.tsx"]) {
      expect(parseSync(path, source).errors.length).toBeGreaterThan(0);
      expect(parseSync(path, source, options).errors).toEqual([]);
    }
  });

  it("honors the selected module goal", async () => {
    const source = "const title = @{ <h1 /> };";
    const parseGoal = async (sourceType: ParserOptions["sourceType"]) => {
      const result = await parse(filename, source, { ...options, sourceType });
      expect(result.errors).toEqual([]);
      return result.program.sourceType;
    };
    expect(await parseGoal("unambiguous")).toBe("script");
    expect(await parseGoal("module")).toBe("module");
  });

  it("returns the same typed tree synchronously and asynchronously", async () => {
    const asyncResult = await parse(filename, source, options);
    expect(asyncResult.errors).toEqual([]);
    expect(asyncResult.program).toEqual(sync(options).program);
  });

  it.skipIf(!rawTransferSupported())("matches regular transfer in both raw APIs", async () => {
    const reference = sync(options);
    const raw = { ...options, experimentalRawTransfer: true };
    for (const result of [sync(raw), await parse(filename, source, raw)]) {
      expect(result.errors).toEqual([]);
      expect(result.program).toEqual(reference.program);
      // Raw transfer also attaches range tuples to comments and module records.
      expect(result.comments).toEqual(
        reference.comments.map((c) => ({ ...c, range: [c.start, c.end] })),
      );
      expect(result.module).toMatchObject(reference.module);
    }
  });

  it("visits branches, raw children, lexical sources, and the original loop key", () => {
    const { program } = sync(options);
    const visits: Node[] = [];
    const push = (node: Node) => {
      visits.push(node);
    };
    const keys: string[] = [];
    new Visitor({
      ...Object.fromEntries(Object.keys(visitorKeys).map((type) => [type, push])),
      TSRXForIteration(node) {
        push(node);
        expect(node.binding.declarations[0].id).toMatchObject({ name: "photo" });
        if (node.key) keys.push(source.slice(node.key.start, node.key.end));
        expect(node.index).toMatchObject({ name: "i" });
      },
    }).visit(program);
    expect(keys).toEqual(["photo.id"]);
    expect(visits.map((node) => node.type)).toEqual(
      expect.arrayContaining([
        "JSXFragment",
        "JSXElement",
        "JSXAttribute",
        "JSXExpressionContainer",
        "TSRXElementStatement",
        "TSRXModuleDeclaration",
        "TSRXCodeBlock",
        "TSRXRenderBlock",
        "TSRXFunctionBody",
        "TSRXIfExpression",
        "TSRXElseClause",
        "TSRXForExpression",
        "TSRXForIteration",
        "TSRXEmptyClause",
        "TSRXSwitchExpression",
        "TSRXSwitchCase",
        "TSRXCaseBlock",
        "TSRXCaseSetup",
        "TSRXCaseRender",
        "TSRXStyleElement",
        "TSRXScriptElement",
        "TSRXRawText",
        "TSRXDynamicName",
        "TSRXShorthandAttribute",
        "TSRXTemplateComment",
        "TSRXTryExpression",
        "TSRXPendingClause",
        "TSRXCatchClause",
        "TSRXCatchBody",
        "TSRXImportDeclaration",
        "TSTypeAnnotation",
      ]),
    );

    // Walk every serialized node independently of the generated visitor.
    const expected: Node[] = [];
    function walk(value: unknown) {
      if (Array.isArray(value)) {
        for (const item of value) walk(item);
      } else if (value && typeof value === "object" && "type" in value) {
        expected.push(value as Node);
        for (const child of Object.values(value)) walk(child);
      }
    }
    walk(program);
    expect(visits).toEqual(expected);
  });
});
