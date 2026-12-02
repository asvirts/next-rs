# next.rs

A Next.js-style full-stack web framework in which apps are written entirely in Rust.

## Language

### Components

**Server component**:
A component that renders only on the server and is never shipped to the browser. Route files and async components are server components.
_Avoid_: RSC, static component

**Shared component**:
A component that can render both in a server component and inside an island. It reaches the browser only as part of an island that renders it.
_Avoid_: Client component, universal component

**Island**:
A component marked `#[client]` that is server-rendered and then hydrated in the browser as WASM. Its props cross from server to client.
_Avoid_: Client component, hydrated component, widget

### Reactivity

**Signal**:
A copyable handle to a piece of an island's state. Reading it inside a reactive scope subscribes that scope to its changes.
_Avoid_: State hook, atom, observable

**Action**:
An island's handle on a server action: it carries the call's pending state and its latest result.
_Avoid_: Mutation, async hook
