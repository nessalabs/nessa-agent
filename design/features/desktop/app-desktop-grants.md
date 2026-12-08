# What an installed app may do on this computer

## User intent

An installed app may show notifications, keep one tray item and run its own
program on this computer only when two things hold: its manifest asks for
that, and the person granted it here for the exact bytes that run. Asking
grants nothing, a grant for other bytes allows nothing, and an app acts only
on itself.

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
- The policy file's own header, `crates/nessa-app-package/src/infrastructure/cedar/policies.cedar`:
  "An installed app acts on this computer only on itself, only for what its
  manifest asks, and only while this computer's grants name the exact bytes
  that run."

## Observations and assumptions

- The facts are read by `CedarAppDesktopPolicy::ask` from the manifest, the
  launcher's `grants.json` and the digest of the running bytes, and handed to
  Cedar; these rules hold for those facts as read.
- The evaluator always asks with the app as both principal and resource. The
  table asks Cedar directly as well, with another app as the resource, so
  "only on itself" is held by the policy and not only by how it is called.
- A missing grants file reaches Cedar as nothing granted for an empty digest.

## Requirements

- **APPGRANT-001**: An app that asks for notifications, a tray item or local code, and was granted that here for the bytes that run, may do it, on itself only.
  Required scenarios: granted-and-asked, only-on-itself
- **APPGRANT-002**: Asking without a grant, a grant the manifest never asked for, a grant for other bytes, or no grants file at all allows nothing; each grant allows only its own action.
  Required scenarios: ask-is-not-grant, grant-is-not-ask, other-bytes, no-grants-file, one-grant-one-action

## Plan

- [x] `policy-table` Table tests over `CedarAppDesktopPolicy::from_sources`,
  one per scenario, and a mutation test that every policy mutant breaks a row
  (`nessa-policy-table`).

## Verification

- `crates/nessa-app-package/src/infrastructure/cedar/table.rs`.
- Model: `docs/state/tla/services/host/apps/AppDesktopGrants.tla` and
  `AppLocalCode.tla`.
