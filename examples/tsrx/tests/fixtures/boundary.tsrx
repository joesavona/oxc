export function Panel({ tab, renderTab }) @{
  @try {
    @switch (tab) {
      @case "home": {
        <h1>Home</h1>
      }
      @case "details": {
        const heading = tab.toUpperCase();
        <h2>{heading}</h2>
        <article>{renderTab()}</article>
      }
      @default: { <p>Unknown tab</p> }
    }
  } @pending {
    <p>Loading…</p>
  } @catch ({ message }: Error, retry: () => void) {
    <button onClick={retry}>{message}</button>
  }
}

export const Pending = () => <aside>@try { <User/> } @pending { <Spinner/> }</aside>;
export const Catch = () => <aside>@try { <User/> } @catch { <Offline/> }</aside>;
