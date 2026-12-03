# error.rs is a server component with an opaque `next::Error`

In Next.js, `error.js` must be a Client Component: it renders in the browser and gets only a digest of server errors. In next.rs, `error.rs` is a server component. It receives `&next::Error`, an opaque boxed error (anyhow-like, `Send + Sync`) that any `std::error::Error` converts into with `?`. It can downcast to the app's own error types and read the source chain. Its `Display` shows the full message in dev and a digest in prod, with the full error logged next to the digest, so printing `{error}` never leaks server details. `NotFound` and `Redirect` also convert into `next::Error`, but boundaries pull them out first: Redirect is handled by the framework, and NotFound goes to the nearest `not_found.rs`. error.rs can render islands, and `next` ships a `Retry` island that re-requests the segment.

We chose this because errors happen on the server, where the error value lives. Handling them there means the error type never has to be serialized to the browser, error pages can use server data, and an app can match on its own error enum with `downcast_ref`. A single opaque error keeps every component's return type `next::Result<impl View>` without threading an app error type through the framework. Evidence: [Rendering pipeline](https://github.com/asvirts/next-rs/issues/12).

## Considered Options

- **error.rs as an island (Next's model):** it could recover state in the browser without a round trip, but it would get only a serialized digest and couldn't use server data.
- **A typed per-app error enum (`Result<_, AppError>`):** exhaustive matching, but every library error needs a `From` impl and the whole framework becomes generic over `E`.

## Consequences

- Recovering from an error is a server round trip (`Retry` re-requests the segment), not a local state reset.
- Panics in islands aren't caught by error.rs. A WASM trap makes every island inert while the server HTML keeps working (the JS loader logs it and shows it in the dev overlay).
- Next developers have to unlearn `'use client'` in error files; the concept guide must call this out.

## Amendment (2026-12-03)

"A digest in prod" means while rendering a request in production. Outside a request, such as in a startup log, and in dev and tests, `Display` shows the full message. The digest is a hash of the error's message chain, so the same error gets the same digest across requests and restarts, as Next's does, and it is no secret. `Debug` shows the full chain.
