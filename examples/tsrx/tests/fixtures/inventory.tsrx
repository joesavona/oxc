interface Row {
  id: number;
  title: string;
}

export function Inventory({ rows, status }: { rows: Row[]; status: number }) @{
  @if (status === -1) {
    <p>Offline</p>
  } @else if (status === 0) {
    <p>Loading</p>
  } @else {
    <ul>@for (const { id, title } of rows; index i; key id) {
      const label = (i + 1) + ". " + title;
      <li data-id={id}>{label}</li>
    } @empty {
      <li key="empty">No rows</li>
    }</ul>
  }
}
