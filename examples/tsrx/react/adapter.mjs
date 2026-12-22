// Convert OXC's authored ESTree to the representation consumed by @tsrx/core.
// The analyzer, platform pass and React transform may all mutate their input.
import { getCommentHandlers, parseStyle } from "@tsrx/core";
import { characterEntitiesHtml4 } from "character-entities-html4";

function decode(text) {
  return text.replace(/&([#\w]{1,9});/g, (raw, name) => {
    if (name === "apos") return "'";
    if (Object.hasOwn(characterEntitiesHtml4, name)) return characterEntitiesHtml4[name];
    if (/^#(\d+|x[\da-f]+)$/i.test(name)) {
      const code = Number(name[1].toLowerCase() === "x" ? "0" + name.slice(1) : name.slice(1));
      if (code <= 0x10ffff) return String.fromCodePoint(code);
    }
    return raw;
  });
}

function locations(source) {
  const lines = [0];
  for (const match of source.matchAll(/\r\n|[\r\n\u2028\u2029]/g)) {
    lines.push(match.index + match[0].length);
  }
  function at(offset) {
    let lo = 0;
    let hi = lines.length;
    while (hi - lo > 1) {
      const mid = (lo + hi) >>> 1;
      if (lines[mid] <= offset) lo = mid;
      else hi = mid;
    }
    return { line: lo + 1, column: offset - lines[lo] };
  }
  return ({ start, end }) => ({ start, end, loc: { start: at(start), end: at(end) } });
}

export function adapt(program, comments, source, filename) {
  const span = locations(source);
  const keyword = ({ start }, token) => span({ start, end: start + token.length });

  function copy(input, insideHead = false) {
    if (!input || typeof input !== "object") return input;
    if (Array.isArray(input)) return input.map((item) => copy(item, insideHead));
    const nested = insideHead || input.openingElement?.name?.name === "head";
    const node = {};
    for (const [key, value] of Object.entries(input)) node[key] = copy(value, nested);
    if (!node.type) return node;
    const pos = span(input);
    node.loc = pos.loc;
    const metadata = { path: [] };
    // The pinned React transform uses its own JSX-prefixed discriminants.
    // Translate on the backend copy so the native tree stays intact.
    const directive = (type, statementType, fields) => ({
      type,
      ...pos,
      statementType,
      metadata,
      ...fields,
    });

    switch (node.type) {
      case "ParenthesizedExpression": {
        const { expression } = node;
        expression.metadata = {
          ...metadata,
          ...expression.metadata,
          parenthesized: true,
          paren_start: node.start,
        };
        return expression;
      }
      case "Literal":
        if (node.bigint != null) node.value = BigInt(node.bigint);
        if (node.regex) node.value = new RegExp(node.regex.pattern, node.regex.flags);
        break;
      case "TSRXElementStatement":
        return node.element;
      case "BlockStatement":
        if (input.body.length === 1 && input.body[0].type === "TSRXFunctionBody") {
          return node.body[0];
        }
        break;
      case "TSRXFunctionBody":
        return {
          type: "JSXCodeBlock",
          ...pos,
          body: [...node.directives, ...node.setup],
          render: node.render,
          metadata,
        };
      case "TSRXCodeBlock": {
        const { body } = node.body;
        const render = input.body.render ? body.pop() : null;
        return { type: "JSXCodeBlock", ...pos, body, render, metadata };
      }
      case "TSRXCaseSetup":
        return node.statement;
      case "TSRXCaseRender":
        return node.child;
      case "TSRXCaseBlock":
      case "TSRXCatchBody":
      case "TSRXRenderBlock":
        return {
          type: "BlockStatement",
          ...pos,
          body: node.items ?? (node.render ? [...node.setup, node.render] : node.setup),
          metadata: {
            ...metadata,
            native_tsrx_template_block: true,
            templateMode: "script",
            allows_native_return: false,
          },
        };
      case "TSRXIfExpression": {
        const alternate = node.alternate?.body ?? null;
        if (alternate?.type === "JSXIfExpression") {
          alternate.type = "IfStatement";
          delete alternate.statementType;
          delete alternate.metadata;
        }
        return directive("JSXIfExpression", "IfStatement", {
          test: node.test,
          consequent: node.consequent,
          alternate,
          ...(alternate && { alternateKeyword: keyword(node.alternate, "@else") }),
        });
      }
      case "TSRXForExpression": {
        const { await: awaits, binding, iterable, index, key, body } = node.iteration;
        return directive("JSXForExpression", "ForOfStatement", {
          await: awaits,
          left: binding,
          right: iterable,
          index,
          key,
          body,
          ...(node.empty && {
            empty: node.empty.body,
            emptyKeyword: keyword(node.empty, "@empty"),
          }),
        });
      }
      case "TSRXSwitchExpression":
        return directive("JSXSwitchExpression", "SwitchStatement", {
          discriminant: node.discriminant,
          cases: node.cases,
        });
      case "TSRXSwitchCase":
        return {
          type: "SwitchCase",
          ...pos,
          test: node.test,
          consequent: [node.body],
          keyword: keyword(node, node.test ? "@case" : "@default"),
        };
      case "TSRXTryExpression":
        return directive("JSXTryExpression", "TryStatement", {
          block: node.block,
          handler: node.handler,
          finalizer: null,
          ...(node.pending && {
            pending: node.pending.body,
            pendingKeyword: keyword(node.pending, "@pending"),
          }),
          ...(node.handler && { handlerKeyword: keyword(node.handler, "@catch") }),
        });
      case "TSRXCatchClause":
        node.type = "CatchClause";
        break;
      case "TSRXDynamicName":
        return {
          type: "JSXExpressionContainer",
          ...pos,
          expression: node.expression,
          isDynamic: true,
        };
      case "JSXOpeningElement":
      case "JSXClosingElement":
        if (node.name?.isDynamic) node.isDynamic = true;
        break;
      case "TSRXShorthandAttribute":
        return {
          type: "JSXAttribute",
          ...pos,
          shorthand: node.name === node.argument.name,
          name: { type: "JSXIdentifier", ...span(node.argument), name: node.name },
          value: { type: "JSXExpressionContainer", ...pos, expression: node.argument },
        };
      case "JSXAttribute":
        if (node.value?.type === "Literal") node.value.value = decode(node.value.value);
        break;
      case "JSXText":
        node.value = decode(node.value.replaceAll("\r\n", "\n"));
        break;
      case "TSRXTemplateComment": {
        const block = node.value.startsWith("/*");
        const comment = {
          type: block ? "Block" : "Line",
          ...pos,
          value: node.value.slice(2, block ? -2 : undefined),
        };
        return {
          type: "JSXExpressionContainer",
          ...pos,
          expression: { type: "JSXEmptyExpression", ...pos, innerComments: [comment] },
        };
      }
      case "JSXElement":
      case "JSXFragment":
      case "TSRXScriptElement":
      case "TSRXStyleElement": {
        const raw = node.type === "TSRXScriptElement" || node.type === "TSRXStyleElement";
        const open = node.openingElement;
        node.metadata = {
          ...metadata,
          native_tsrx: true,
          templateMode: raw || open?.selfClosing ? "script" : "template",
        };
        if (open?.isDynamic) node.isDynamic = true;
        if (raw) {
          const content = node.content?.value ?? "";
          delete node.content;
          node.children = [];
          if (node.type === "TSRXScriptElement") {
            node.type = "JSXElement";
            if (!open.selfClosing) node.content = content;
          } else {
            node.type = "JSXStyleElement";
            node.css = content;
            if (!open.selfClosing) {
              const css = parseStyle(
                content,
                { filename, ...open.loc.start, body: { start: open.end, ...open.loc.end } },
                { loose: false },
              );
              node.children.push(css);
              if (!insideHead) node.metadata.styleScopeHash = css.hash;
            }
          }
        }
        break;
      }
    }
    return node;
  }

  const ast = copy(program);
  const handlers = getCommentHandlers(source, []);
  for (const comment of comments) {
    const { start, end, loc } = span(comment);
    handlers.onComment(comment.type === "Block", comment.value, start, end, loc.start, loc.end);
  }
  handlers.add_comments(ast);
  return ast;
}
