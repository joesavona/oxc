// Neither apparent line comment is JS trivia.
const text = <p>@for// @for// sale</p>;

// Two adjacent comments after the keyword and after the clause.
const loop = <p>@for /* a */ // )
    (const x of xs; key x.id) { <Row /> }
    /* first */ /* second */ @empty // {
    { <Empty /> } tail</p>;

// The '*' in the first opener cannot also close that comment.
const overlap = <p>@for /*/ ) */(let x of xs) { <>{x}</> }</p>;
