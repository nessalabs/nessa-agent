---
id: desktop-workspace-browser-cookie-set
title: Put every helper cookie on every listed host, or none
kind: statechart
status: proposed
summary: The browser host applies an accepted cookie helper result in steps. It
  writes every audit line, sets every declared cookie on every listed host,
  reads them back, and reloads only when all of them hold this run's value. A
  refused or silently dropped cookie deletes all of the helper's cookies.
parent: desktop-workspace
sources:
  - design/features/desktop/browser-cookie-helper.md
  - docs/state/tla/services/desktop/workspace/BrowserCookieSet.tla
  - src-tauri/src/preview_pane/cookie_helper.rs
  - src-tauri/src/preview_pane.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserCookieSet.tla
  config: tla/services/desktop/workspace/BrowserCookieSet.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T23:21:52.541Z
  config: tla/services/desktop/workspace/BrowserCookieSet.cfg
  modelDigest: 16d8f46428d81cb80b56753d0b00a61339f8d4bb26fdad6a86febc0a4747d15e
  states: 292
  held:
    - TypeOK
    - AuditBeforeSet
    - ReloadAfterEveryCookie
    - AllOrNone
  broke: []
  unchecked: []
---
# Put every helper cookie on every listed host, or none

A cookie helper can declare several cookies, and some sign-in systems treat
the browser as signed out when any one of them is missing. So the browser
sets all of a helper's cookies on all of its listed hosts, or leaves none of
them. The feature file is
[Browser cookie helper](../../../../../design/features/desktop/browser-cookie-helper.md).
Which run's result is applied at all is the
[helper desk's chart](browser-cookie-helper.md); this page starts once the
desk has accepted one.

The host does every step below on the main thread, so nothing else (a
navigation, another run, a config change) runs in between. The store is the
kept profile's cookie store. WKWebView's and WebView2's set calls return no
result, and WebKitGTK reports success for a `__Host-` cookie it drops, so the
read-back is the only way to learn a cookie was not kept. A refusal the
store does report is handled the same way.

```mermaid
stateDiagram-v2
    [*] --> Auditing: the desk accepts a run's cookies
    Auditing --> Auditing: one line per host and cookie
    Auditing --> [*]: a line cannot be written, nothing is set
    Auditing --> Setting: every line is written
    Setting --> Setting: the store takes one cookie
    Setting --> Deleting: the store refuses one
    Setting --> Reading: every cookie was handed over
    Reading --> Reloading: each cookie is back, Secure, path /, this value, none on a subdomain
    Reading --> Deleting: one is missing or different
    Deleting --> [*]: every declared cookie on every listed host is deleted
    Reloading --> [*]: views still on a listed host reload once
```

The model follows one helper with three (host, cookie) pairs and three runs
in a row, so a later run can fail after an earlier one put every cookie in.

- **AuditBeforeSet.** No cookie is set before every audit line of the run is
  written.
- **ReloadAfterEveryCookie.** A reload happens only when every pair holds
  this run's value.
- **AllOrNone.** Between applies, every pair holds the same run's value, or
  no pair holds any. Deleting only what this run set would break this: a
  cookie an earlier run left would stay beside a missing new one.

## What this model leaves out

Cookie values (a run number stands for its values), the cookie attributes
(the read-back checks them; the adapter tests cover that), which views
reload (the desk's chart), and cookie expiry: all of a run's cookies are set
together with the same lifetime, so they expire together.

## Negative controls

The probes are `scripts/state-docs/probes/browser-cookie-set.mjs`. Each one
turns one flag off and breaks only the rules it names.

| Control | Rules it breaks |
| --- | --- |
| a cookie is set before every audit line is written | AuditBeforeSet |
| a cookie the store dropped without an error is not read back | ReloadAfterEveryCookie, AllOrNone |
| a refusal deletes only the cookies this run set | AllOrNone |
