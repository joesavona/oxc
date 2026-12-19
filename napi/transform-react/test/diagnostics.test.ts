import { expect, it } from "vitest";

import { transformSync } from "../index";

const source = `import { useEffect, useState } from "react";

export function DerivedState() {
  const [firstName] = useState("Taylor");
  const [lastName] = useState("Swift");
  const [fullName, setFullName] = useState("");
  useEffect(() => {
    setFullName(firstName + " " + lastName);
  }, [firstName, lastName]);
  return <div>{fullName}</div>;
}

export function WithTry() {
  try {
    return <div />;
  } catch {
    return null;
  }
}

export function WithNestedComponent() {
  function Nested() {
    return <div />;
  }
  return <Nested />;
}
`;

it.each([
  ["StaticComponents", "validateStaticComponents"],
  ["EffectSetState", "validateNoSetStateInEffects"],
  ["ErrorBoundaries", "validateNoJsxInTryStatements"],
  ["EffectDerivationsOfState", "validateNoDerivedComputationsInEffectsExp"],
] as const)("%s agrees across lint and client builds with its legacy flag", (category, flag) => {
  for (const panicThreshold of ["none", "all_errors"] as const) {
    const run = (outputMode: "lint" | "client") =>
      transformSync("input.tsx", source, {
        reactCompiler: {
          outputMode,
          environment: { [flag]: true },
          reportDiagnostics: true,
          panicThreshold,
        },
      });

    const fatal = panicThreshold === "all_errors";
    const lint = run("lint");
    expect(lint.fatal).toBe(fatal);
    expect(lint.errors).toMatchObject([
      { code: { name: category }, severity: fatal ? "Error" : "Warning" },
    ]);
    const build = run("client");
    expect(build.errors).toEqual(lint.errors);
    expect(build.fatal).toBe(fatal);
    expect(build.code === "").toBe(fatal);
  }
});

it("rejects disabling hook validation with legacy options", () => {
  const result = transformSync("empty.js", "", {
    reactCompiler: { environment: { validateHooksUsage: false } },
  });
  expect(result.fatal).toBe(true);
  expect(result.errors[0].message).toContain("requires at least `bailout`");
});
