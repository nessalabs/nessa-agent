# What a plugin may do, by group

## User intent

A plugin asks for access the way an API token names its scopes, and the person
says yes or no (Saurav, 2026-12-23: "it's almost like how api access works right
with tokens that get minted"; "we shouldn't limit what plugins can do they'll ask
for access and users provide that either way"). Opening more of Nessa to plugins
is one line where the call is declared, not a new permission built by hand.

Sources:

- [Plugins use Nessa's client, with permissions by server group (#2582)](https://github.com/nessalabs/nessa-agent/issues/2582)
- [Plugins](plugins.md), PLUGIN-002, PLUGIN-004, PLUGIN-009 and PLUGIN-019
- [Full chat access](plugin-chat-access.md)

## The one primitive

A **right** is a group, an access and a reach: `chats.read`, `chats.change`,
`chats.change.everywhere`.

| Part | Values | Means |
| --- | --- | --- |
| Group | `chats`, `issues`, `artifacts`, `records`, `workspace` | Which part of Nessa. `workspace` is Nessa's window: what is opened in it. |
| Access | `read`, `change` | To change includes to read. |
| Reach | none, or `everywhere` | None is the plugin's own: its project, its chats, its records. `everywhere` is everything of the person's, and includes its own. |

## Decisions

- Each Product method that a plugin may call names its right once, as `right` in
  `protocol/product/manifest.json`. The groups are declared beside it as
  `rightGroups`, each saying whether it reaches everywhere. The Rust and
  TypeScript lists of rights, and which right a method needs, are generated from
  there. Rejected: the hand-kept list of methods and one permission each, which
  had to agree in seven places.
- A method with no `right` is no plugin's to call. That is how keys, sign-in, a
  plugin's own permissions, and answering a review or a question for the person
  stay out: nothing lists them as refused, they are never offered.
- The rights sit on the app's own credential, as its permissions did. What the
  person turned off is still the store's (`turned_off`), and a credential holds
  the package's requests less that.
- One Cedar permit, `app_call.right`, compares what the method needs and whose
  work the call names with the rights held. One forbid, `app_call.shape`, holds
  what a request may never carry, or only with more: full access needs
  `chats.change.everywhere`, an issue lead needs `chats.change` and the
  plugin's own project. Whose chat it is stays the conversation policy's.
- Creating, sending and stopping are one right, `chats.change`. A plugin that
  asked for one of them is not asked about apart from the others: the narrow
  ones only ever reached the plugin's own chats.
- Every right that reaches everywhere is a critical card of its own and is off
  until the person turns it on. A right to the plugin's own work is an ordinary
  line.
- The permission to use the person's GitHub sign-in is gone. No method ever
  read it.
- Installed plugins keep what they have. The store rewrites each manifest and
  what is off from the old names to the rights, once, when it is first opened.
  A right that covers several old permissions is off if any of them was off, so
  an upgrade never turns on what the person turned off. A manifest that changed
  has a new digest, so a team's approval of the old bytes no longer covers it.
- A credential stored under the old names admits nothing. The window signs a
  plugin in again by itself. A plugin that runs its own program needs its access
  given again, as after any permission change.

## Requirements

- **APPRIGHT-001**: A method is open to plugins only when the manifest gives it a
  right in a declared group. An unknown group, access or reach fails the
  generator, and a method without a right is refused to every plugin.
  Required scenarios: right-declared-once, unknown-right-refused, no-right-refused
- **APPRIGHT-002**: A plugin calls a method exactly when it holds the method's
  group at the same or greater access and reach. `change` includes `read`, and
  `everywhere` includes its own. No other right helps.
  Required scenarios: read-changes-nothing, change-reads, everywhere-includes-own, own-is-not-everywhere, other-group-refused
- **APPRIGHT-003**: A plugin forks, stops, sends and steers in its own chats with
  `chats.change`, and in no other chat of the person's.
  Required scenarios: own-chat-forked, persons-chat-refused
- **APPRIGHT-004**: The setup sheet, and the plugin's page in Settings, name each
  right in plain words. One that reaches everywhere is its own critical card and
  starts off, on setup and when an update asks for it the first time.
  Required scenarios: critical-cards, off-until-allowed
- **APPRIGHT-005**: A credential kept under names that are no rights now admits no
  call, and says so as a refusal rather than failing to load.
  Required scenarios: old-credential-admits-nothing
- **APPRIGHT-006**: A store of the version before keeps each plugin, what it asks
  for and what is off, in the new names, and turns nothing on.
  Required scenarios: store-upgraded, off-stays-off

## Verification

- APPRIGHT-001: `scripts/product-protocol/protocol-generation.test.mjs`
  (right-declared-once, unknown-right-refused), and `spec_appright_001_*` in
  `crates/nessa-gateway/tests/product/app_session.rs` (no-right-refused).
- APPRIGHT-002: `spec_appright_002_*` in
  `crates/nessa-auth/src/adapters/cedar/policy_table_tests.rs`, every open
  method against every right at both reaches, with `app_call.right` in the
  mutant check; eval story `verification/eval/desktop/stories/app-right-exact.ts`
  over a running gateway.
- APPRIGHT-003: `spec_appright_003_*` in
  `crates/nessa-conversation/tests/conversation/app_chats.rs`.
- APPRIGHT-004: `setup-sheet.test.ts`, `plugins-tab.test.tsx`, and eval story
  `verification/eval/desktop/stories/plugin-chat-access.ts`.
- APPRIGHT-005: `spec_appright_005_*` in
  `crates/nessa-auth/src/adapters/local/registry/app_credentials.rs`.
- APPRIGHT-006: `spec_appright_006_*` in
  `crates/nessa-app-package/tests/installed_store.rs`, from a stored version 8
  database.
