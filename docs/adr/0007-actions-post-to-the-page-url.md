# Server actions POST to the page URL and return a result plus a page refresh

Every server action call is a `POST` to the URL of the page it was made from. A call from an island carries a `next-action: <id>` header and a JSON body, using the same codec as island props. A plain `<form>` posts urlencoded or multipart data with the action ID in a hidden field. A JS call gets a response that starts with one JSON envelope line (ok with the value, an error digest, or a redirect). If the action revalidated anything the current page shows, a partial-HTML refresh of that page streams after the envelope in the same response, in the soft-navigation format (ADR-0005). A form posted without JS gets the whole page rendered again as an ordinary HTML response, with the action's result readable during that render. An action that redirects gets a `303`.

We chose this because it gives the result and the fresh UI in one round trip, and because no-JS forms need to post to a page URL anyway to get that page back. One endpoint then serves both paths, and the refresh reuses the HTML writer instead of adding a second format. Next.js makes the same choice for the same reasons. Evidence: [Prior art: SSR streaming, hydration, islands, server functions](https://github.com/asvirts/next-rs/issues/6) and [Server actions](https://github.com/asvirts/next-rs/issues/13).

## Considered Options

- **A dedicated `/_next/action/<id>` endpoint returning JSON:** easy to route, rate-limit and log separately, but the client needs a second request to see revalidated data, and no-JS forms still need a page-URL path, so there would be two ways in.
- **POST to the page URL with a JSON-only response:** simpler envelope, but it costs the same extra round trip and briefly shows stale UI after every mutation.

## Consequences

- Middleware and page routing see action POSTs. Middleware runs before every action, so it is a place to authenticate them, but it must not assume a POST to a page URL is unusual.
- The response is a two-part stream (envelope, then optional HTML), which the JS loader has to parse. How the refresh updates the client router cache belongs to the client router.
- With JS off, refreshing the page after a form post shows the browser's "resubmit?" prompt unless the action redirects. Actions that want Post/Redirect/Get call `next::redirect(..)`.
