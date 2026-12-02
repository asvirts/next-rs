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

### Rendering

**Shell**:
The part of a page sent first: everything outside the first Suspense boundaries. The response status and headers are fixed when the shell is sent.
_Avoid_: Initial chunk, static shell, skeleton

**Suspense boundary**:
A region of a page that is sent with a fallback while its content is still loading, then filled in later in the same response.
_Avoid_: Loading boundary, hole

**Error boundary**:
The region a segment's error page replaces when anything inside it fails.
_Avoid_: Catch block, error page

**Soft navigation**:
Moving to another page of the app without a full page load: only the parts of the page below the layouts the two pages share are replaced, and islands in those layouts keep their state.
_Avoid_: Client-side navigation, SPA navigation

**Slot**:
Server-rendered content passed into an island as its children. The island can place, show and hide it, but never re-render it.
_Avoid_: Donut, hole, portal
