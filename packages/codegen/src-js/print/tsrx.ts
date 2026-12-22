import type { UnnamedMappableNode } from "./types.ts";
import { printBindingPattern } from "./binding_pattern.ts";
import { CAT_OTHER } from "./categories.ts";
import { printExpression } from "./expression.ts";
import { printIndent } from "./indent.ts";
import { printJSXChild, printJSXElement } from "./jsx.ts";
import { CTX_NONE } from "./operators.ts";
import { PREC_COMMA, PREC_LOWEST } from "./precedence.ts";
import {
  printDirectivesAndStatements,
  printStatement,
  printVariableDeclaration,
} from "./statement.ts";
import { throwUnknownNode } from "./types.ts";
import { write, writeNoLast, writeWithMap, writeWithMapEnd, writeWithMapNoLast } from "./write.ts";

import type { State } from "../state.ts";
import type * as ESTree from "../../../../npm/oxc-types/types.d.ts";

export function printTemplateBody(body: ESTree.TSRXFunctionBody, state: State): void {
  prefix(body, "@", state);
  printRenderBlock(body, state);
}

function condition(test: ESTree.Expression, state: State): void {
  write(state, " (", CAT_OTHER);
  printExpression(test, state, PREC_LOWEST, CTX_NONE);
  writeNoLast(state, ") ");
}

function prefix(
  node: UnnamedMappableNode & { start: number; end: number },
  text: string,
  state: State,
): void {
  writeWithMapNoLast(state, text, node.start, node.end, node);
}

export function printTSRX(node: ESTree.TSRXExpression, state: State): void {
  switch (node.type) {
    case "TSRXStyleElement":
    case "TSRXScriptElement":
      printJSXElement(node, state);
      break;
    case "TSRXCodeBlock": {
      prefix(node, "@", state);
      printRenderBlock(node.body, state);
      break;
    }
    case "TSRXIfExpression": {
      prefix(node, "@if", state);
      let branch = node;
      while (true) {
        condition(branch.test, state);
        printRenderBlock(branch.consequent, state);
        const clause = branch.alternate;
        if (!clause) break;
        prefix(clause, " @else ", state);
        if (clause.body.type === "TSRXRenderBlock") {
          printRenderBlock(clause.body, state);
          break;
        }
        branch = clause.body;
        prefix(branch, "if", state);
      }
      break;
    }
    case "TSRXTryExpression": {
      prefix(node, "@try ", state);
      printRenderBlock(node.block, state);
      if (node.pending) {
        prefix(node.pending, " @pending ", state);
        printRenderBlock(node.pending.body, state);
      }
      const { handler } = node;
      if (handler) {
        prefix(handler, " @catch ", state);
        if (handler.param) {
          write(state, "(", CAT_OTHER);
          printBindingPattern(handler.param, state);
          if (handler.resetParam) {
            write(state, ", ", CAT_OTHER);
            printBindingPattern(handler.resetParam, state);
          }
          writeNoLast(state, ") ");
        }
        printRenderBlock(handler.body, state);
      }
      break;
    }
    case "TSRXSwitchExpression": {
      prefix(node, "@switch", state);
      condition(node.discriminant, state);
      writeNoLast(state, "{");
      if (node.cases.length !== 0) {
        writeNoLast(state, "\n");
        state.indentLevel++;
        for (const arm of node.cases) {
          printIndent(state);
          prefix(arm, arm.test ? "@case" : "@default", state);
          if (arm.test) {
            write(state, " ", CAT_OTHER);
            printExpression(arm.test, state, PREC_LOWEST, CTX_NONE);
          }
          writeNoLast(state, ": ");
          const b = arm.body;
          prefix(b, "{", state);
          if (b.items.length !== 0) {
            writeNoLast(state, "\n");
            state.indentLevel++;
            for (const item of b.items) {
              if (item.type === "TSRXCaseSetup") printStatement(item.statement, state);
              else {
                printIndent(state);
                printJSXChild(item.child, state);
                writeNoLast(state, "\n");
              }
            }
            state.indentLevel--;
            printIndent(state);
          }
          writeWithMapEnd(state, "}\n", CAT_OTHER, b.start, b.end, b);
        }
        state.indentLevel--;
        printIndent(state);
      }
      writeWithMapEnd(state, "}", CAT_OTHER, node.start, node.end, node);
      break;
    }
    case "TSRXForExpression": {
      const { binding, iterable, index, key, body } = node.iteration;
      writeWithMap(
        state,
        node.iteration.await ? "@for await (" : "@for (",
        CAT_OTHER,
        node.start,
        node.end,
        node,
      );
      printVariableDeclaration(binding, state, CTX_NONE);
      write(state, " of ", CAT_OTHER);
      printExpression(iterable, state, PREC_COMMA, CTX_NONE);
      if (index) {
        write(state, "; index ", CAT_OTHER);
        printBindingPattern(index, state);
      }
      if (key) {
        write(state, "; key ", CAT_OTHER);
        printExpression(key, state, PREC_LOWEST, CTX_NONE);
      }
      writeNoLast(state, ") ");
      printRenderBlock(body, state);
      if (node.empty) {
        writeNoLast(state, " @empty ");
        printRenderBlock(node.empty.body, state);
      }
      break;
    }
    default:
      throwUnknownNode(node, "TSRX expression");
  }
}

function printRenderBlock(
  block: ESTree.TSRXRenderBlock | ESTree.TSRXFunctionBody | ESTree.TSRXCatchBody,
  state: State,
): void {
  writeWithMap(state, "{", CAT_OTHER, block.start, block.end, block);
  if (
    (block.type === "TSRXFunctionBody" && block.directives.length !== 0)
    || block.setup.length !== 0
    || block.render
  ) {
    writeNoLast(state, "\n");
    state.indentLevel++;
    if (block.type === "TSRXFunctionBody") {
      printDirectivesAndStatements([...block.directives, ...block.setup], state);
    } else {
      for (const stmt of block.setup) printStatement(stmt, state);
    }
    if (block.render) {
      printIndent(state);
      printJSXChild(block.render, state);
      writeNoLast(state, "\n");
    }
    state.indentLevel--;
    printIndent(state);
  }
  writeWithMapEnd(state, "}", CAT_OTHER, block.start, block.end, block);
}
