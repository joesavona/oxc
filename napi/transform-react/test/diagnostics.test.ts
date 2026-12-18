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

it.each(["ignore", "warn", "bailout", "error"] as const)(
  "applies %s to EffectSetState independently of other findings",
  (policy) => {
    const result = transformSync("input.tsx", source, {
      reactCompiler: {
        environment: { validateNoSetStateInEffects: false, validateNoJsxInTryStatements: true },
        diagnostics: { EffectSetState: policy },
        reportDiagnostics: false,
        reportCompilationOutcomes: true,
      },
    });
    const bailout = policy === "bailout" || policy === "error";
    expect(result.compilationOutcomes?.[0].kind).toBe(bailout ? "bailout" : "compiled");
    expect(result.fatal).toBe(policy === "error");
    expect(result.code === "").toBe(result.fatal);
    expect(result.errors.map((d) => d.code?.name)).toEqual(
      policy === "ignore" ? [] : ["EffectSetState"],
    );
    if (policy === "warn") expect(result.errors[0].severity).toBe("Warning");
    if (bailout) {
      expect(result.errors[0].codeframe).toContain(
        policy === "error"
          ? "aborted compilation of this file"
          : "skipped optimizing this component",
      );
    }
  },
);

it("keeps ignored findings out of fatal lint results", () => {
  const result = transformSync("input.tsx", source, {
    reactCompiler: {
      outputMode: "lint",
      environment: { validateNoSetStateInEffects: true, validateNoJsxInTryStatements: true },
      diagnostics: { EffectSetState: "ignore", ErrorBoundaries: "error" },
      panicThreshold: "all_errors",
      reportDiagnostics: true,
    },
  });
  expect(result.fatal).toBe(true);
  expect(result.errors.map((d) => d.code?.name)).toEqual(["ErrorBoundaries"]);
});

it.each(["bailout", "error"] as const)("reports the file impact of %s", (level) => {
  const result = transformSync("input.tsx", source, {
    reactCompiler: {
      environment: { validateBlocklistedImports: ["react"] },
      diagnostics: { Todo: level },
    },
  });
  expect(result.fatal).toBe(level === "error");
  expect(result.errors[0].message).toBe("Import from a blocklisted module");
  expect(result.errors[0].codeframe).toContain(
    level === "error" ? "aborted compilation of this file" : "skipped optimizing this file",
  );
});

it.each([
  { Hooks: "warn" },
  { Config: "bailout" },
  { Unknown: "error" },
  { EffectSetState: "typo" },
])("rejects invalid policies even with no functions to compile (%j)", (diagnostics) => {
  const result = transformSync("empty.js", "", { reactCompiler: { diagnostics } } as never);
  expect(result.fatal).toBe(true);
  expect(result.errors[0].message).toContain("diagnostics");
});

it.each([
  { directive: "", ignoreUseNoForget: false, fatal: true },
  { directive: '"use no memo";', ignoreUseNoForget: false, fatal: false },
  { directive: '"use no memo";', ignoreUseNoForget: true, fatal: true },
])(
  "only an honored function opt-out prevents escalation (%j)",
  ({ directive, ignoreUseNoForget, fatal }) => {
    const result = transformSync(
      "input.tsx",
      source.replace("DerivedState() {", `DerivedState() { ${directive}`),
      {
        reactCompiler: {
          diagnostics: { EffectSetState: "error", EffectDerivationsOfState: "bailout" },
          ignoreUseNoForget,
          reportCompilationOutcomes: true,
        },
      },
    );
    expect(result.fatal).toBe(fatal);
    expect(result.code === "").toBe(fatal);
    expect(result.compilationOutcomes?.map((outcome) => outcome.kind)).toEqual(
      fatal ? ["bailout"] : ["optedOut", "compiled", "compiled"],
    );
    expect(result.errors.find((d) => d.code?.name === "EffectSetState")?.codeframe).toContain(
      fatal ? "aborted compilation of this file" : "skipped optimizing this component",
    );
    expect(result.errors.map((d) => d.code?.name).sort()).toEqual([
      "EffectDerivationsOfState",
      "EffectSetState",
    ]);
  },
);

it.each([false, true])("runs one derived-state check (experimental: %j)", (experimental) => {
  const result = transformSync("input.tsx", source, {
    reactCompiler: {
      diagnostics: {
        EffectDerivationsOfState: "warn",
        ErrorBoundaries: "warn",
        StaticComponents: "warn",
      },
      environment: experimental ? { validateNoDerivedComputationsInEffectsExp: true } : {},
    },
  });
  expect(result.errors.map((d) => d.code?.name)).toEqual([
    "EffectDerivationsOfState",
    "ErrorBoundaries",
    "StaticComponents",
  ]);
  expect(result.errors[0].message).toContain(
    experimental ? "You might not need an effect" : "Values derived from props and state",
  );
});

it.each([
  [undefined, "missing/extra"],
  ["off", "missing/extra"],
  ["all", "missing/extra"],
  ["missing-only", "missing"],
  ["extra-only", "extra"],
] as const)("filters enabled effect dependency findings (%s)", (mode, expected) => {
  const result = transformSync(
    "input.jsx",
    `import { useEffect } from "react";
     function Component({ x, y }) {
       useEffect(() => { console.log(x); }, [y]);
       return <div>{y}</div>;
     }`,
    {
      reactCompiler: {
        diagnostics: { EffectExhaustiveDependencies: "warn" },
        environment: { validateExhaustiveEffectDependencies: mode },
      },
    },
  );
  expect(result.errors.map((d) => d.message)).toEqual([`Found ${expected} effect dependencies`]);
});

it("ignores effect dependencies even when the shared memo check runs", () => {
  const result = transformSync("input.tsx", source.replace("[firstName, lastName]", "[]"), {
    reactCompiler: {
      diagnostics: { EffectExhaustiveDependencies: "ignore" },
      environment: { validateExhaustiveEffectDependencies: "all" },
    },
  });
  expect(result.errors).toEqual([]);
});

it("distinguishes an empty policy map from legacy options", () => {
  const reactCompiler = {
    environment: { validateNoDerivedComputationsInEffects: true },
    panicThreshold: "all_errors" as const,
  };
  expect(transformSync("input.tsx", source, { reactCompiler }).fatal).toBe(true);
  const result = transformSync("input.tsx", source, {
    reactCompiler: { ...reactCompiler, diagnostics: {} },
  });
  expect(result.fatal).toBe(false);
  expect(result.errors).toEqual([]);
});

it("escalates required bailouts even when a superseded switch is false", () => {
  const result = transformSync(
    "input.tsx",
    `
    import { useState } from "react";
    function Component({ flag }) {
      if (flag) useState(0);
      return <div />;
    }`,
    {
      reactCompiler: {
        environment: { validateHooksUsage: false },
        panicThreshold: "all_errors",
        diagnostics: {},
      },
    },
  );
  expect(result.fatal).toBe(true);
  expect(result.errors[0].code?.name).toBe("Hooks");
});

it.each([false, true])("respects capitalized call exemptions (%s)", (allowed) => {
  const result = transformSync(
    "input.tsx",
    "function Component() { return <div>{Factory()}</div> }",
    {
      reactCompiler: {
        environment: { validateNoCapitalizedCalls: allowed ? ["Factory"] : [] },
        diagnostics: { CapitalizedCalls: "error" },
      },
    },
  );
  expect(result.fatal).toBe(!allowed);
});

it("retains an error recorded before a later pass aborts", () => {
  const input = `
    import { useMemo } from "react";
    import { useReactTable } from "@tanstack/react-table";
    function Component({ value }) {
      useMemo(() => value + 1, [value]);
      const table = useReactTable({});
      return <div>{table}</div>;
    }
  `;
  const result = transformSync("input.tsx", input, {
    reactCompiler: { diagnostics: { VoidUseMemo: "error" } },
  });
  expect(result.fatal).toBe(true);
  expect(result.errors.map((d) => d.code?.name)).toEqual(["VoidUseMemo", "IncompatibleLibrary"]);
});

it.each([
  ["Purity", "Math.random()"],
  ["CapitalizedCalls", "Factory()"],
] as const)("supports all four policies for %s", (category, call) => {
  const input = `function Component() { return <div>{${call}}</div> }`;
  const defaults = transformSync("input.tsx", input);
  for (const diagnostics of [{}, { EffectSetState: "error" }] as const) {
    const result = transformSync("input.tsx", input, {
      reactCompiler: {
        diagnostics,
        environment: { validateNoImpureFunctionsInRender: true, validateNoCapitalizedCalls: [] },
      },
    });
    expect(result.errors).toEqual([]);
    expect(result.code).toBe(defaults.code);
  }

  for (const policy of ["ignore", "warn", "bailout", "error"] as const) {
    const result = transformSync("input.tsx", input, {
      reactCompiler: { diagnostics: { [category]: policy }, reportCompilationOutcomes: true },
    });
    const bailout = policy === "bailout" || policy === "error";
    expect(result.compilationOutcomes?.[0].kind).toBe(bailout ? "bailout" : "compiled");
    expect(result.fatal).toBe(policy === "error");
    if (policy === "ignore") {
      expect(result.errors).toEqual([]);
    } else {
      expect(result.errors[0].code?.name).toBe(category);
      expect(result.errors[0].codeframe?.includes("skipped optimizing")).toBe(policy === "bailout");
      if (policy === "warn") expect(result.errors[0].severity).toBe("Warning");
    }
  }
});

it("honors an earlier error even if a later bailout stops compilation", () => {
  const input = `
    import { useReactTable } from "@tanstack/react-table";
    function Component({ value }) {
      Child(value);
      const table = useReactTable({});
      return <div>{table}</div>;
    }
  `;
  const result = transformSync("input.tsx", input, {
    reactCompiler: {
      diagnostics: { CapitalizedCalls: "error" },
    },
  });
  expect(result.errors.map((d) => d.code?.name)).toEqual([
    "CapitalizedCalls",
    "IncompatibleLibrary",
  ]);
  expect(result.fatal).toBe(true);
  expect(result.code).toBe("");
  expect(result.errors[0].codeframe).toContain("aborted compilation of this file");
  expect(result.errors[1].severity).toBe("Warning");
  const warned = transformSync("input.tsx", input, {
    reactCompiler: { diagnostics: { CapitalizedCalls: "warn" }, reportCompilationOutcomes: true },
  });
  expect(warned.compilationOutcomes?.[0].reason).toBe(warned.errors[1].message);
  expect(warned.errors[0].codeframe).not.toContain("skipped optimizing");
  expect(warned.errors[1].codeframe).toContain("skipped optimizing");
});

it("rejects disabling hook validation with legacy options", () => {
  const result = transformSync("empty.js", "", {
    reactCompiler: { environment: { validateHooksUsage: false } },
  });
  expect(result.fatal).toBe(true);
  expect(result.errors[0].message).toContain("requires at least `bailout`");
});

it.each([
  { diagnostics: { EffectSetState: "bailout" } },
  { diagnostics: { EffectSetState: "warn" } },
  { outputMode: "lint", environment: { validateNoSetStateInEffects: true } },
] as const)("all_errors promotes bailouts and warnings (%j)", (options) => {
  const result = transformSync("input.tsx", source, {
    reactCompiler: { ...options, panicThreshold: "all_errors" },
  });
  expect(result.fatal).toBe(true);
  expect(result.code).toBe("");
  expect(result.errors[0].code?.name).toBe("EffectSetState");
  expect(result.errors[0].severity).toBe("Error");
  expect(result.errors[0].codeframe).toContain("aborted compilation of this file");
});

it("validates panicThreshold alongside diagnostics", () => {
  const result = transformSync("empty.js", "", {
    reactCompiler: { diagnostics: {}, panicThreshold: "typo" },
  } as never);
  expect(result.fatal).toBe(true);
  expect(result.errors[0].message).toContain("panicThreshold");
});

it.each([
  ["MemoDependencies", "const v = useMemo(() => x + y, [x]);"],
  ["PreserveManualMemo", "const v = useMemo(() => [x, y], [x]);"],
  ["Refs", "const ref = useRef(0); const v = ref.current;"],
  ["RenderSetState", "const [v, set] = useState(0); set(1);"],
] as const)("critical_errors promotes only bailouts for %s", (category, body) => {
  const input = `import { useMemo, useRef, useState } from "react";
    function Component({ x, y }) { ${body} return <div>{v}</div>; }`;
  for (const policy of [undefined, "warn", "ignore", "error"] as const) {
    const result = transformSync("input.jsx", input, {
      reactCompiler: {
        panicThreshold: "critical_errors",
        diagnostics: {
          ...(category === "PreserveManualMemo" && { MemoDependencies: "ignore" as const }),
          ...(policy && { [category]: policy }),
        },
        reportCompilationOutcomes: true,
      },
    });
    expect(result.fatal).toBe(policy === undefined || policy === "error");
    expect(result.compilationOutcomes?.[0].kind).toBe(
      policy === "ignore" || policy === "warn" ? "compiled" : "bailout",
    );
    expect(result.errors.map((d) => d.code?.name)).toEqual(policy === "ignore" ? [] : [category]);
    if (policy === "warn") expect(result.errors[0].severity).toBe("Warning");
  }
});

it("limits the purity exemption to the async component and its callbacks", () => {
  const result = transformSync(
    "input.jsx",
    `async function Server({items}) { return <div>{items.map(() => Math.random())}</div>; }
     function Client() { return <div>{Date.now()}</div>; }
     async function useClock() { "use memo"; return Date.now(); }`,
    { reactCompiler: { diagnostics: { Purity: "bailout" }, reportCompilationOutcomes: true } },
  );
  expect(result.compilationOutcomes?.map((o) => o.kind)).toEqual([
    "compiled",
    "bailout",
    "bailout",
  ]);
  expect(result.errors.map((d) => d.code?.name)).toEqual(["Purity", "Purity"]);
});
