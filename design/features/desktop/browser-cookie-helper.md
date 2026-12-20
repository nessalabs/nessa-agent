# Browser cookie helper

## User intent

A person at a company whose sign-in page accepts a session only when the
browser sends a short-lived token from a local device agent can sign in from
the in-app browser. Other browsers get that token from a vendor extension,
which the in-app browser cannot run. The person lists the sign-in host and a
helper command in `enterprise-auth.json`. Before the page needs it, the
browser runs the helper and puts its output into the kept profile as that
host's cookie. Settings shows whether each helper is there.

Some sign-in systems accept a session only when several cookies arrive
together on the sign-in host: a session token, a `__Host-` copy of it, and a
device-posture token, say. If one is missing the page starts the interactive
sign-in again. So one helper declares every cookie the host needs and prints
them in one run, and the browser sets all of them or none.

Parent rules: BROWSER-013 and BROWSER-014 in [In-app browser](browser.md).
The rest of the enterprise file stays in
[Browser enterprise auth](browser-enterprise-auth.md). The state charts are
[browser-cookie-helper](../../../docs/state/services/desktop/workspace/browser-cookie-helper.md)
(which run applies) and
[browser-cookie-set](../../../docs/state/services/desktop/workspace/browser-cookie-set.md)
(all cookies or none).

```json
{
  "cookieHelpers": [
    {
      "hosts": ["sso.example.com"],
      "command": "/usr/local/bin/sso-cookie-helper",
      "args": ["cookies"],
      "cookies": [
        { "name": "session", "sameSite": "none", "httpOnly": true },
        { "name": "__Host-session", "sameSite": "none", "httpOnly": true },
        { "name": "device_posture", "sameSite": "none", "httpOnly": false }
      ],
      "cacheSeconds": 900
    }
  ]
}
```

## Invariants

- A helper matches a host exactly. There is no suffix or wildcard match. A
  host listed by two helpers drops the later entry.
- Only an https navigation in a kept-profile view asks the desk. Private
  views never run a helper and never receive its cookie.
- The command is an absolute path the person wrote in the file. A page and
  an agent cannot add, change, or name a helper, and nothing they send
  reaches its arguments. A navigation to a listed host, by anyone, can start
  a run, at most once per cache window and once per retry window after a
  failure.
- The helper runs through the process adapter with no stdin, stderr
  discarded, and a timeout. On Unix it runs in its own process group, so the
  timeout or its exit stops anything it started; on Windows the timeout stops
  the helper process itself. Its stdout is one `name=value` line per declared
  cookie, in any order; each line may end in a carriage return, and one line
  feed may follow the last. The run fails if a declared name is missing, an
  undeclared name is printed, a name repeats, a line is empty, any value is
  not 1 to 4096 cookie-octet bytes, or the whole output passes the cap for
  eight such lines.
- Every cookie is host-only on each listed host, path `/`, `Secure`, with its
  configured `SameSite` and `HttpOnly`, and lives as long as the cache. That
  is what a `__Host-` name requires, so such a name needs nothing extra. The
  cookie names the host with no leading dot, which WebKitGTK (libsoup),
  WKWebView (`NSHTTPCookieDomain`) and WebView2 document as a host cookie, not
  a domain cookie. On WKWebView (macOS 26) and WebKitGTK (2.52) such a cookie,
  `__Host-` names included, is stored host-only and a subdomain page does not
  see it.
- A run puts every declared cookie on every listed host, or none of the
  helper's cookies stays in the store. None of the three stores reliably
  reports a refused cookie: WKWebView's and WebView2's set calls return no
  result, and WebKitGTK reports success for a `__Host-` cookie it drops. So
  after setting, the browser reads each cookie back on the host (name, value,
  path `/`, `Secure`) and asks which cookies a subdomain of the host would
  get; none of the helper's may be there. Through wry, WKWebView answers no
  subdomain read and hides a leading dot, so on macOS host-only rests on how
  the cookie is set and on the desktop check under Verification.
- A refused set or a read-back that does not match deletes every declared
  cookie on every listed host, including ones an earlier run left, so an old
  token never stays beside a missing new one. WebKitGTK deletes a cookie only
  when the value matches, so each cookie is first set again with this run's
  value, which replaces any older value, then deleted; what the store still
  returns is deleted too. A cookie a store widened to a domain cookie cannot
  be deleted: wry hands the store a domain without its leading dot. Such a
  run fails as `notStored` and the widened cookie stays until it expires, at
  most the cache time later. Neither tested store widens. A store that
  refuses the same cookie every time and also cannot be read keeps that
  name's older value, since the set before the delete is refused too.
- The store calls wait on the main loop, so a view can navigate while a run
  is being applied. The desk holds the run until the apply ends; a view that
  reaches a listed host meanwhile waits and reloads with the others. A
  request sent in the middle of an apply carries whatever cookies are set so
  far, so all-or-none holds for the store between applies, not for what a
  server sees during one. If the host never reports the end, the desk lets a
  navigation start a new run after five minutes.
- A name or host removed from the file is not cleaned up: cookies an earlier
  run set under it stay until they expire, at most the cache time later.
- Navigation is never held or refused for a helper. On a cold cache the page
  loads, the helper runs, and the views that waited and are still on that
  host reload once after the cookie is set. A failed, timed-out, missing, or
  stale run sets nothing and reloads nothing.
- The token is never logged. Before any cookie is set, a run writes one
  audit line per listed host per declared cookie with the host, the cookie
  name, and `setting`, never the value; if one cannot be written no cookie is
  set. When the run ends it writes one more line per pair with the result:
  `set` or the fault. A `set` line that cannot be written undoes the cookies
  and the run fails as `notSet`.
- Settings lists each helper's hosts with "Ready", "Helper not found" or
  "Last run failed". With no helpers, Settings shows nothing new.

## Requirements

- **BCOOKIE-001**: The decoder accepts `cookieHelpers` with exact hosts, an absolute command, string arguments, the `cookies` of BCOOKIE-006, and `cacheSeconds` from 30 to 86400. An entry outside that shape, a relative command, a wildcard host, or a repeated host is dropped with a fault code that holds no text from the file.
  Required scenarios: helper-config-shape
- **BCOOKIE-002** [model]: One run at a time per helper. A result applies only to the run the desk holds in the current generation. Waiting views still on the host, including ones that navigated while the cookies were being applied, reload once, after the cookies are set. A failure sets nothing. Checked by `BrowserCookieHelper.tla`, and by `BrowserCookieSet.tla` for a navigation during the apply.
  Required scenarios: cold-cache-reload-once, stale-result-dropped, navigation-during-apply
- **BCOOKIE-003**: The adapter runs the command with no stdin and a timeout, kills it at the timeout (with its process group on Unix), and reads at most the output cap. The desk accepts only one `name=value` line for each declared cookie, each value cookie-octet within the size cap. A missing command fails as missing without starting a process.
  Required scenarios: helper-timeout, helper-bad-output
- **BCOOKIE-004**: Each run writes one `setting` audit line per host per declared cookie before setting any, and one line per pair with the result when it ends, each naming the host, the cookie name, and the result. No line contains a value. A `setting` line that cannot be written stops every cookie; a `set` line that cannot be written deletes them.
  Required scenarios: audit-without-value
- **BCOOKIE-005**: Settings › Browser lists each configured helper with its status, and lists nothing when none is configured.
  Required scenarios: settings-helper-status
- **BCOOKIE-006**: The decoder accepts `cookies` with 1 to 8 entries, each a distinct name of token characters with a `sameSite` of none, lax or strict and a boolean `httpOnly`. An entry with a repeated or invalid name, no `cookies`, more than 8, or the old singular `cookie` key is dropped with a fault code that holds no text from the file.
  Required scenarios: several-cookies-shape, output-lines
- **BCOOKIE-007** [model]: After a run every declared cookie is on every listed host with this run's value, or none of the helper's cookies is in the store; a view reloads only after all of them are confirmed. A refused or silently dropped cookie deletes all of them, old ones included, on a store that deletes only by matching value and when a read fails, unless that store keeps refusing the same cookie. Checked by `BrowserCookieSet.tla`.
  Required scenarios: partial-set-removes-all, silent-drop-removes-all
- **BCOOKIE-008**: Every helper cookie, `__Host-` names included, is set host-only with no leading dot, `Secure` and path `/`, and read back from the store. A cookie missing on the host, stored with another path, `Secure` flag or value, or given to a subdomain, fails the run as `notStored` and nothing stays set.
  Required scenarios: host-only-read-back

## Alternatives

- Holding the navigation until the helper answers. wry's navigation handler
  answers synchronously on the main thread, so waiting would freeze the
  window. The page loads and reloads once instead.
- Several helpers on one host, each setting one cookie. Their runs and caches
  would be separate, so the set could never be all or nothing. One helper
  declares the whole set instead.
- Checking `__Host-` rules in the decoder only. The decoder cannot know what
  a platform's store does with the cookie, and the stores refuse without an
  error, so the read-back is the check that holds everywhere.
- Deleting only the cookies this run set when a set is refused. A cookie an
  earlier run left would then stay beside a missing new one: a partial set.
- Suffix matching for hosts. A helper's token would then reach every
  subdomain, including ones the company does not run.
- Importing cookies from another browser, or adding arbitrary headers. Out of
  scope.

## Plan

- [x] `decision` Helper values, the decoder and the desk in `nessa-browser-policy`.
- [x] `host` The adapter, the navigation hook, the cookie, the reload and the audit line in `src-tauri`.
- [x] `settings` Helper rows in Settings › Browser.
- [ ] `several` Declared cookie lists, line output, read-back and delete-all
  ([#2403](https://github.com/nessalabs/nessa-agent/issues/2403)).

## Verification

- `BrowserCookieHelper.tla` (BCOOKIE-002) and `BrowserCookieSet.tla` (BCOOKIE-007), with negative controls in `scripts/state-docs/probes/browser-cookie-helper.mjs` and `browser-cookie-set.mjs`.
- `spec_bcookie_001_*`, `spec_bcookie_002_*` and `spec_bcookie_006_*` in `crates/nessa-browser-policy/tests/cookie_helper.rs`.
- `spec_bcookie_003_*` in `src-tauri/src/preview_pane/infrastructure/helper_process.rs`; `spec_bcookie_002_navigation_during_apply_*`, `spec_bcookie_004_*`, `spec_bcookie_007_*` and `spec_bcookie_008_*` in `src-tauri/src/preview_pane/cookie_helper.rs` against a fake store that deletes only by matching value.
- BCOOKIE-008 on real stores (2026-12-19): WKWebView on macOS 26.6 and WebKitGTK 2.52.6 kept host-only `__Host-` cookies set this way, and a subdomain page saw none; WebKitGTK reported success for an invalid `__Host-` cookie it dropped. WebView2 was not run; the runtime read-back covers it.
- Evaluation story `browser-cookie-helper.ts` (BCOOKIE-005) in `verification/eval/desktop/stories/`.
