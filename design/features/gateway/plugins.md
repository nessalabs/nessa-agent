# Install an app once and let it work like a project

## User intent

A person sets up an app once. One sheet shows everything the app may do,
where it will show in the sidebar, and who vouches for it. After setup the
app just works: it has its own project with tabs beside it, opens issues an
agent picks up, saves artifacts that are listed under its name, and never
asks again. Powerful permissions (running programs on this computer,
reading the person's other projects and chats) are possible, but they stand
out on the sheet as red cards with the app's reason. Apps Nessa ships are
marked as made by Nessa; anything else says it is a local app and that the
choice is the person's. A team's admins can approve app versions and block
apps by where they come from.

Sources:

- [Everything is a plugin (#2414)](https://github.com/nessalabs/nessa-agent/issues/2414)
- [Plan: one way to extend Nessa](https://claude.ai/artifact/Ti1uTPUTGZLT1ZRXW8Pv49),
  section "Setup asks once; trust and placement"
- [Setup sheet mock](https://claude.ai/artifact/Cddmaz7d4ouKkohzRK3xck)
- Saurav, 2026-12-20: "we can just ask them once at the first [...] I don't
  want it asking like too many permission just to open an issue or like work
  on an issue"; "these apps should be able to ask for those permissions on
  that initial setup screen [...] for critical permissions like that, we
  should surface those nicely with some like red text"; "this is a local app
  that you're running, and it's up to you to decide. For core apps that we
  ship [...] this is made by us"; "teams to also certify things on their own
  from admin side, or block using any kind of apps from certain domains";
  "every app should be registered in some way locally"; "it should request
  us that slot and we can give it that slot".

## Observations and assumptions

- The installed app's row stays in `InstalledAppStore`
  (`crates/nessa-app-package/src/infrastructure/installed_store.rs`), which
  ADR 1705 P2-3 later ports as `AppsStore` (outcome S18e). This feature adds
  columns to that one store (setup step, generation, source and trust, the
  derived project id) and creates no other store.
- One owner per permission kind. Gateway permissions are values of the
  generated `AppCapability` enum (`nessa-protocol`, mirrored in
  `nessa-auth`'s app credential), extended here with open tabs, issues,
  artifacts, notify, read other projects and use your GitHub sign-in. The
  set the person accepted is owned by the credential binding
  (`ApprovedAppIssue.capabilities`); `issue_credential` takes that set
  instead of everything the package requests. Desktop permissions (local
  code, notifications, tray) stay in the launcher's `grants.json` under
  APPGRANT; the setup sheet is the one place both are asked, and it writes
  each to its own owner.
- The app principal is the existing `app:<hash>` with its gate
  (`AppPrincipalGate`) and its end (`AppPrincipalTeardown`).
  `AppSetupGrants` is a separate model that composes with both: it holds the
  setup steps, the generation, updates and team block, and abstracts the
  gate to one holder and the end to one step.
- A permission change or an approved update revokes the app credential
  (today's `revoke_all`) and issues a new one with the accepted set; the
  store's generation counts these for the audit. Revocation alone decides
  whether a credential is current; the model's generation stands for it.
- Cedar alone decides what an app may do and whether a version installs.
  The credential's accepted capabilities, the source domain and the
  version's signature result are attributes of the app entity; the
  organization's approvals and domain blocks are inputs to the same policy,
  never a second decision.
- The person acting is the one the session names; no call carries it.
- Trust belongs to each version: compiled into Nessa (made by Nessa), a
  version the person's organization approved (approved by your team),
  anything else (local app). A team app's version the team has not approved
  is a local version.
- Placement reuses today's slots (`docs/design/mounted-apps.md`): the
  manifest asks for `sidebar_place` or none, and the existing `set_mounted`
  path records what the person accepted. Every app's own project is listed
  under Projects, so "seen in projects" needs no slot.
- The project and the app's own conversation take ids derived from the
  install id, so a retried step finds them and a reinstall gets new ones.
- `plugins.call` is one product method behind the MCP Apps extension
  `com.nessa/host`; it is never an MCP server and never shows in an agent's
  tool list. Calls that use the person's GitHub sign-in are made by the
  host; the token never reaches the app.

## Requirements

- **PLUGIN-001**: Only bytes whose digest was approved ever load; a swapped file is refused at load. Extends `apps.install(reviewed_digest)` and APPGRANT-001 to updates.
  Required scenarios: setup-runs-approved-bytes, swapped-asset-refused
- **PLUGIN-002**: A plugins.call runs only if it was admitted while the app was installed, under the current generation, with a credential issued at that generation; a grant change waits for admitted calls to land, then reissues the credential.
  Required scenarios: granted-call-runs, revoke-between-send-and-run, stale-credential-refused
- **PLUGIN-003**: Setup is the only ask. After it, opening tabs, starting chats in the app's project, opening an issue with an agent lead, saving artifacts and notifying never ask again. This feature adds no destructive capability.
  Required scenarios: get-help-without-asking, save-study-sheet-without-asking
- **PLUGIN-004**: The setup sheet lists normal permissions one line each, folds them into groups past five, and shows every critical permission (run programs on this computer, read other projects and chats, use your GitHub sign-in) as its own card with the app's reason, never folded. APPGRANT-003/004 ask on this sheet.
  Required scenarios: small-app-flat-list, big-app-grouped, critical-cards-always-open
- **PLUGIN-005**: Every sheet carries one trust tag: made by Nessa, approved by your team, local app, or blocked by your team. A blocked app can't be set up. A version installs on its signature check alone only if Nessa made it or the team approved that version and it asks for no new permission; every other version, and every local app's, asks again.
  Required scenarios: trust-tags, blocked-cannot-set-up, local-update-asks-again, wider-update-asks-again
- **PLUGIN-006**: Organization admins approve app versions and block apps by source domain; Cedar decides both. A live app whose source becomes blocked is ended through the teardown, audited. Every installed app is listed with its source, version and digest.
  Required scenarios: team-approves-version, team-blocks-domain, block-ends-live-app, registry-lists-source
- **PLUGIN-007**: An app may ask for the sidebar top row (`sidebar_place`); the sheet shows it, accepting sets the existing mount, and the person can move it later.
  Required scenarios: slot-top-row, slot-none-project-only
- **PLUGIN-008**: Setting an app up makes one project and one conversation for that install, its view the first tab; a retried setup finds the same ones; a reinstall makes new ones.
  Required scenarios: one-project-per-install, retried-setup-same-project, reinstall-new-project
- **PLUGIN-009**: An app reaches only its own project unless it was granted reading other projects and chats.
  Required scenarios: own-project-only, granted-read-others
- **PLUGIN-010**: Artifacts and issues an app makes name the app and the person; the Library lists them under the app's name.
  Required scenarios: artifact-by-app, issue-by-app
- **PLUGIN-011**: Uninstall ends the app through AppPrincipalTeardown and also removes its project and conversation.
  Required scenarios: uninstall-leaves-nothing
- **PLUGIN-012**: plugins.call is reachable only from the app's own frame session or its own credential; agents and other apps can't reach it.
  Required scenarios: agent-cannot-call, other-app-cannot-call
- **PLUGIN-013**: A setup that stops at any step resumes from its recorded step, never shows the app half made, and finishes.
  Required scenarios: setup-crash-resumes
- **PLUGIN-014**: Setup, grant change, update, block and uninstall write the apps audit as the audit standard requires, with the generation.
  Required scenarios: audit-every-transition
- **PLUGIN-015**: Secrets and host tokens never enter an app's frame.
  Required scenarios: frame-gets-no-secret

## Model rules

- PLUGIN-001: `gateway-app-setup-grants#ApprovedBytesOnly`
- PLUGIN-002: `gateway-app-setup-grants#AdmittedUnderCurrentGrant`
- PLUGIN-005: `gateway-app-setup-grants#LocalUpdateAskedPerson`, `gateway-app-setup-grants#NoSilentWidening`
- PLUGIN-006: `gateway-app-setup-grants#BlockedLeavesNothing`
- PLUGIN-008: `gateway-app-setup-grants#OneProject`
- PLUGIN-011: `gateway-app-setup-grants#UninstallLeavesNothing`
- PLUGIN-013: `gateway-app-setup-grants#SetupNeverHalfMade`, `gateway-app-setup-grants#SetupFinishes`

Ten negative controls in `scripts/state-docs/probes/app-setup-grants.mjs`
each break one guard and are caught. `SetupFinishes` has no probe: the probe
runner can't read a liveness counterexample.

## Plan

Cores, bounds and reused parts, before code.

- `nessa-apps-core` (new, zero dependencies, `#[cfg(kani)]` with `u8`
  ids): `SetupSaga::next(step, found) -> Effect`, `UpdateDecision::decide(trust,
  signature_ok, widened) -> Install | Ask | Refuse`, `Generation::bump` with
  `checked_add`. Time and ids are inputs. The gateway shell is the single
  production caller.
- `src/desktop/installed-apps/model/setup-sheet.ts`: pure grouping (flat up
  to five, groups past five, critical never folded) and the sheet's states,
  checked with `check-reachable.ts`.
- Reused: `InstalledAppStore` and `set_mounted`, `AppPrincipalGate`,
  `AppPrincipalTeardown`, `revoke_all`, `issue_credential` (changed to take
  the accepted set),
  `CedarAppDesktopPolicy` and `grants.json`, the issues provider's lead
  start, `ArtifactSource`, the existing app frame bridge.
- Bounds: one call is one Cedar check, O(1) in installs; setup is 4
  recorded writes, O(1); listing apps is O(n), n <= `MAX_INSTALLED_APPS` =
  256; a sheet is O(p) in the manifest's permissions, p bounded by the
  capability enum; a grant change waits for at most one admitted call per
  gate slot and does O(1) writes; a domain block is O(n) over installs.

## Verification

Filled in as each check lands.
