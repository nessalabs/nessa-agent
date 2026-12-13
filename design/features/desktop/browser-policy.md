# Browser host patterns and policy

## User intent

An in-app browser keeps a sign-in only for hosts an organization or the
person has allowed, and it can be told to use a proxy and extra certificate
authorities. When the allowlist later permits less, open pages have to close
and open again on the new list. When the proxy or the certificate bundle
changes, the webview has to close, take the new setting, and open again,
because a live webview keeps the old network configuration.

This slice is the typed policy and the host matcher it uses. It does not
draw a window, write a Cedar policy, or apply a webview. Those belong to
later tracks. Sandbox egress still matches with its own helper; this crate
is what that helper can later call.

## Invariants

- A `HostPattern` stores a normalized host: ASCII lowercase DNS, or one
  canonical IP. An IPv4-mapped IPv6 address is that IPv4 address.
- A wildcard is a single leading `*.` plus a suffix. `evilcorp.example` does
  not match `*.corp.example`. The suffix itself does not match the wildcard.
- The default scope refuses `*` and a wildcard whose suffix is a single
  label (`*.com`, `*.example`). `WildcardScope::Broad` allows a single-label
  suffix and still refuses `*`.
- A pattern port matches only that port. A pattern with no port matches any
  port from 1 to 65535. Port 0 matches nothing.
- `PatternSet::is_shrink_of` is coverage, not a shorter list. A set shrinks
  when one of its previous patterns is not covered by any pattern in the new
  set. Replacing exact names with a wildcard that covers them is not a shrink.
  Replacing a wildcard with a narrower name is.
- A `BrowserPolicy` allowlist is a `PatternSet` that refuses a single-label
  wildcard by asking the pattern. Empty means no host is allowed.
- Decode refuses a document whose proxy endpoint is not a host and a port
  wry can turn into an `nw_endpoint` (non-empty host, no interior NUL, port
  1–65535, kind `http` or `socks5`). It does not substitute "no proxy".
- Invalid allowlist entries and certificate entries inside a capped list are
  omitted and reported by index and fault. The report does not contain the
  rejected text. A list longer than its cap refuses the document.
- Duplicate JSON keys, including keys that differ only by a `\u` escape, refuse
  the document. The decoder does not keep one of the copies.
- Certificate equality is the SHA-256 of the DER encoding. PEM whitespace is
  not a change. A bundle entry has to parse as an X.509 CA.
- `revision_follows` is the same source and a strictly greater revision.
  A different source is a different sequence.
- `PolicyDiff::close_and_reopen` is the allowlist shrink.
  `close_apply_reopen` is a proxy change or a CA bundle change.
  Agent access and source are visible on the diff and are not those signals.
- This crate does not decide who may install a policy. The source is a fact
  the caller stores. Cedar stays the authorization owner, in a later track.
- No clock read and no process start.

## Requirements

- **HOSTPAT-001** [property]: For every pattern and host in the finite set, a match is the label-boundary rule on the normalized name, and case, one trailing dot, and an IPv4-mapped address do not form a second name.
  Required scenarios: finite-match
- **HOSTPAT-002**: A pattern rejects credentials, a scheme, a path, an empty label, a bare `*`, a single-label wildcard unless the caller opts into broad scope, a wildcard on an IP, and a port that is zero, padded, or out of range. `evilcorp.example` does not match `*.corp.example`.
  Required scenarios: credentials, scheme-and-path, broad-wildcard, address-boundary, port
- **HOSTPAT-003** [property]: Over the finite lattice of pattern sets, shrink is exactly the existence of a host and port the previous set allows and the next set does not, a set does not shrink from itself, and growth is shrink with the arguments swapped.
  Required scenarios: finite-shrink
- **BROPOL-001**: `http` and `socks5` endpoints with a normalized host and a port from 1 to 65535 decode. An empty host, an interior NUL, a missing port, userinfo, an unsupported scheme, and a wildcard host do not decode into a policy. The host string handed to wry has no brackets and no NUL; an IPv6 URL authority is bracketed.
  Required scenarios: proxy-endpoint
- **BROPOL-002**: Invalid allowlist and CA entries are skipped and named by index and fault. The decoded policy does not contain the rejected text. A document that is not one JSON object, repeats a key, asks for an unknown agent access, or exceeds a list cap does not decode.
  Required scenarios: skip-entries, refuse-document
- **BROPOL-003**: Allowlist shrink is distinct from a proxy or CA change, and a later revision of the same source is strictly greater.
  Required scenarios: shrink-versus-proxy, revision

## Alternatives

- Matching inside `nessa-sandbox`'s `HostName`. That type validates an egress
  label and does not match, fold case, or accept an IP. Changing it would
  change sandbox construction in a track that does not own the sandbox.
  The runner's `host_matches` strips every trailing dot and lowercases only
  at match time; this crate rejects more than one trailing dot at parse.
- Putting the policy types in `nessa-types`. That crate takes no dependencies,
  and its module note says policy stays in the owning crate.
- One crate for both. Egress would then depend on proxy and certificate
  types it does not use. The matcher crate is the shared one.
- A public-suffix list so `*.co.uk` is broad. That is a dataset this slice
  does not vendor. The rule here is structural: a default wildcard suffix
  has two or more labels. `*.co.uk` is accepted, and the design says so.
- Dropping an invalid proxy and continuing with no proxy. wry 0.55 unwraps
  `nw_endpoint_t::try_from` on macOS, and a missing proxy also sends traffic
  somewhere else. The document fails instead.
- Treating shrink as "fewer patterns". `*.corp.example` is one pattern and
  covers many exact names. Cardinality would close the browser when the list
  gets stricter in spelling only, and would miss a real shrink that replaces
  a wildcard with a different wildcard.
- Serde derives on the domain types. Domain modules do not take a serializer.
  `infrastructure::document` is the only JSON reader, and it refuses duplicate
  keys before `serde_json` keeps one of them.
- Checking certificate expiry. That reads the clock and makes the same
  document decode differently later. Expiry belongs to the webview that
  uses the certificate, not to the value.

## Plan

- [x] `matcher` `nessa-host-pattern`: parse, match, cover, and shrink a set.
- [x] `policy` `nessa-browser-policy`: policy value, proxy, CA bundle, diff.
- [x] `document` JSON decode and encode. Invalid list entries are dropped by index. A bad proxy, a duplicate key, or an over-cap list refuses the document.
- [ ] `webview` Closing and reopening views for a shrink or a proxy change is still open. Navigation, frames, pop-ups, and downloads are enforced by [Browser policy enforcement](browser-enforcement.md).
- [ ] `cedar` A later track decides who may publish an org policy.
- [ ] `egress` A later track can call this matcher from sandbox egress.

## Adversarial review

Recorded with the implementation. The checks below are the ones that fail
when the rule is broken; the local gate's revert probes are named in the
pull request.

- Coverage shrink, not length. The lattice includes a wildcard replaced by
  the exact names under it (not a shrink) and a wildcard replaced by a
  different suffix (a shrink). A witness host is `zz.` plus the suffix, which
  is not one of the exact names in the lattice, so a set of exact names cannot
  pretend to cover the wildcard.
- IPv4-mapped addresses compare equal to the dotted IPv4 form, so an allowlist
  entry of one form does not miss the other.
- `user:password@` and `https://` are rejected by the grammar and the DNS
  label alphabet, not by a list of bad characters. The dropped-entry report
  stores an index and a fault, so a password or a private-key PEM is not
  copied into the error.
- Duplicate keys are refused by a scan of the text, including a key written
  with `\u`, before the JSON value keeps whichever copy it sees last.
- An over-long allowlist refuses the document instead of keeping a prefix.
  Keeping a prefix would publish a policy the document did not end on.
- Proxy validation is the endpoint wry passes to `nw_endpoint_create_host`:
  a separate host and port, host without brackets or NUL, port in range.
  `https` is not mapped onto HTTP CONNECT.
- Revert probes, each restored before the suite was re-run: dropping the
  label dot in `dns_under` fails `spec_hostpat_002_address_boundary` on
  `evilcorp.example`; `is_shrink_of` returning false fails
  `prop_hostpat_003_finite_shrink`; `ProxyConfig::new` accepting port 0 fails
  `spec_bropol_001_proxy_endpoint`; skipping the key scan makes
  `spec_bropol_002_refuse_document` accept a repeated `revision` and keep 2.

## Verification

- `prop_hostpat_001` and `spec_hostpat_002_*` in `crates/nessa-host-pattern/tests/pattern.rs`.
- `prop_hostpat_003` in the same file.
- `spec_bropol_001_proxy_endpoint`, `spec_bropol_002_*`, and `spec_bropol_003_*` in `crates/nessa-browser-policy/tests/policy.rs`.

No state page in this slice. The close and reopen ordering is the webview
track's model; this diff is the input that model reads. No evaluation story:
nothing a person can do in a conversation changes here.
