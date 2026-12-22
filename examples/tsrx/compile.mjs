// Emit one JSON record containing TSX, CSS, source maps and virtual modules.
import { readFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { compile } from "./react/index.mjs";

try {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: {
      "async-server": { type: "boolean" },
      platform: { type: "string" },
      "include-frontend": { type: "boolean" },
    },
  });
  if (positionals.length !== 1) {
    throw new Error(
      "Usage: node compile.mjs file.tsrx [--platform web|ios|android] [--async-server] [--include-frontend]",
    );
  }
  const [filename] = positionals;
  const { frontend, virtualModules, ...entry } = compile(readFileSync(filename, "utf8"), filename, {
    platform: values.platform,
    asyncServer: values["async-server"],
  });
  process.stdout.write(
    JSON.stringify({
      ...entry,
      virtualModules: Object.fromEntries(virtualModules),
      ...(values["include-frontend"] && { frontend }),
    }) + "\n",
  );
} catch (error) {
  process.stderr.write(error.message + "\n");
  process.exitCode = 1;
}
