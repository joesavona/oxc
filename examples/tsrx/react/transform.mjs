import { analyzeTsrx, specializePlatform } from "@tsrx/core";
import { adapt } from "./adapter.mjs";
import { prepareReactProgram } from "./prepare.mjs";

// 0.5.21 ships its AST transform as a sibling of its public source compiler.
// Keep this private entrypoint confined here until @tsrx/react exports it.
const { transform } = await import(new URL("./transform.js", import.meta.resolve("@tsrx/react")));

export function transformModule(
  program,
  comments,
  semantic,
  source,
  filename,
  { platform, runtimeImports, asyncServer = false } = {},
) {
  let ast = adapt(program, comments, source, filename);
  ast = specializePlatform(ast, platform, filename);
  prepareReactProgram(ast, semantic, platform, asyncServer);
  analyzeTsrx(ast, filename);
  const { ast: _transformed, ...output } = transform(ast, source, filename, {
    platform,
    runtimeImports,
  });
  return output;
}
