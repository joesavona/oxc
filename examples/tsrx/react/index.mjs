import { parseSync } from "./frontend.mjs";
import { splitModules } from "./modules.mjs";
import { transformModule } from "./transform.mjs";

export { parseSync };

/** Lower a previously analyzed tree, retaining its original syntax and bindings. */
export function lower(frontend, source, filename, options) {
  const programs = splitModules(frontend.program, filename, frontend.semantic, frontend.comments);
  const outputs = new Map();
  for (const [path, program] of programs) {
    const output = transformModule(
      program,
      program.comments ?? frontend.comments,
      frontend.semantic,
      source,
      path,
      options,
    );
    // The output path identifies the generated module and its scoped styles.
    // Every original line and column still refers to the single authored file.
    if (path !== filename && output.map) {
      output.map.sources = output.map.sources.map((name) => (name === path ? filename : name));
    }
    outputs.set(path, output);
  }
  if (!outputs.has(filename)) throw new Error("Module split omitted the entrypoint");
  const entry = outputs.get(filename);
  outputs.delete(filename);
  return { ...entry, virtualModules: outputs };
}

export function compile(source, filename, options) {
  const frontend = parseSync(source);
  return { frontend, ...lower(frontend, source, filename, options) };
}
