//! PROTOTYPE: render each island to HTML on the server (native target).
use yew::ServerRenderer;
use yew_hooks_vdom::*;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    println!("--- Counter\n{}", ServerRenderer::<Counter>::with_props(|| CounterProps { initial: 3 }).render().await);
    println!("--- TodoList\n{}", ServerRenderer::<TodoList>::new().render().await);
    println!("--- SubscribeForm\n{}", ServerRenderer::<SubscribeForm>::new().render().await);
    println!("--- ReorderList\n{}", ServerRenderer::<ReorderList>::new().render().await);
    println!("--- App (all four)\n{}", ServerRenderer::<App>::new().render().await.len());
}
