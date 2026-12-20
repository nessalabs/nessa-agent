---
id: desktop-workspace-browser-cookie-helper
title: Run a sign-in cookie helper and reload the waiting page once
kind: statechart
status: proposed
summary: A navigation to a host a cookie helper lists starts at most one helper
  run. Its output becomes the helper's cookies on its hosts, and the views
  that waited for them are reloaded once. A failed or stale run sets nothing and reloads nothing.
parent: desktop-workspace
sourceRevision: "e96eaa17e3784fc5e26ec806f20ce55812797700"
sources:
  - design/features/desktop/browser-cookie-helper.md
  - docs/state/tla/services/desktop/workspace/BrowserCookieHelper.tla
  - crates/nessa-browser-policy/src/application/cookie_helper.rs
  - crates/nessa-browser-policy/src/domain/cookie_helper.rs
  - src-tauri/src/preview_pane/cookie_helper.rs
  - src-tauri/src/preview_pane/infrastructure/helper_process.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserCookieHelper.tla
  config: tla/services/desktop/workspace/BrowserCookieHelper.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-13T23:04:40.955Z
  config: tla/services/desktop/workspace/BrowserCookieHelper.cfg
  modelDigest: 76070d0816afabd2a612432058d05ca5ebcaf2b79ae7f39f640cfd87eabce45a
  states: 368
  held:
    - TypeOK
    - StaleDropped
    - ReloadOnHost
    - ReloadOnce
    - SingleRun
    - FailureInjectsNothing
    - CookieBeforeReload
  broke: []
  unchecked: []
---
# Run a sign-in cookie helper and reload the waiting page once

Some company sign-in pages accept a session only when the browser sends a
short-lived token from a local device agent. The person lists that host in
`enterprise-auth.json` with a helper command. The feature file is
[Browser cookie helper](../../../../../design/features/desktop/browser-cookie-helper.md).

The helper desk in `nessa-browser-policy` owns, for each helper, the cache
state, the current run and the views waiting for it. The browser host runs
the command, sets the cookie and reloads views; it asks the desk first and
acts on the desk's answer. Navigation is never held or refused for a helper,
so a slow or broken helper cannot block sign-in.

The model follows one helper and two views (a tab and a pop-up). A helper
process returns ok or fail at any time. A config change starts a new
generation and makes every run in flight stale. Time passing is the
`Expire` step, which turns a fresh or failed cache cold.

```mermaid
stateDiagram-v2
    [*] --> Cold
    Cold --> Running: a view navigates to a listed host
    Running --> Running: another view navigates there and waits
    Running --> Applying: this run's output is valid, the host puts its cookies in
    Applying --> Applying: another view navigates there and waits
    Applying --> Fresh: every cookie is kept, waiting views on the host reload
    Applying --> Failed: a cookie was not kept, all are deleted
    Running --> Failed: this run failed, nothing is set
    Applying --> Cold: the helper list changes
    Applying --> Running: no end reported for five minutes, a navigation starts a new run and the waiting views wait on it
    Fresh --> Cold: the cache time passes
    Failed --> Cold: the retry time passes
    Running --> Cold: the helper list changes
    Fresh --> Cold: the helper list changes
    Failed --> Cold: the helper list changes
```

- **StaleDropped.** A result is applied only when it belongs to the run the
  desk holds, in the current generation.
- **ReloadOnHost.** A reload goes only to a view still on the listed host.
- **ReloadOnce.** A view is reloaded at most once between two of its own
  navigations.
- **SingleRun.** At most one helper process runs per helper and generation.
- **FailureInjectsNothing.** A failed run does not set the cookie.
- **CookieBeforeReload.** A view is reloaded only after this run's token is
  set.

## What this model leaves out

The cookie values, the hosts and cookies beyond one, private views (they
never ask the desk), the process timeout and output checks (the adapter's
tests), and the audit line. How an accepted result is put in the store, all
cookies or none, is [its own chart](browser-cookie-set.md); here the
Applying phase is one step, the `Ok` action. Settings reads the desk's status and the command's
presence; that is not a state here.

## Negative controls

The probes are `scripts/state-docs/probes/browser-cookie-helper.mjs`. Each
one turns one flag off and breaks only the rule it names.

| Control | Rule it breaks |
| --- | --- |
| a result from an old run sets the cookie | StaleDropped |
| a view that left the host is reloaded | ReloadOnHost |
| the waiting views are kept and reloaded again | ReloadOnce |
| a second helper run starts while one is running | SingleRun |
| a failed run still sets the cookie | FailureInjectsNothing |
| the page reloads before the cookie is set | CookieBeforeReload |
