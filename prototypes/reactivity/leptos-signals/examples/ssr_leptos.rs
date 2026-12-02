//! PROTOTYPE: render each island to HTML on the server (native target).
use leptos::prelude::*;
use leptos_signals::*;

fn main() {
    let owner = Owner::new();
    owner.with(|| {
        println!("--- Counter\n{}", view! { <Counter initial=3 /> }.to_html());
        println!("--- TodoList\n{}", view! { <TodoList /> }.to_html());
        println!("--- SubscribeForm\n{}", view! { <SubscribeForm /> }.to_html());
        println!("--- ReorderList\n{}", view! { <ReorderList /> }.to_html());
    });
}
