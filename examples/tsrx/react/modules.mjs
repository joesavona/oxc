// The React example compiles lexical submodules for the same ESM target as
// their importer. A name such as "server" has no deployment or RPC semantics.
const key = (node) => node.start + ":" + node.end;
const rangeKey = ([start, end]) => start + ":" + end;
const make = (at, type, fields) => ({ type, start: at.start, end: at.end, ...fields });
const ident = (at, name) => make(at, "Identifier", { name });
const literal = (at, value) => make(at, "Literal", { value, raw: JSON.stringify(value) });

function exported(at, declaration) {
  return make(at, "ExportNamedDeclaration", {
    declaration,
    specifiers: [],
    source: null,
    exportKind: "value",
    attributes: [],
  });
}

function namespaceImport(local, from) {
  return make(local, "ImportDeclaration", {
    specifiers: [make(local, "ImportNamespaceSpecifier", { local })],
    source: literal(local, from),
    importKind: "value",
    attributes: [],
    phase: null,
  });
}

/** Split an analyzed OXC program without changing its authored tree or offsets. */
export function splitModules(program, filename, semantic, comments = []) {
  const directoryEnd = Math.max(filename.lastIndexOf("/"), filename.lastIndexOf("\\")) + 1;
  const directory = filename.slice(0, directoryEnd);
  // Give every virtual file a URL-safe name while keeping the mapping injective.
  const basename = filename
    .slice(directoryEnd)
    .replace(/[^a-zA-Z0-9_.-]/gu, (c) => "~" + c.codePointAt(0).toString(16) + "~");
  const files = [];
  const declarations = new Map();
  const bindings = new Map();
  const imports = [];
  const replacements = new Map();

  function fail(at, message) {
    throw Object.assign(new SyntaxError(message), {
      filename,
      start: at.start,
      end: at.end,
    });
  }

  function file(path, anchor, body) {
    const output = { path, anchor, body, hoisted: [], comments: [] };
    files.push(output);
    return output;
  }

  // Index whole statement lists before linking. Imports can precede their
  // declarations and siblings may import each other.
  function index(body, current, parent, inNamespace = false) {
    const env = { parent, quoted: new Map() };
    for (const stmt of body) {
      const node = stmt.type === "ExportNamedDeclaration" ? (stmt.declaration ?? stmt) : stmt;
      if (node.type === "TSRXModuleDeclaration") {
        const { id } = node;
        const childBody =
          node.body?.type === "TSRXModuleDeclaration"
            ? [exported(node.body, node.body)]
            : (node.body?.body ?? []);
        // The quoted name is never used as a path.
        const stem = basename + ".module-" + id.start;
        const child = file(directory + stem + ".tsx", node, childBody);
        const decl = {
          stmt,
          id,
          owner: current,
          child,
          from: "./" + stem + ".js",
          exported: stmt !== node,
          inNamespace,
          aliases: new Map(),
        };
        declarations.set(key(node), decl);
        if (id.type === "Identifier") {
          bindings.set(key(id), decl);
        } else {
          if (env.quoted.has(id.value)) fail(id, "Duplicate quoted submodule " + id.raw);
          env.quoted.set(id.value, decl);
        }
        index(childBody, child, env);
      } else if (node.type === "TSModuleDeclaration" && node.body) {
        index(node.body.body, current, env, true);
      } else if (
        node.source
        && [
          "TSRXImportDeclaration",
          "ImportDeclaration",
          "ExportNamedDeclaration",
          "ExportAllDeclaration",
        ].includes(node.type)
      ) {
        imports.push({ node, env, current, inNamespace });
      }
    }
  }

  const entry = file(filename, program, program.body);
  index(program.body, entry, null);
  if (!declarations.size && !imports.some(({ node }) => node.type === "TSRXImportDeclaration")) {
    return new Map([[filename, program]]);
  }

  const scopeById = new Map(semantic.scopes.map((scope) => [scope.id, scope]));
  const owners = new Map();
  function owner(scopeId) {
    if (!owners.has(scopeId)) {
      const scope = scopeById.get(scopeId);
      owners.set(
        scopeId,
        scope.parent == null
          ? entry
          : (declarations.get(rangeKey(scope.range))?.child ?? owner(scope.parent)),
      );
    }
    return owners.get(scopeId);
  }

  const names = new Set([
    ...Object.keys(semantic.unresolved),
    ...semantic.symbols.map((s) => s.name),
  ]);
  function fresh(name) {
    let local = name + "$module";
    while (names.has(local)) local += "$";
    names.add(local);
    return local;
  }

  const resolved = new Map();
  for (const symbol of semantic.symbols) {
    const module = bindings.get(rangeKey(symbol.range));
    if (module) {
      for (const ref of symbol.references) resolved.set(rangeKey(ref.range), module);
    }
  }

  const sources = new Set();
  const renamedBindings = new Map();
  for (const { node, env, current, inNamespace } of imports) {
    let target;
    if (node.type === "TSRXImportDeclaration") {
      sources.add(key(node.source));
      target = resolved.get(key(node.source));
      if (!target) {
        fail(node.source, node.source.name + " does not resolve to a lexical submodule.");
      }
    } else {
      for (let scope = env; scope && !target; scope = scope.parent) {
        target = scope.quoted.get(node.source.value);
      }
      if (!target) continue;
    }
    const linked = { ...node, source: literal(node.source, target.from) };
    if (node.type === "TSRXImportDeclaration") {
      linked.type = "ImportDeclaration";
      linked.attributes ??= [];
      linked.phase = null;
    }
    if (inNamespace && linked.type === "ImportDeclaration") {
      // TypeScript only permits external imports at file scope. Hoist each
      // binding under a fresh name and rewrite just its resolved references.
      linked.specifiers = linked.specifiers.map((spec) => {
        const name = fresh(spec.local.name);
        renamedBindings.set(key(spec.local), name);
        return { ...spec, local: { ...spec.local, name } };
      });
      current.hoisted.push({ at: node.start, statement: linked });
      replacements.set(node, null);
    } else {
      replacements.set(node, linked);
    }
  }

  function alias(decl, output, ref) {
    const { id } = decl;
    const at = output === decl.owner ? id : ref;
    let hoist = decl.aliases.get(output);
    if (!hoist) {
      const local = output === decl.owner && !decl.inNamespace ? id : ident(at, fresh(id.name));
      hoist = { at: at.start, local, statement: namespaceImport(local, decl.from) };
      output.hoisted.push(hoist);
      decl.aliases.set(output, hoist);
    } else {
      hoist.at = Math.min(hoist.at, at.start);
    }
    return hoist.local;
  }

  const renamedRefs = new Map();
  for (const symbol of semantic.symbols) {
    const module = bindings.get(rangeKey(symbol.range));
    for (const ref of symbol.references) {
      const refKey = rangeKey(ref.range);
      const output = owner(ref.scope);
      if (sources.has(refKey)) continue;
      let name = renamedBindings.get(rangeKey(symbol.range));
      if (module) {
        const [start, end] = ref.range;
        name = alias(module, output, { start, end }).name;
      } else if (output !== owner(symbol.scope)) {
        const [start, end] = ref.range;
        fail(
          { start, end },
          'Submodule captures "'
            + symbol.name
            + '". Declare or explicitly import the binding in this module.',
        );
      }
      if (name && name !== symbol.name) renamedRefs.set(refKey, name);
    }
  }

  for (const decl of declarations.values()) {
    let replacement = null;
    if (decl.exported) {
      const { id, stmt } = decl;
      if (decl.inNamespace) {
        if (id.type !== "Identifier") {
          fail(id, "A TypeScript namespace export needs an identifier.");
        }
        replacement = exported(
          stmt,
          make(stmt, "TSImportEqualsDeclaration", {
            id,
            moduleReference: alias(decl, decl.owner),
            importKind: "value",
          }),
        );
      } else {
        replacement = make(stmt, "ExportAllDeclaration", {
          exported: id,
          source: literal(id, decl.from),
          exportKind: "value",
          attributes: [],
        });
      }
    }
    replacements.set(decl.stmt, replacement);
  }

  // One authored token can be both a reference and a property or export
  // name. Retain the public name when expanding shorthand after a rename.
  function rewrite(node) {
    if (!node || typeof node.type !== "string") return node;
    if (replacements.has(node)) return replacements.get(node);
    if (node.type === "Identifier" || node.type === "JSXIdentifier") {
      const name = renamedRefs.get(key(node));
      if (name) return { ...node, name };
    }
    let copy;
    for (const [field, child] of Object.entries(node)) {
      if (!child || typeof child !== "object" || field === "parent") continue;
      if (
        (field === "key" && node.computed === false)
        || field === "exported"
        || field === "imported"
      ) {
        continue;
      }
      const next = Array.isArray(child) ? rewriteList(child) : rewrite(child);
      if (next !== child) (copy ??= { ...node })[field] = next;
    }
    if (copy && node.type === "Property" && node.shorthand) copy.shorthand = false;
    return copy ?? node;
  }

  function rewriteList(list) {
    let copy;
    for (const [i, node] of list.entries()) {
      const next = rewrite(node);
      if (next !== node) copy ??= list.slice(0, i);
      if (copy && (next !== null || node === null)) copy.push(next);
    }
    return copy ?? list;
  }

  // Preorder places a containing module before any of its children.
  for (const comment of comments) {
    const output = files.findLast(
      ({ anchor }) => comment.start >= anchor.start && comment.end <= anchor.end,
    );
    (output ?? entry).comments.push(comment);
  }

  return new Map(
    files.map((output) => {
      let statements = output.body;
      if (output.hoisted.length) {
        // ESM evaluates imports in source order, including those moved to
        // file scope from a namespace. Keep the directive prologue first.
        const hoisted = output.hoisted.toSorted((a, b) => a.at - b.at);
        const ordered = [];
        let i = 0;
        for (const stmt of statements) {
          if (stmt.directive == null) {
            while (i < hoisted.length && hoisted[i].at < stmt.end) {
              ordered.push(hoisted[i++].statement);
            }
          }
          ordered.push(stmt);
        }
        for (; i < hoisted.length; i++) ordered.push(hoisted[i].statement);
        statements = ordered;
      }
      const body = rewriteList(statements);
      const { anchor } = output;
      return [
        output.path,
        {
          ...program,
          start: anchor.start,
          end: anchor.end,
          body,
          sourceType: "module",
          comments: output.comments,
          hashbang: output === entry ? program.hashbang : null,
        },
      ];
    }),
  );
}
