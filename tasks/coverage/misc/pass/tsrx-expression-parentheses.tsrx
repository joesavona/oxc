const shorthand = () => @{ <b/> };
const expression = () => (@{ <b/> });
const condition = () => (@{ <b/> }) ? first : second;
const ratio = (@if (ready) { <b/> }) / 2;
const bits = (@for (const x of xs) {}) << 1;
const comparison = (<style/>) < n;

function statements(flag: boolean) {
  start();
  <label />
  if (flag) <b/>; else <i/>;
  (<span/>);
  (<script>"🦀"</script>) + suffix;
}

function sequence(flag: boolean) {
  // In a statement list the first tag is already complete.
  <span/>
  <span/>
  if (flag) <span/>
  // This parenthesized element is an expression statement.
  (<span/>);
}
