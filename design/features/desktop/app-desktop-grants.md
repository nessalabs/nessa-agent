# What an installed app may do on this computer

## User intent

An installed app may show notifications, keep one tray item and run its own
program on this computer only when two things hold: its manifest asks for
that, and the person granted it here for the exact bytes that run. Asking
grants nothing, and a grant for other bytes allows nothing.

Sources, each quoted where a rule below rests on it:

- [Let an installed app show notifications and a tray item](../../../docs/state/services/host/apps/app-desktop-grants.md):
  "Asking grants nothing. The person grants them by pressing Install in the
  dialog that names them"; "A host running other bytes [...] is allowed
  nothing until the person turns it on. A missing or unreadable file allows
  nothing."
- [Run an installed app's own program only with this computer's yes](../../../docs/state/services/host/apps/app-local-code.md):
  "A dynamic app's program runs on this computer only while this computer
  granted local code for the exact bytes that run"; "New bytes keep nothing:
  a grant is pinned to the digest it was given".

- [Let an installed app show notifications and a tray item](../../../docs/state/services/host/apps/app-desktop-grants.md):
  "The person grants them by pressing Install in the dialog that names them,
  and can turn either off, or on again, on the app's row in Settings ›
  Workspace › Apps."
- [Run an installed app's own program only with this computer's yes](../../../docs/state/services/host/apps/app-local-code.md):
  "Installed from elsewhere [...] this computer was never asked, so nothing
  is granted [...] No program starts and no credential is written"; "Turned
  on in Settings asks its own dialog [...] Settings then hands it a
  credential"; "Turned off: Nessa writes the grant away first, then removes
  the credential file"; "Uninstall: stops the app, removes the launcher and
  its grants".

## Observations and assumptions

- The facts `CedarAppDesktopPolicy::ask` is handed (the manifest's asks,
  the launcher's `grants.json` and the digest of the running bytes) go to
  Cedar; these rules hold for those facts as read.
- The product always asks with the app as both principal and resource
  (`CedarAppDesktopPolicy::ask`). Whether one app's grants could ever act on
  another app is a question no source above answers: row D1 holds the
  policy's answer until it is signed. The table asks it in the test only,
  through the same entity builder (`app`) and request (`authorize`) that
  `ask` uses, with another app as the resource; `ask` stays the one product
  path.
- A missing grants file reaches Cedar as nothing granted for an empty digest.
- APPGRANT-003 and APPGRANT-004 are what the Settings row asks of the
  desktop host. The check runs the served desktop window under the faked
  desktop host (`world.window.host`), which keeps grants and credentials the
  way the real host's launcher does and records each change; the real
  host's files and its Cedar answer are APPGRANT-001 and APPGRANT-002's.

## Requirements

- **APPGRANT-001**: An app that asks for notifications, a tray item or local code, and was granted that here for the bytes that run, may do it; that it may do it only for itself is row D1, held at the policy's answer until signed.
  Required scenarios: granted-and-asked, only-on-itself
- **APPGRANT-002**: Asking without a grant, a grant the manifest never asked for, a grant for other bytes, or no grants file at all allows nothing; each grant allows only its own action.
  Required scenarios: ask-is-not-grant, grant-is-not-ask, other-bytes, no-grants-file, one-grant-one-action
- **APPGRANT-003**: An app installed from elsewhere that asks for notifications and a tray item is granted neither; its Settings row shows one switch per ask, turning one on and off asks the host for exactly that, and uninstalling leaves no grant.
  Required scenarios: settings-switches-follow-asks
- **APPGRANT-004**: A dynamic app installed from elsewhere may not run its program and Open hands it no credential; turning it on asks its own dialog, Cancel leaves it off, Yes hands one credential, and turning it off drops that credential.
  Required scenarios: local-code-needs-this-computers-yes

## Expected outcomes

Rows no source above decides, held at the policy's answer and waiting for
Saurav's sign-off.

| Row | Principal | Action | Resource | Context | Intent says | Code says | Source | Signed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| D1 | app `notes`, asked and granted for the bytes that run | notify, showTray, runLocalCode | app `other` | digest of `notes`'s bytes | nothing | refused (`principal == resource`) | the policy's header only | no |

## Plan

- [x] `policy-table` Table tests over `CedarAppDesktopPolicy::from_sources`,
  one per scenario, and a mutation test that every policy mutant breaks a row
  (`nessa-policy-table`).

## Verification

- `crates/nessa-app-package/tests/cedar/app_desktop_table.rs`, through `CedarAppDesktopPolicy::ask`, and through `app` and `authorize` for the D1 rows.
- `verification/eval/desktop/stories/app-settings-grants.ts` and
  `app-local-code.ts`, under the faked desktop host; they replace the stress
  step `appDesktop`.
- Model: `docs/state/tla/services/host/apps/AppDesktopGrants.tla` and
  `AppLocalCode.tla`.
