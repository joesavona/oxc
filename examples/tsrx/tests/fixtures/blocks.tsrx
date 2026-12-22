export const greeting = @{ const name = "Ada"; <span>{name}</span> };
export const Empty = () => @{};
export const expression = () => (@{ <strong/> });
export const panel = function ({ title }) @{ <section>{title}</section> };
export const layout = { heading({ title }) @{ <h1>{title}</h1> } };

export class Frame {
  render() @{ <main>{greeting}</main> }
}

export function Document({ ready }: { ready: boolean }) @{
  "use memo";
  if (!ready) return null;
  const count = 3;
  <main>
    @{ const count = 1; <i>{count;}</i> }
    <b>{count}</b>
  </main>
}
