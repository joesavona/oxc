import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const executable = "tsrx_frontend" + (process.platform === "win32" ? ".exe" : "");
const defaultPath = fileURLToPath(
  new URL("../../../target/debug/examples/" + executable, import.meta.url),
);

/** Parse and analyze the original source. All ranges are UTF-16 for JS clients. */
export function parseSync(source) {
  const binary = process.env.OXC_TSRX_FRONTEND ?? defaultPath;
  let json;
  try {
    json = execFileSync(binary, {
      input: source,
      encoding: "utf8",
      stdio: "pipe",
      maxBuffer: Infinity,
    });
  } catch (cause) {
    if (cause.code === "ENOENT") {
      throw new Error(
        `Missing frontend at ${binary}. See examples/tsrx/README.md for build instructions.`,
        { cause },
      );
    }
    throw new Error(cause.stderr?.trim() || cause.message, { cause });
  }
  return JSON.parse(json);
}
