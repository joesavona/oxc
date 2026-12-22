export function Table(rows: Row[]) {
    return <section title="@for (literal)">
        contact@example.com @format @for sale &#64;
        @for /* header */ (const { items } of rows.filter<Row>(r => r.visible); index i; key `row-${i}`) {
            const visible = items.filter(x => x.active);
            @for (let item of visible; key item.id) {
                <Row data={item}>
                    {item.parts.map(p => <div>@for (const bit of p.bits) { <b>{bit}</b> }</div>)}
                </Row>
            }
        } /* fallback */ @empty { <p>No rows</p> }
        @for (const x of rows) {} literal @empty text
        {/@for/.test("literal")}
    </section>;
}
