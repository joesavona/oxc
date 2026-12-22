export function List({items}) {
  return <ul>@for (const item of items; key item.id) { <li>{item.name}</li> }</ul>;
}
