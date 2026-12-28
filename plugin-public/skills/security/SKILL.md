---
name: security
description: Load for the independent security review of a diff, PR or merge gate — the reviewer's pass, not an implementer's general self-review. An implementer's agent definition may also load it by name for a surface that definition names (for example container hardening, secrets, TLS or deploy credentials). Code-stage checklist — hardcoded credentials, banned cryptography, TLS, injection and path-traversal sinks, SSRF, IDOR, session management, logging, misconfiguration, client-side injection, container hardening, dependency supply chain, and the Saltzer & Schroeder secure-design principles. A stack review lens may send a reader here for the SSRF address lists. The integrity of the project's own controls is in scope and is reviewed with the control-integrity skill. AI/LLM/MCP surfaces (tool schemas, prompt construction, agent loops and configuration, RAG, LLM-generated code) are reviewed with the security-ai-llm skill, not this checklist.
---

<security-review>

Derived from CoSAI CodeGuard and OWASP Top 10:2025 (web). See `references/NOTICE.md` for full
attribution.

<always-apply>

**Hardcoded Credentials**
Grep for: `AKIA`, `AGPA`, `AIDA`, `AROA`, `AIPA`, `ANPA`, `ANVA`, `ASIA` (AWS key-ID prefix
family), `(sk|pk)_(live|test)_` (Stripe secret and publishable),
`sk-ant-` (Anthropic), `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_` (GitHub personal, OAuth,
user-to-server, server-to-server, refresh), `xox[bp]-` (Slack), `AIza` (Google),
`eyJ` (JWT), `-----BEGIN.*PRIVATE KEY-----`. Variable names containing `password`, `secret`,
`key`, `token`, `auth` assigned to string literals. Connection strings with embedded
credentials (`://user:pass@`). Base64-encoded strings near auth code.

A secret-scanning hook's pattern list differs from this one; on a leak investigation check both, never
assume the hook covered it.

**Banned Cryptography**
**Banned (Critical):** MD5, SHA-1, RC4, DES, 3DES, Blowfish, AES-ECB, AES-CBC without MAC.
**Approved:** AES-256-GCM, ChaCha20-Poly1305, SHA-256+, Argon2id, Ed25519/X25519.
Verify CSPRNG for security-sensitive random generation (no Math.random).

**TLS and Certificates**
TLS 1.2+ required (prefer 1.3). Flag TLS 1.0/1.1 or SSL. HSTS: max-age >= 31536000,
includeSubDomains. Verify cert expiration checks, key strength >= 2048-bit, proper
CN/SAN validation.

</always-apply>

<backend>

- Run the ecosystem's advisory audit (`cargo audit`, `cargo deny check`, `npm audit`, equivalent) and
  report advisories with severity. If the advisory database is unreachable, run the no-fetch variant
  against a refreshed local copy — a fetch failure is never "clean".
- `.unwrap()` / `.expect()` and equivalent panicking accessors in handlers/middleware — each
  needs justification or replacement.
- String interpolation in SQL — must use parameterized queries.
- Shell/exec sinks built from untrusted input (command spawn, `system`, subprocess with
  `shell=true`) — use argument arrays / no-shell APIs, never a string-interpolated command
  line. An argument array still lets a value starting with `-` act as an option: put `--` before
  positional untrusted values, or reject a leading `-`.
- User-controlled path segments reaching file APIs — canonicalize and confine to an allowed
  base directory; reject `..`, absolute paths, and symlink escapes.
- Deserialization of untrusted input (native/object deserializers, `pickle`, YAML `load`,
  unsafe binary formats) — use data-only parsers or type-restricted deserialization; never
  reconstruct arbitrary types from attacker-controlled bytes (OWASP A08:2025).
- Auth middleware: token validation, timing attacks, error responses that leak info.
- CORS, CSP headers, cookie flags (HttpOnly, Secure, SameSite).
- Trace user input from entry to storage — identify unvalidated paths.
- Request size limits on all endpoints. Rate limiting on auth/sensitive endpoints.
- Error responses must not leak stack traces, internal paths, or version info.
- Management/admin endpoints isolated with stronger auth.
- Exceptional conditions: error paths fail closed, leak no state, trace or secret, skip no auth or
  validation step, release every resource (an unreleased-on-error handle is a DoS vector), and roll
  back multi-step operations rather than leave partial state (OWASP A10:2025).

**SSRF Prevention**
Verify URL allow-lists. The resolved address must pass an affirmative check, not a list of forbidden
ranges. IPv6 is affirmative: permit only the allocated global unicast block `2000::/3`, minus the
exclusions below. IPv4 has no single allocation to permit, so its check is a list of the non-global
blocks, whether it comes from a stdlib or is hand-written; it fails open on a block it omits, and
the review says which form the code has. A stdlib method named for global unicast is not this check:
Go's `net.IP.IsGlobalUnicast` and `netip.Addr.IsGlobalUnicast` return true for `10.0.0.1`,
`100.64.0.1` and `fc00::1`. The lists below are the one owner for every language lens; their source
is the IANA IPv4 and IPv6 Special-Purpose Address Registries, and for `224.0.0.0/4` the IANA multicast
registry. They are a deliberate superset: they refuse some sub-blocks IANA marks globally reachable
(`192.0.0.9`, `192.0.0.10`, parts of `2001::/23`), which fails closed on purpose; a classifier that
follows IANA per sub-block permits them, and that is not a gap.
- IPv4 non-global blocks: `0.0.0.0/8`, `10.0.0.0/8`, `100.64.0.0/10`, `127.0.0.0/8`, `169.254.0.0/16`,
  `172.16.0.0/12`, `192.0.0.0/24`, `192.0.2.0/24`, `192.88.99.0/24`, `192.168.0.0/16`, `198.18.0.0/15`,
  `198.51.100.0/24`, `203.0.113.0/24`, `224.0.0.0/4`, `240.0.0.0/4`.
- IPv6 exclusions inside `2000::/3`: `2001::/23`, `2001:db8::/32`, `2002::/16`, `3fff::/20`. Outside
  `2000::/3` already refuses `::`, `fc00::/7`, `fe80::/10`, IPv4-mapped and NAT64 `64:ff9b::/96`; an
  IPv4-mapped address is refused even when its IPv4 part is public, so unwrap it first if wanted.

The check holds only on the address the connection uses (resolve once, pin it against rebinding) and
is void when the request goes through any proxy (environment, code configuration or the OS), because
the proxy resolves the name; where the lens names the client, it gives either the client's default and
off switch, or the construction that makes a call direct; a client the lens does not name is a finding
until it shows one of those. A resolver hook does not see a literal host, so check the host the client
will connect to: the parsed URL's host after the client's own normalization, never the input string (WHATWG
`new URL` rewrites `2130706433`, `0x7f.1` and `127.1` to `127.0.0.1`, which the raw string hides). Strip any
brackets and, if it is an address, check it against the same lists, before the call and on each redirect hop,
parsing each `Location` against the current URL. Disable or validate redirects. Flag non-HTTP protocol acceptance.

**IDOR / Authorization**
Resource access must be user-scoped (not just `find(id)`). Deny-by-default auth
middleware. DTOs/allow-lists prevent mass assignment. Flag endpoints missing auth checks.

**Session Management**
Session IDs: CSPRNG-generated, >= 128 bits entropy. Regenerate on auth/privilege changes.
Enforce idle + absolute timeouts server-side. Flag tokens in localStorage/sessionStorage.
Cache-Control no-store on sensitive responses.

**Logging Security**
No secrets/tokens/passwords in log statements. Log injection protection (CR/LF stripping).
Correlation/request IDs on requests.
Security-relevant events are logged at all: auth failures, authz denials, input-validation
failures, and high-value actions (privilege changes, deletes, financial operations).
Something alerts on them, not just captures them; a log nobody watches is not a control
(OWASP A09:2025).

**Security Misconfiguration**
Default/vendor credentials changed before deploy. Unnecessary features, ports, services, and
sample/admin apps disabled (minimize attack surface). Debug mode, verbose errors, and
developer/diagnostic endpoints off in production. Framework, server, and library defaults
hardened rather than left as shipped (OWASP A02:2025).

</backend>

<client-side>

- Raw HTML injection (`{@html}`, `innerHTML`, `outerHTML`, DOM write methods) with untrusted
  data — verify sanitization at the injection point.
- Grep for dynamic code execution patterns (code-from-string constructors, string-based timers).
- CSP: nonce-based or hash-based (not just domain allow-lists).
- Security headers: nosniff, frame denial, referrer policy, permissions policy.
- External links: noopener noreferrer on target=blank.

</client-side>

<docker>

Non-root (USER directive). No --privileged or --cap-add ALL. No docker.sock mounts.
Minimal base image, pinned tags (digest preferred). No secrets in build layers or ENV.
HEALTHCHECK present. Dockerignore excludes env files, data dirs, sensitive files.

</docker>

<ai-llm>

When the target repo or diff has an MCP server or client, tool schemas, prompt construction,
agent loops, agent configuration (MCP config, settings hooks and permission rules, agent, skill and
plugin definitions), memory, RAG/embeddings, or LLM-generated code or output, review that surface
with the `security-ai-llm` skill (load it if it is not already loaded). Do not absorb it into this
checklist. A surface neither lens reaches is named as uncovered in the report.

</ai-llm>

<dependency-audit>

Software supply-chain integrity (OWASP A03:2025).

- Check each new entry or major version bump in dependency manifests (`Cargo.toml`, `package.json`,
  `requirements.txt`, equivalent) against the implementer's report and the licence tiers in the
  `dev-loop` skill's `<dependencies>`. Blocking: unreported; a GPL-family licence; a check that
  failed, was skipped, or was edited to pass without the maintainer's yes; and, where the dispatcher did
  not clear it, any licence not on the proceed list, a git or URL source, or a repository with no such
  check. Flag a licence change on an existing entry.
- Lockfile + digest pinning required — no floating/range refs for security-relevant deps.
- SBOM stored alongside artifacts; provenance attested (Sigstore / SLSA). Verify SBOM
  regenerated if dependencies changed.
- Signature verification at deploy/admission, not just at build time.

</dependency-audit>

<control-integrity>

The project's own controls are in scope when the diff touches one — guard hook, permission gate, sandbox policy, allowlist, CI-config check. Review them with the `control-integrity` skill (load it if it is not already loaded): its CI1–CI5 own the fail-closed rules, and they apply the deny-by-default checks above one level up, to the controls themselves.

</control-integrity>

<secure-design>

**Secure-design checklist** — the eight design principles of Saltzer & Schroeder 1975, *The Protection of
Information in Computer Systems*. Scan all eight on every review: naming each makes an absent one a
*decision*, not an oversight. Where no project rule backs a principle (today: open design, cross-control
mediation), say so rather than skipping it.

- **Economy of mechanism** — the simplest design that meets the requirement; each added mechanism is one more to secure.
- **Fail-safe defaults** — base access on permission granted, not withheld; a control that errors or cannot evaluate denies.
- **Complete mediation** — every access to every object is checked; no cached or bypassed authority.
- **Open design** — security rests on the secrecy of keys, never of the mechanism; flag a design that leans on obscurity.
- **Separation of privilege** — a consequential action needs more than one condition or actor (one actor who both approves and publishes a release satisfies neither).
- **Least privilege** — the minimum authority the job needs; the usual violation is a component that could be narrowed and never was.
- **Least common mechanism** — minimize the mechanisms and trust surfaces shared between actors.
- **Psychological acceptability** — friction that reliably drives a bypass has failed *as security*.

</secure-design>

</security-review>
