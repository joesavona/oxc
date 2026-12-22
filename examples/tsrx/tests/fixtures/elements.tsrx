export const Link = ({ active, href, ...props }) => @{
  const tag = active ? 'a' : 'span';
  <>
    // Select the link once.
    <{tag} {...props} {href} title="&ldquo;TSRX&rdquo; &amp; TSX">
      /* Keep both named and numeric entities. */
      &alpha;&#x1F30D;<Icon<number> size={12}/> <!-- plain text -->
    </{tag}>
    <style> a { color: navy } </style>
    <script>if (3 < 5) { console.log("&amp;") }</script>
    <script>{active ? "activate()" : ""}</script>
  </>
}
