# next.rs

A Next.js-style full-stack web framework in which apps are written entirely in Rust.

## Language

### Components

**Server component**:
A component that renders only on the server and is never shipped to the browser. This is the default kind of component.
_Avoid_: RSC, static component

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

### Server actions

**Server action**:
A function that runs only on the server and can be called from a form or an island. Every server action can be reached by any client, so it checks for itself whether the caller may do what it asks.
_Avoid_: Server function, RPC, endpoint

**Action ID**:
The stable name a client uses to call a server action. It stays the same across deploys as long as the function keeps its name and place.
_Avoid_: Action hash, action key
