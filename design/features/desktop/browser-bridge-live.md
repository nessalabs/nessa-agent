# Live desktop browser bridge

## User intent

An agent in the person's own chat can list tabs, read a page, take a screenshot,
open a page, and act on it, against the desktop's real browser tabs. The
allowlist is the `browser-policy.json` the navigation gate already loads. A
profile wipe loads that file again, so an allowlist that was only in memory
does not keep working. A query string or a fragment is not part of a published
site or an audit summary.

## Requirements

- **BLIVE-001**: The desktop read desk and the effect bridge publish the policy `enforce::reload` reads from `browser-policy.json`. A missing file, a file that does not decode, and a host the allowlist denies stay off. A profile wipe loads the file again after the previous publication is dropped.
  Required scenarios: policy-feeds-gate-and-desk, wipe-drops-stale-allowlist
- **BLIVE-002**: `browser_navigate` and `browser_act` run on the preview pane's webview over the same local socket as the reads. The navigation gate is asked before a load. The act script checks the document token and then the steps, in the read's isolated world. A private tab is omitted and is not acted on.
  Required scenarios: five-tools-on-the-desktop-host, private-tab-refused, gate-denies-before-load
- **BLIVE-003**: Navigate and act still ask every time, and the send checks the grant again. Off, a shared chat, a denied host, and an incognito tab do not run.
  Required scenarios: always-ask-and-recheck, shared-off-denied-incognito
- **BLIVE-004**: The tab tint is held only while the effect is inside the page. It clears when the effect finishes, when the page errors, and when the link drops.
  Required scenarios: tint-clears-on-finish-and-drop
- **BLIVE-005**: A published site and an effect audit summary have no query and no fragment. A site string that still has either is not accepted as a result.
  Required scenarios: effect-site-drops-query

## Plan

- [x] `policy` Load `browser-policy.json` into the read desk when the profile is opened and when it is wiped, using the navigation gate's file.
- [x] `socket` Carry policy, view, navigate, and act on the desktop bridge socket beside describe, read, and screenshot.
- [x] `page` The conversation effect host calls that socket after the ask and the send recheck. The preview pane loads through the navigation gate and evaluates the act in the isolated world.
- [x] `checks` The scenarios named above.

## State pages

`docs/state/services/desktop/workspace/browser-bridge-grant.md` and
`browser-bridge-effect.md` already record the ask, the send recheck, the
document token, and a lost answer. This wiring follows those charts. It does
not change a state, so those pages keep their `sourceRevision`.
