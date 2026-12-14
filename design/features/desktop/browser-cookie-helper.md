# Browser cookie helper

## User intent

A person at a company whose sign-in page accepts a session only when the
browser sends a short-lived token from a local device agent can sign in from
the in-app browser. Other browsers get that token from a vendor extension,
which the in-app browser cannot run. The person lists the sign-in host and a
helper command in `enterprise-auth.json`. Before the page needs it, the
browser runs the helper and puts its output into the kept profile as that
host's cookie. Settings shows whether each helper is there.

Parent rules: BROWSER-013 and BROWSER-014 in [In-app browser](browser.md).
The rest of the enterprise file stays in
[Browser enterprise auth](browser-enterprise-auth.md). The state chart is
[browser-cookie-helper](../../../docs/state/services/desktop/workspace/browser-cookie-helper.md).

```json
{
  "cookieHelpers": [
    {
      "hosts": ["sso.example.com"],
      "command": "/usr/local/bin/posture-helper",
      "args": ["token"],
      "cookie": { "name": "device_posture", "sameSite": "none", "httpOnly": false },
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
  the helper process itself. Its stdout, trimmed of the line end, must be 1 to
  4096 cookie-octet bytes, or the run fails.
- The cookie is host-only on the listed host, path `/`, `Secure`, with the
  configured `SameSite` and `HttpOnly`, and lives as long as the cache. The
  cookie names the host with no leading dot, which WebKitGTK (libsoup),
  WKWebView (`NSHTTPCookieDomain`) and WebView2 store as a host cookie, not a
  domain cookie. For a helper with several hosts every cookie is set or none
  is: a refused set removes the ones already set.
- Navigation is never held or refused for a helper. On a cold cache the page
  loads, the helper runs, and the views that waited and are still on that
  host reload once after the cookie is set. A failed, timed-out, missing, or
  stale run sets nothing and reloads nothing.
- The token is never logged. Each run writes one audit line per listed host
  with the host, the cookie name, and the result, never the value. Every line
  is written before any cookie is set; if one cannot be written no cookie is
  set.
- Settings lists each helper's hosts with "Ready", "Helper not found" or
  "Last run failed". With no helpers, Settings shows nothing new.

## Requirements

- **BCOOKIE-001**: The decoder accepts `cookieHelpers` with exact hosts, an absolute command, string arguments, a cookie name of token characters, a `sameSite` of none, lax or strict, a boolean `httpOnly`, and `cacheSeconds` from 30 to 86400. An entry outside that shape, a relative command, a wildcard host, or a repeated host is dropped with a fault code that holds no text from the file.
  Required scenarios: helper-config-shape
- **BCOOKIE-002** [model]: One run at a time per helper. A result applies only to the run the desk holds in the current generation. Waiting views still on the host reload once, after the cookie is set. A failure sets nothing. Checked by `BrowserCookieHelper.tla`.
  Required scenarios: cold-cache-reload-once, stale-result-dropped
- **BCOOKIE-003**: The adapter runs the command with no stdin and a timeout, kills it at the timeout (with its process group on Unix), and accepts only valid cookie-octet output within the size cap. A missing command fails as missing without starting a process.
  Required scenarios: helper-timeout, helper-bad-output
- **BCOOKIE-004**: The audit line names the host, the cookie name, and the result. It never contains the token. A line that cannot be written stops the cookie.
  Required scenarios: audit-without-value
- **BCOOKIE-005**: Settings › Browser lists each configured helper with its status, and lists nothing when none is configured.
  Required scenarios: settings-helper-status

## Alternatives

- Holding the navigation until the helper answers. wry's navigation handler
  answers synchronously on the main thread, so waiting would freeze the
  window. The page loads and reloads once instead.
- Suffix matching for hosts. A helper's token would then reach every
  subdomain, including ones the company does not run.
- Importing cookies from another browser, or adding arbitrary headers. Out of
  scope.

## Plan

- [x] `decision` Helper values, the decoder and the desk in `nessa-browser-policy`.
- [x] `host` The adapter, the navigation hook, the cookie, the reload and the audit line in `src-tauri`.
- [x] `settings` Helper rows in Settings › Browser.

## Verification

- `BrowserCookieHelper.tla` with six negative controls in `scripts/state-docs/probes/browser-cookie-helper.mjs`.
- `spec_bcookie_001_*` and `spec_bcookie_002_*` in `crates/nessa-browser-policy/tests/cookie_helper.rs`.
- `spec_bcookie_003_*` in `src-tauri/src/preview_pane/infrastructure/helper_process.rs` and `spec_bcookie_004_*` in `src-tauri/src/preview_pane/cookie_helper.rs`.
- Evaluation story `browser-cookie-helper.ts` (BCOOKIE-005) in `verification/eval/desktop/stories/`.
