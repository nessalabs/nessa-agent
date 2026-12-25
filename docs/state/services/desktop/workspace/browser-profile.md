---
id: desktop-workspace-browser-profile
title: Keep one browser profile across views
kind: statechart
status: proposed
summary: One persistent store per desktop install. A view is built with no URL,
  gets the current allowlist, then loads. Shrinking the allowlist or changing
  the proxy or CA closes every view in that same turn, applies the change with
  no view open, and reopens on the same store. Only Sign out of all sites wipes
  the store. A pop-up is a sheet owned by its tab.
parent: desktop-workspace
sourceRevision: "381c17b910e56f5ff6b2d7ff8566e0d4e9e98f48"
sources:
  - design/features/desktop/browser.md
  - design/features/desktop/browser-enforcement.md
  - docs/state/tla/services/desktop/workspace/BrowserProfile.tla
  - crates/nessa-browser-policy/src/application/enforcement.rs
  - src-tauri/src/preview_pane.rs
  - src-tauri/src/preview_pane/enforce.rs
  - src/desktop/browser/browser-surface.tsx
  - src/desktop/browser/browser-residency.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserProfile.tla
  config: tla/services/desktop/workspace/BrowserProfile.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T21:15:27.718Z
  config: tla/services/desktop/workspace/BrowserProfile.cfg
  modelDigest: a06f3865df2ae5876993f7a064eb6ba8e01c6d88f5a41b113e1a5a524afa6e8c
  states: 440
  held:
    - TypeOK
    - FetchesSafe
    - AllowedOnly
    - FreshNetwork
    - PopupOwned
    - WipeAlone
    - SignInKept
  broke: []
  unchecked: []
---
# Keep one browser profile across views

Today a project browser tab is a native wry child web view
(`src-tauri/src/preview_pane.rs`). It opens incognito, and
`BrowserResidency` drops a view that has been hidden. The native key is a
fresh UUID on every mount, so a restart or a parked tab signs the person out.
This page is the proposed kept profile. The feature file is
[In-app browser](../../../../../design/features/desktop/browser.md).

The chart follows one install: one store, one tab, and that tab's one pop-up.
The desktop owns the views. The browser policy owns the allowlist, the proxy
and the extra CA certificates. The store owns the sign-in.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Live: the store's network matches the policy, rules are installed, then the page loads
    Live --> Idle: park, restart, shrink, or a network change closes every view
    Idle --> Idle: apply the network while no view is open
    Live --> Closing: sign out of all sites closes every view
    Idle --> Closing: sign out of all sites
    Closing --> Wiping: no view is open
    Wiping --> Idle: the store is wiped and the sign-in is cleared
```

## Who owns what

| Fact | Owner |
| --- | --- |
| The persistent store, one per install | the desktop browser profile |
| Whether a view is live, and its pop-up | the desktop, on the main thread |
| The allowlist, the proxy and the extra CA | the browser policy |
| The sign-in inside the store | the store. Only Sign out of all sites clears it |

macOS 14 and newer uses `with_data_store_identifier`. Below 14, wry falls back
to the app's own store, so the browser refuses to open there. Windows uses its
own WebView2 environment and user-data folder. Linux uses its own
`WebContext`.

## Open, then the rules, then the load

A view is built with no URL. Its rules are installed, and only then does it
load. Top-frame navigations, redirects and the pop-up's redirects are checked
against the rules installed on that view. A page's subresource fetch uses the
store's network setup, and the installed rules are what stand in front of it.

WebRTC and some service-worker fetches skip the rules. The proxy is the
backstop for those. That backstop is BROWSER-034. It is not an invariant of
this model.

## A smaller allowlist

When the allowlist shrinks, every view closes in the same main-thread turn and
the tabs reopen with the new rules installed. Rules compile asynchronously,
and wry cannot pause a view's network in place (`BackgroundThrottlingPolicy`
applies to views that are off the window). Closing is the gap. Growing the
allowlist does not close views: until the new rules are installed, the views
are stricter than the policy.

## A new proxy or CA

The proxy belongs to the whole store.

- macOS sets it on the data store. That needs the `mac-proxy` feature, a check
  of the endpoint before it is handed to wry, and it has no proxy credentials.
- Windows sets it with the environment's `--proxy-server` argument. The
  browser process has to exit before the environment is recreated.
- Linux uses its own context.

A proxy or CA change closes every view in the same turn, is applied with no
view open, then the tabs reopen on the same store.

## The pop-up

A pop-up uses `NewWindowResponse::Create` and shares the opener's
configuration, so `window.opener` keeps working. It shows over its
tab, in [a frame the window draws](../../../../../design/features/desktop/browser-popup-window.md),
and is hidden until that frame places it. Linux needs its own overlay slot and `related_view`. The tab owns it: the
pop-up closes when the tab closes or parks. `window.close()` uses the pinned
wry close hook and drops that pop-up.

## Sign out of all sites

Sign out closes every view, wipes the store, then the tabs can reopen. Parking,
restart, an allowlist change and a network change leave the sign-in in the
store.

## The model

`BrowserProfile.tla` explores one tab and one pop-up, with two hosts and one
network change (`MaxCfg = 1`). It checks safety. Deadlock checking is off:
a closed tab and a wiped store are places the chart can rest.

- **FetchesSafe.** No view fetches a host outside the allowlist, and no view
  fetches through a network setup the policy has replaced.
- **AllowedOnly.** A live tab and its pop-up are on allowed hosts.
- **FreshNetwork.** An open view runs on the network setup it was built on,
  which is the one applied to the store.
- **PopupOwned.** A pop-up exists only while its tab's view is live.
- **WipeAlone.** The store is wiped only while no view is open on it.
- **SignInKept.** Only Sign out of all sites clears the sign-in. This holds
  because only `Wipe` writes `signedIn`. The control below clears the flag on
  `ApplyNetwork`. It does not build a second store. The per-OS restart, park
  and network tests in P1 and P3 are the evidence for the sign-in surviving.

Frames and iframes are not in the model. The webview asks the policy gate on
`with_frame_navigation_handler` for those navigations. The model does not
cover that hook. This checkpoint does not add a chart: closing every view for
a smaller allowlist, or for a proxy or CA change, is still the behavior above
and is not what the gate wires.

## Negative controls

The probes are `scripts/state-docs/probes/browser-profile.mjs`. Each one is a
verified control. Two of them weaken a second guard, because the state they
name cannot be reached while the first guard still closes the views.

| Control | Rules it breaks |
| --- | --- |
| shrink keeps views open | AllowedOnly, FetchesSafe |
| open loads before installing rules | AllowedOnly, FetchesSafe |
| pop-up redirect skips the rules | AllowedOnly |
| network change keeps views open | FetchesSafe |
| network applied with views open | FetchesSafe, FreshNetwork. Also drops the close on the network change, or the open-view state is unreachable |
| a tab opens before the network is applied | FetchesSafe |
| network change recreates the store | SignInKept |
| parking keeps the pop-up | PopupOwned |
| wipe with views open | WipeAlone. Also drops the close on Sign out, or the wipe never starts with a view open |
