# Browser policy enforcement

## User intent

An organization, or the person, can publish a browser policy. The in-app
browser then opens only the hosts that policy allows, and it can be told to
stay off, to allow reading without downloads, or to allow both. A later
revision replaces that policy only when it is strictly newer from the same
source. A stale revision, a document that does not decode, or a file that
cannot be read does not crash the desktop and does not loosen a policy that
is already in effect.

The allowlist match is the host-pattern matcher. Cedar `browser.use` stays
the decision for whether an agent may use the browser. This slice does not
decide that again.

## Invariants

- With no policy file, http and https pages with a host and no userinfo still
  open, and a download of such a page can still be saved. That is the desktop
  before an enterprise policy exists.
- A policy file that is missing is not a published policy. Deleting a file
  that was already published does not drop that policy.
- A file that cannot be read, or a document that does not decode, leaves a
  published policy in place. When nothing valid is published, the gate closes:
  navigation, frames, pop-ups, and downloads are refused.
- Invalid allowlist entries are still skipped by the document decoder. A
  skipped `*.localhost` does not allow `evil.localhost`.
- The same source installs only a strictly later revision. An equal or lower
  revision is refused and the previous policy stays. A different source is a
  different sequence and may install.
- `browserAccess` is `off`, `read_only`, or `full`. Absent means `full`.
  `off` refuses every surface. `read_only` allows navigation, frames, and
  pop-ups on the allowlist and refuses downloads. `full` allows a download
  only for an allowlisted host.
- Top-level navigation, a redirect, a subframe, and a pop-up ask the same
  host rule. The host is the URL host after IDNA and IP canonicalization.
  Userinfo, a non-http scheme, and a host the allowlist does not match are
  refused, except the pieces a page writes itself: `about:blank` and
  `about:srcdoc` name no site, and a `blob:` address is judged by the site
  that made it. WebKit asks the top-level hook about frames too, so that hook
  allows them as well. `data:` stays refused. `localhost` is not `127.0.0.1` and is not `evil.localhost`.
  On Linux, an unnamed iframe has no frame name, so the frame hook does not
  see it; the top-level hook still judges that navigation.
- A download is a separate decision from the page that started it. The gate
  judges the URL the webview presents when the download starts. The pinned wry
  revision on macOS presents `WKDownload.originalRequest` and does not ask
  again for an HTTP redirect of that download, so a 302 from an allowlisted
  URL to another host is not visible here. The gate denies that second host
  when the webview presents it. Subresource loads (scripts and images) are
  not navigations and are not judged by these hooks.
- The blocked sentences are fixed. The page and the audit record do not copy
  the URL, so a query cannot land in the message or the history.
- Every refusal and every enforcement decision under a published policy is
  appended to the history. The history is not cleared. When the history
  cannot take another record, the action is refused and the records already
  kept stay.

## Requirements

- **BENF-001** [property]: For the finite set of patterns and URLs, a published `full` policy allows a navigation to a site exactly when the URL is http or https, has no userinfo, and the host-pattern matcher allows that host and port.
  Required scenarios: finite-hosts
- **BENF-002**: Punycode and Unicode names of one host match. An IPv4-mapped address matches the IPv4 pattern. `*.localhost` is not installed. `localhost`, `evil.localhost`, and `127.0.0.1` stay distinct. A redirect target is judged on its own.
  Required scenarios: names-and-redirects
- **BENF-003**: `off` refuses navigation, frames, pop-ups, and downloads. `read_only` allows an allowlisted navigation and frame and pop-up, and refuses the download. `full` allows the download only for an allowlisted host.
  Required scenarios: access-modes
- **BENF-004**: A lower or equal revision of the same source is refused and the previous allowlist stays. A different source may install. An unreadable file and a document that does not decode do not panic, do not replace a published policy, and close the gate when nothing is published. A missing file does not drop a published policy.
  Required scenarios: revisions-and-bad-files
- **BENF-005**: A refusal and a published allow append a record with the surface, the host, the port, the revision, and the cause. The record does not contain the URL or a password. Reading the history twice returns the same records. A full history refuses the next action and keeps the earlier records.
  Required scenarios: audit-history
- **BENF-006**: A refused navigation, pop-up, or download uses the fixed sentence for that surface. The blocked document repeats the navigation sentence and does not echo the address.
  Required scenarios: blocked-copy
- **BENF-007**: A refused frame is recorded and not told to the person. When the page itself is refused another address and stays open, the notice says "This page tried to open a blocked address." and does not call the open site blocked. On Linux an unnamed frame cannot be told from the page, so its refusal is told.
  Required scenarios: only-the-page-itself-is-reported
- **BENF-008**: `about:blank`, `about:srcdoc` and a `blob:` made by an allowed site open in the page and its frames. `off` and a closed gate refuse them, a `blob:` of a site outside the allowlist is refused, and pop-ups and downloads of them are refused.
  Required scenarios: pieces-a-page-writes-itself

## Plan

- [x] `gate` `EnforcementGate` implements `BrowserPolicyProvider` on the
  browser policy document and the host matcher.
- [x] `hooks` The preview pane installs `with_navigation_handler`,
  `with_frame_navigation_handler`, `with_on_window_close_handler`, and the
  download handler on that gate. wry is pinned to the fork that provides the
  frame and close hooks.
- [ ] `webview` Closing every view when the allowlist shrinks, and applying a
  proxy or CA with no view open, stays the profile model's later wiring.

## Verification

- `prop_benf_001_finite_hosts`, `spec_benf_002` through `spec_benf_006` and
  `spec_benf_008` in `crates/nessa-browser-policy/tests/enforcement.rs`.
- `spec_benf_007_only_the_page_itself_is_reported` in
  `src-tauri/src/preview_pane/enforce.rs`.

No new state chart. `BrowserProfile` remains the model for close and reopen.
Frames are still outside that model; the frame hook is the check this file
names. No evaluation story: a person does not reach a new conversation step.
