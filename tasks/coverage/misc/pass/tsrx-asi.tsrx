const view = () => (@{});
const passes = () => @{
    const small = count
        < limit;
    const enabled = test<T>(small)
    <>{enabled;}</>
};

@sealed class Widget {
    render<T extends Props>(opts: T): View @{
        const props: T = opts
        <Card<T> {...props}/>
    }
}
function* labels() { yield @if (active) { <Label/> }; }
const promise = async () => await @try {} @pending {};
const stream = @for await (const item of source) { <Item {item}/> } @empty {};
