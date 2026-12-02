# CSRF protection for server actions is an Origin check, not tokens

A server action runs only if all of these hold:
- the request is a `POST` with a JSON, urlencoded or multipart body;
- its `Origin` host matches `Host` (or the forwarded host an adapter trusts), or appears on a configured allowlist (a request with no `Origin` is rejected);
- the body is within the action's size limit, 1 MB unless raised with `#[server(body_limit = "..")]`.

The input is decoded only into the action's declared serde type. There are no CSRF tokens, and no values are sealed or encrypted into the page. Values bound into a form with `.bind(..)` are plain hidden fields. Whether the caller may do what it asks is checked inside each action.

We chose this because a token has to be embedded in the HTML. Then a static, SSG or partially prerendered page would either be per-user, which makes it uncacheable, or need an extra request to fetch a token. Every browser we target sends `Origin` on a `POST`, which gives the same cross-site protection with no state at all. Next.js does the same. Evidence: [Prior art: SSR streaming, hydration, islands, server functions](https://github.com/asvirts/next-rs/issues/6) and [Server actions](https://github.com/asvirts/next-rs/issues/13).

## Considered Options

- **Origin check plus a double-submit CSRF token:** defense in depth, and it also covers attacks from sibling subdomains, but every form and call needs a token, which conflicts with static and prerendered pages.
- **Relying on `SameSite` cookies:** no framework machinery at all, but apps that use other cookie settings or header-based auth would get no protection by default.
- **Sealing bound values (Next's closure encryption):** stops clients reading or changing bound values, but needs a key shared by every server instance and can be mistaken for authorization. It is noted as a possible later `next::Sealed<T>`.

## Consequences

- Clients that send no `Origin` (curl, server-to-server) can't call actions; they should use route handlers.
- An attacker on a sibling subdomain that the allowlist trusts is not stopped by the framework.
- Every action is a public endpoint whose input is fully under the client's control, bound values included. The docs must say so loudly.
