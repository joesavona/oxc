export function Report({ status, rows }: Props) @{
    const caption = titleFor(rows)
    <main title={caption}>@try {
        @if (status === "ready") {
            @switch (rows.length) {
                @case 0: {
                    <h2>{caption}</h2>
                    const message = "Nothing to display";
                    {message;}
                }
                @default: {
                    @for (const row of rows; index i; key row.id) {
                        <p>{i}. {row.title}</p>
                    }
                }
            }
        } @else if (status === "offline") {
            <p>Offline</p>
        } @else {
            <Refresh/>
        }
    } @pending {
        <Spinner/>
    } /* preserve this comment */ @catch ({ message }: Error, reset: () => void) {
        <button onClick={reset}>{message}</button>
    }</main>
}

export default @{ <Report {...props}/> };
