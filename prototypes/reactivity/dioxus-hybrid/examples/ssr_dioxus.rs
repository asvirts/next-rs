//! PROTOTYPE: render each island to HTML on the server (native target).
use dioxus::prelude::*;
use dioxus_hybrid::*;

fn render(mut dom: VirtualDom) -> String {
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn main() {
    println!("--- Counter\n{}", render(VirtualDom::new_with_props(Counter, CounterProps { initial: 3 })));
    println!("--- TodoList\n{}", render(VirtualDom::new(TodoList)));
    println!("--- SubscribeForm\n{}", render(VirtualDom::new(SubscribeForm)));
    println!("--- ReorderList\n{}", render(VirtualDom::new(ReorderList)));
}
