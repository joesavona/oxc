function tags(registry: Record<string, Tag>, name: string, value: number) {
  return <>
    <{registry[name]} {value} role="row" data:kind={name}>
      https://example.org/ < 3 > 1 /* keep <fake>{braces}</fake> */// still text
      // <NotATag />
      <{this.fallback} />
      <{"custom-tag"} { /* shorthand */ name } />
      <{registry["title"]} /><{registry[1e400]} />
      {value++;}{name, value}
    </{ registry[name] }>
    { ...children; }
    <Script>ordinary {value}</Script>
    <script type="application/json">{"name":"Åsa","fake":"<div>{name}</div>","amp":"&amp;"}</script >
    <script></script>
    <style>p::before { content: "<{text}> &amp;"; }</style
    >
    <style apply={theme} />
    <style>
      {css}
    </style>
    <Row inline=<style>.row { color: red }</style> source=<script>2 < 3</script> />
  </>;
}

export function Preview() @{
  const label = <label />
  const button = <button /> /* a newline terminates the initializer
  */ <main>{label}{button}</main>
}
