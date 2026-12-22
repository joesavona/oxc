import { getPlatformFlag } from "@tsrx/core";

// After specializePlatform prunes branches, fold the exact value reads a
// bundler would replace via defines. Keep writes valid JS, as OXC does when
// a replacement cannot serve as an assignment target.
export function platformDefines(platform) {
  if (platform === undefined) return null;
  const targets = new WeakSet();
  function mark(node) {
    switch (node?.type) {
      case "ArrayPattern":
        for (const element of node.elements) mark(element);
        break;
      case "ObjectPattern":
        for (const prop of node.properties) mark(prop.value ?? prop.argument);
        break;
      case "AssignmentPattern":
        mark(node.left);
        break;
      case "RestElement":
        mark(node.argument);
        break;
      case "TSAsExpression":
      case "TSSatisfiesExpression":
      case "TSNonNullExpression":
      case "TSTypeAssertion":
        mark(node.expression);
        break;
      case "MemberExpression":
        targets.add(node);
    }
  }
  return (node) => {
    switch (node.type) {
      case "AssignmentExpression":
      case "ForInStatement":
      case "ForOfStatement":
        mark(node.left);
        break;
      case "UpdateExpression":
        mark(node.argument);
        break;
      case "UnaryExpression":
        if (node.operator === "delete") mark(node.argument);
        break;
      case "MemberExpression": {
        const flag = getPlatformFlag(node);
        if (!flag || targets.has(node)) return;
        delete node.object;
        delete node.property;
        delete node.optional;
        delete node.computed;
        node.type = "Literal";
        node.value = platform === flag;
        node.raw = String(node.value);
        break;
      }
    }
  };
}
