# MCP authorization checks

Read when the diff implements authorization in an MCP server, client, proxy or authorization server.
Every check cites MCP specification revision 2026-07-28 by page and section: Authorization (`Auth`),
Authorization Security Considerations (`AuthSec`) and Security Best Practices (`SBP`). A server still on
revision 2025-11-25 uses protocol sessions; the back-compat line under State handles covers it. Adapted
from the MCP specification (Apache-2.0) and its Security Best Practices page (CC BY 4.0), earlier
contributions to either not since relicensed MIT; see `NOTICE.md` in this directory.

## Contents

- Authorization spec MUSTs
- Token audience and passthrough
- OAuth proxy consent
- State handles
- Issuer binding and mix-up
- Authorization URLs
- SSRF in metadata and client documents
- Client registration and localhost redirects
- Scopes

## Authorization spec MUSTs

Flag code that breaks any of these.

- PKCE (`AuthSec §Authorization Code Protection`): the client implements PKCE and uses `S256` when
  technically capable. It verifies PKCE support from metadata first: if `code_challenge_methods_supported`
  is absent — in OAuth Authorization Server Metadata or in OpenID Connect discovery metadata — the client
  MUST refuse to proceed.
- Resource indicators (`Auth §Resource Parameter Implementation`): the client sends the RFC 8707
  `resource` parameter, set to the MCP server's canonical URI, in both the authorization request and the
  token request, whether or not the authorization server supports it.
- Token transport (`Auth §Access Token Usage`): the access token goes in the `Authorization: Bearer`
  header on every request, never in the URI query string.
- Token origin (`Auth §Token Handling`): the client MUST NOT send the MCP server any token other than one
  issued by that server's own authorization server.
- Refresh tokens (`AuthSec §Token Theft`, `Auth §Refresh Tokens`): for public clients the authorization
  server MUST rotate refresh tokens; the client keeps refresh tokens confidential in transit and storage,
  and does not assume one will be issued. Tokens are stored securely on both sides.
- Redirects (`AuthSec §Open Redirection`): the client's redirect URIs are registered; the authorization
  server validates them by exact match against the registered values; every redirect URI is `localhost` or
  HTTPS. The client SHOULD use and verify `state`, discarding a result whose `state` is missing or wrong.
- Transport (`AuthSec §Communication Security`): every authorization server endpoint is served over HTTPS.
- Errors (`Auth §Error Handling`): an invalid or expired token gets HTTP 401; insufficient scope gets 403.

## Token audience and passthrough

`Auth §Token Handling`, `AuthSec §Access Token Privilege Restriction`, `SBP §Token Passthrough`.

- A server MUST validate that a token was issued specifically for it as the audience, and reject one that
  does not name it. It accepts only tokens valid for its own resources.
- Token passthrough is an **unconditional** MUST NOT: a server never accepts or transits any other token,
  and when it calls an upstream API it uses a separate token issued by that upstream's authorization
  server, never the one it received from the client. No configuration, proxy role or "pure proxy" design
  makes forwarding acceptable.

## OAuth proxy consent

`SBP §Confused Deputy Problem`, `AuthSec §Confused Deputy Problem`. Applies to a server that fronts a third-party authorization server with a
static client ID. It MUST:

- keep a per-user registry of approved `client_id` values and check it before starting the third-party
  flow;
- show its own consent page naming the client, the third-party scopes and the registered `redirect_uri`,
  with CSRF protection and framing blocked (`frame-ancestors` or `X-Frame-Options: DENY`);
- if consent is tracked in a cookie: `__Host-` prefix, `Secure`, `HttpOnly`, `SameSite=Lax`, signed or
  server-side, bound to the `client_id` rather than to "user has consented";
- match `redirect_uri` exactly against the registered value, never by pattern or wildcard;
- generate `state` from a CSPRNG, store it only after consent is approved, validate it exactly at the
  callback, and make it single-use with a short expiry.

## State handles

`SBP §State Handle Hijacking`. Protocol sessions are gone; servers keep cross-call state in handles passed as
tool arguments.

- A server that implements authorization verifies every inbound request and MUST NOT treat possession of a
  handle as authentication.
- Handles come from a CSPRNG and expire; flag sequential or predictable ones.
- Stored state is keyed server-side as `<user_id>:<handle>`, with the user ID taken from the verified token,
  never from the client; a handle presented by another principal is rejected.
- Back-compat: a server on revision 2025-11-25 applies the same rules to `Mcp-Session-Id`.

## Issuer binding and mix-up

`Auth §Authorization Response Validation`, `SBP §Mix-Up Attacks`, and the changelog.

Before redirecting, the client records the `issuer` from the selected authorization server's validated
metadata, beside the PKCE verifier. It applies this table before sending the code to any token endpoint:

| Metadata `authorization_response_iss_parameter_supported` | `iss` in response | Client action |
|---|---|---|
| `true` | present | compare to the recorded issuer by simple string comparison |
| `true` | absent | reject the response |
| `false` or absent | present | compare to the recorded issuer by simple string comparison |
| `false` or absent | absent | proceed |

- No normalization before comparing: no scheme or host case folding, default-port elision, trailing-slash
  or percent-encoding normalization.
- The table applies to error responses too: on a mismatch the client MUST NOT act on or display `error`,
  `error_description` or `error_uri`.
- An authorization server that sends `iss` MUST advertise `authorization_response_iss_parameter_supported:
  true`. PKCE alone does not stop a mix-up.
- Persisted client credentials MUST be keyed by issuer, MUST NOT be reused with a different authorization
  server, and the client MUST re-register when the authorization server changes.

## Authorization URLs

`SBP §OAuth Authorization URL Validation`. Before a client opens a server-supplied authorization URL:

- allow only `https://`, and `http://` only for loopback during development — an allowlist, not a
  blocklist; `javascript:`, `data:`, `file:` and `vbscript:` are rejected;
- MUST NOT open it through a shell (`sh`, `cmd.exe`, PowerShell); use a non-shell platform API;
- a web-based client sets a CSP that blocks inline script.

## SSRF in metadata and client documents

`SBP §Server-Side Request Forgery (SSRF)`, `AuthSec §Client ID Metadata Document Security`. A client
fetching OAuth metadata from server-supplied URLs (the `resource_metadata` URL, `authorization_servers`,
endpoint URLs) is fetching attacker-chosen URLs: require HTTPS only outside loopback, and apply the
`security` skill's SSRF address lists and connection rules to this fetch. An egress proxy counts only if
the proxy enforces the address policy.

- Flag hand-written address parsing: the specification warns against hand-written IP validation, since
  encoding tricks (octal, hex, IPv4-mapped IPv6) defeat custom parsers. Use a vetted parser or proxy.
- An authorization server that accepts Client ID Metadata Documents fetches a URL chosen by an unknown
  client: the same SSRF controls apply to it.

## Client registration and localhost redirects

- Dynamic Client Registration is deprecated in favour of Client ID Metadata Documents: flag new code that
  adopts it (changelog, Deprecated).
- `SBP §Localhost Redirect URI Impersonation`, `AuthSec §Localhost Redirect URI Risks`: a metadata document proves a domain, not which local process
  listens on a `localhost` redirect. An authorization server shows extra warnings for `localhost`-only
  redirects and displays the redirect hostname; flag one that accepts them silently.
- `SBP §CIMD Trust Policies`: a protected server accepting any HTTPS `client_id` instead of an allowlist of
  trusted domains.

## Scopes

`SBP §Scope Minimization`, `Auth §Scope Selection Strategy`. Flag the specification's common mistakes: every scope published in
`scopes_supported`; wildcard or omnibus scopes (`*`, `all`, `full-access`); unrelated privileges bundled to
avoid later prompts; the whole catalogue returned in every challenge; scope semantics changed without
versioning; claimed scopes treated as sufficient without server-side authorization. Elevation goes through
a targeted `WWW-Authenticate` `scope` challenge.

⚠ When a challenge carries no `scope`, the specification has clients fall back to requesting everything in
`scopes_supported`. So a server that publishes a broad `scopes_supported` and challenges without `scope`
invites a request for every scope, leaving consent as the only narrowing step — check both halves together.
