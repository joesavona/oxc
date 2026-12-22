// Reuse the target's keyed-row and hook lowering once per incoming item.
// The surrounding native loop owns iterator closing and backpressure.
import { builders as b } from "@tsrx/core";

function renderBlock(origin, body, render) {
  const { start, end, loc } = origin;
  return { type: "JSXCodeBlock", start, end, loc, body, render, metadata: { path: [] } };
}

export function lowerAsyncLoops(loops, used) {
  let serial = 0;
  function fresh(label, at) {
    let name;
    do {
      name = "$" + label + ++serial;
    } while (used.has(name));
    return () => b.id(name, at);
  }

  // Rewrite innermost loops first, on the backend tree only.
  for (const { loop, inParams } of loops.toReversed()) {
    const { right, index, empty } = loop;
    const result = fresh("rows", loop);
    const count = fresh("count", index ?? loop);
    const value = fresh("item", loop.left);
    const child = fresh("child", loop.body);

    const single = {
      ...loop,
      await: false,
      right: b.array([value()]),
      index: null,
      key: loop.key ?? (index && b.id(index.name, index)),
    };
    delete single.empty;
    delete single.emptyKeyword;
    const append = (origin, template) =>
      b.for_of(
        b.const(child()),
        renderBlock(origin, [], template),
        b.stmt(b.call(b.member(result(), "push"), b.await(child()))),
        false,
        origin,
      );

    const setup = [b.const(result(), b.array())];
    const iteration = [];
    if (index || empty) {
      setup.push(b.let(count(), b.literal(0)));
      const next = b.update("++", count());
      iteration.push(index ? b.let(index, next) : b.stmt(next));
    }
    iteration.push(append(loop.body, single));
    setup.push(b.for_of(b.const(value()), right, b.block(iteration, loop.body), true, loop));

    // Route a genuinely empty source through the target's lazy @empty
    // callback. A row that produced no children still counts as an item.
    if (empty) {
      const fallback = {
        ...loop,
        await: false,
        right: b.array(),
        key: null,
        index: null,
        left: b.const(value()),
        body: { ...loop.body, body: [] },
        metadata: { path: [] },
      };
      setup.push(
        b.if(b.unary("!", count()), b.block([append(empty, fallback)]), null, loop.emptyKeyword),
      );
    }

    const block = renderBlock(loop, setup, b.jsx_expression_container(result(), loop));
    // JS default parameters must stay synchronous. React's server renderer
    // can settle the promised children of a fragment created there.
    const replacement = inParams
      ? b.set_location(
          b.jsx_fragment([b.jsx_expression_container(b.call(b.arrow([], block, true)), loop)]),
          loop,
        )
      : block;
    for (const name of Object.keys(loop)) delete loop[name];
    Object.assign(loop, replacement);
  }
}
