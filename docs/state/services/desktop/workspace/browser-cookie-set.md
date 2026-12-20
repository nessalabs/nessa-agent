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
sourceRevision: "e96eaa17e3784fc5e26ec806f20ce55812797700"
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
  date: 2026-12-20T00:13:11.938Z
  config: tla/services/desktop/workspace/BrowserCookieSet.cfg
  modelDigest: a1089880af0b4f3a9f604906d436e629f17ed679d837d746d45f6af71e1a20dd
  states: 130
  held:
    - TypeOK
    - AuditBeforeSet
    - ReloadAfterEveryCookie
    - NoViewMissed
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

No other run's apply interleaves with this one, but each store call waits
on the main loop, so a view can navigate in the middle of an apply. The desk
holds the run as applying until the host reports the end, so such a view
waits and is reloaded with the others. Why every cookie is read back, and
why each cookie is set again before it is deleted, is in the feature file's
invariants, with the limit for a cookie a store widened to a domain cookie,
which this model leaves out.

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
    Deleting --> [*]: each declared cookie on each listed host is set again with this value, then deleted
    Reloading --> [*]: views still on a listed host reload once, with any that navigated meanwhile
```

The model follows one helper with two (host, cookie) pairs, two runs in a
row (so a later run can fail after an earlier one put every cookie in), and
one view that can navigate at any time.

- **AuditBeforeSet.** No cookie is set before every audit line of the run is
  written.
- **ReloadAfterEveryCookie.** A reload happens only when every pair holds
  this run's value.
- **NoViewMissed.** A view that reached a listed host during a successful
  apply is reloaded at its end.
- **AllOrNone.** Between applies, every pair holds the same run's value, or
  no pair holds any. Deleting each cookie by this run's value without setting
  it again first would break this on a store that matches values: a cookie
  an earlier run left would stay beside a missing new one.

## What this model leaves out

Cookie values (a run number stands for its values), the cookie attributes
(the read-back checks them; the adapter tests cover that), which views
reload beyond the one here (the desk's chart), a helper list change during
the apply (the desk drops the run and nothing reloads), and cookie expiry: all of a run's cookies are set
together with the same lifetime, so they expire together.

## Negative controls

The probes are `scripts/state-docs/probes/browser-cookie-set.mjs`. Each one
turns one flag off and breaks only the rules it names.

| Control | Rules it breaks |
| --- | --- |
| a cookie is set before every audit line is written | AuditBeforeSet |
| a cookie the store dropped without an error is not read back | ReloadAfterEveryCookie, AllOrNone |
| a refusal deletes each cookie by this run's value without overwriting it first | AllOrNone |
| a view that navigates during the apply is not reloaded | NoViewMissed |
