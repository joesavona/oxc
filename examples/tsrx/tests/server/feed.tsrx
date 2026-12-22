type Event = { id?: string };
type Props = {
  events: AsyncIterable<Event>;
  prefix: string;
  label: (input: Event | string, position: number) => Promise<string>;
};

export async function Feed({ events, prefix, label }: Props) @{
  @for await (const { id = String(position) } of events; index position; key await Promise.resolve(prefix + id)) {
    const prefix = "Event ";
    const title = await label(id, position);
    <p>{prefix + title}</p>
  } @empty {
    const title = await label(prefix, -1);
    <em>{title}</em>
  }
}
