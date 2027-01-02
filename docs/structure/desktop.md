# Codebase structure: Desktop host and frontend

Back to [Codebase structure](../codebase-structure.md).

## Rules for the host/shell seam

The one boundary that already exists, and the one most likely to rot silently.

- **One definition of every payload shape, imported by both sides.** Never
  redeclare the shape of a command argument or event on the receiving side. Two
  declarations of the same contract drift with no error anywhere — the compiler
  is happy on both sides right up until runtime. Command signatures and process
  roles (`nessa` / `panel` / `both`) live in `src/host/ipc-contract.ts`
  (`HostCommands`, `HostEvents`), and all Tauri `invoke` / typed `listen` calls
  go through `invokeHost` / `invokeHostBinary` / `listenHost` in
  `src/host/ipc.ts` (enforced by `scripts/architecture/tauri-ipc.mjs`, which
  checks 1:1 parity with `src-tauri/src/lib.rs` and forbids raw `invoke(` calls
  outside `src/host/ipc.ts`). Event names and `PanelSize` live in `host.rs` and
  `src/host/window.ts`; a test in `host.rs` fails if a name on the host is
  missing from the shell.
- **Every new host call goes through the existing seam and no-ops outside the
  desktop host**, or `pnpm dev` breaks quietly for whoever does design work next.
- **Pass the first payload in, do not make the shell ask for it.** State the
  shell needs to paint its first frame should arrive with the shell, not as a
  round trip after mount. Defer anything heavy that is not needed for that frame.
- **Anything per-frame is scaled by elapsed time.** Panel animation, coasting,
  easing, decay — a flat per-tick multiplier runs at double speed on a 120 Hz
  display and produces bug reports that read "feels wrong on my machine". Write
  decay as a power of elapsed time, and velocity as pixels per second.
- **Fake the clock in tests.** Anything timed gets its clock injected, including
  animation and anything that measures itself.
- **Linux is not a later port.** A change that only works behind a macOS
  `cfg` — a tray that is fatal, a size command that errors, a frost that never
  paints, a resize that jitters — is a defect, not a platform gap.

## Failure-first checklist for host code

The general questions are in the skill. What they mean here, before any new code
touching the filesystem, the OS, or another process:

- What if it runs twice — two shows, a double shortcut press, a restart
  mid-write?
- Is this failure fatal or survivable? Match the existing policy: edge failures
  degrade the surface and are logged with the `[nessa]` prefix; they do not stop
  the launch.

Settings writes are the current instance of most of this: a partial write must
not produce a file that fails to load, which is what `serde(default)` plus
writing the full defaults on first launch is buying.

## Frontend specifics

- A component either renders or coordinates, never both. Coordination lives in a
  hook; rendering takes props and has no idea where they came from.
  `src/panel/ui/app.tsx` is the chrome. Conversation UI lives in
  `src/conversation/ui/`. Host subscriptions live in `src/panel/adapters/`.
  A decision or an agent's own question in a window chat is
  `src/desktop/workspace/ui/panes/chat-ask.tsx` on the message box, over the pure
  `src/desktop/workspace/model/chat-ask.ts`. That card is code of its own: startup
  has only `panes/use-chat-ask.tsx`, which asks for it once something waits. What
  only a question needs is exported from `src/conversation/ask.ts`, not from the
  index. A sent answer is drawn as its folded
  card by `src/desktop/workspace/model/sent-answer.ts`
  ([rules](../../design/features/desktop/window-question-card.md)).
  A permission question is `src/conversation/ui/permission-question.tsx`, drawn on
  top of the panel's message box ([rules](../../design/features/desktop/panel-permission-question.md)).
  Its sentences, choices and order are pure files in `src/conversation/model/`
  (`asked-tool.ts`, `permission-words.ts`, `permission-choices.ts`, `panel-asks.ts`), beside the ones
  the desktop's review card reads too (`command-gist.ts`, `browser-ask.ts`,
  `publish-ask.ts`, `tool-input.ts`).
  A decision an agent asks for goes on that card through `src/panel/ui/owner-ask.tsx`.
  The agent's own question is `src/conversation/ui/ask-card.tsx` in the same place,
  and `src/conversation/model/question-deck.ts` decides what a press, words or Enter
  does to it. Once answered it stays in the chat as
  `src/conversation/ui/answered-card.tsx`, which the main window draws too;
  `src/conversation/model/answered-ask.ts` says what was picked.
  `option-letter.ts` beside it owns the letters of the options, `owner-question.ts`
  turns an agent's decision into the question that card takes, and
  `message-answer.ts` turns a message that answered one into the answered card.
  Clock-driven labels share the provider-scoped publication in
  `src/clock/ui/provider.tsx`; `src/clock/index.ts` is its public module map.
  Conversation and workspace supply both clocks at their composition roots:
  workspace time, and `monotonicElapsed` for a duration. The provider does
  not read the process clock itself.
- The Messages tab is panel chrome over a conversation list, like the update
  tab: `src/panel/application/messages-tab.ts` owns its place in the strip and
  its transitions, and `src/panel/ui/messages-tab.tsx` puts
  `src/conversation/ui/conversation-list.tsx` in it. The list is the gateway's
  (`sessions.list`), joined to the open tabs by
  `src/conversation/application/queries/roster.ts`; choosing a row shows that
  conversation's own tab or reopens it as one, so a thread is drawn in one place.
- Holding two keys to ask lives in Nessa Panel. `src-tauri/src/ask/` owns the held
  keys (`domain.rs`, pure), one ask at a time and what waits to be sent
  (`application/`), and the Mac's keys, picture and bar window
  (`infrastructure/`). `src/ask/` is the bar's page (`ask.html`), which listens
  with `src/dictation/`, shared with the desktop composer. The panel's page sends
  what was asked: `src/panel/application/send-asks.ts` one at a time,
  `src/panel/adapters/ask-chat.ts` remembers the one lasting chat, and
  `src/conversation/adapters/store/ask.ts` sends to it beside the person's draft
  ([rules](../../design/features/desktop/hold-to-ask.md)).
- What an agent writes for the screen in its answer, and how a stroke is drawn, is one
  module, `src/sketch/`: `model/pieces.ts` finds the blocks in an answer,
  `model/written.ts` reads their lines, `model/ink.ts` gives the path of a stroke.
  `src/panel/adapters/card-writing.ts` hands the lines of a running turn to the
  card, `src/card/` draws them on the screen, and
  `src/conversation/ui/written-screen.tsx` shows the small picture in a chat,
  `screen-picture.tsx`, which loads with the first answer that has one
  (`late-part.tsx`, which offers Try again when it does not).
- What macOS must allow the panel is one list, `src/panel/model/access.ts`. It
  decides when the list stands in for the chat, `src/panel/ui/use-panel-access.ts`
  asks macOS through `src/panel/adapters/panel-access.ts`, and
  `src/panel/ui/access-view.tsx` draws it
  ([rules](../../design/features/desktop/panel-access.md)).
- What an agent does on the screen goes through the panel's page too.
  `src-tauri/src/typing/` owns the field the person was in, and the words typed
  there. `src-tauri/src/card/` owns where the card is and whether the mouse is on
  it, with the placement pure in `domain.rs`, and `src/card/` is the card's page
  (`card.html`), which only draws. `src/panel/model/card.ts` decides which card
  shows and for how long, and `src/panel/application/screen-card.ts` carries that
  out. `src/panel/adapters/asked-place.ts` answers the gateway, and
  `src/panel/adapters/card-asks.ts` finds the question a card asks
  ([rules](../../design/features/desktop/on-screen.md)).
- The composer's vertical budget belongs to the composer, not to any notice.
  Six producers say things above the pill — a link that went nowhere, an
  update, the microphone, the draft's files, the session, the conversation — and none excludes
  the others, so the column used to push the pill out of a short window.
  `src/panel/ui/composer-notices.tsx` owns both halves of that: the room they
  may have, which is a third of the panel and scrolls (`.nessa-composer-notices`
  in `src/styles.css`), and the order they are said in. Nothing is dropped or
  collapsed. The pills of open cards (`OpenCards`) stay outside the box, pinned above
  the message box, because they are controls rather than statements. What Return and
  Command+Return send has [its own rules](../../design/features/desktop/panel-composer-send.md).
  Two checks hold it up, and they are apart because of where each can run. The
  JSX half is the `nessa/composer-notices` lint rule
  (`scripts/eslint/composer-notices.mjs`, on for the chrome alone, tested by
  `pnpm lint:rules`): it refuses a notice added as a new direct sibling of the
  box or handed to another child that renders it, and a notice inside another
  module is that module's business. The stylesheet half is
  `scripts/architecture/composer-budget.mjs`, which reads every rule that names
  the box and refuses a ceiling deleted, overridden by a heavier selector or a
  media query, beaten by a `min-height`, or left without a scrollbar; it reads
  selectors, not the cascade. It stays pure text because
  `check-architecture.mjs` runs on the Rust jobs with bare Node and no
  `node_modules`, where nothing may import a parser.
The panel Messages list follows the explicit active and archived catalogues in
`src/conversation/adapters/store/history.ts`, through the application-owned
`ConversationEffects.followList` port and gateway/scenario adapters. Its
paired publication and cleanup ordering is in
[record subscriptions](../design/record-subscriptions.md#panel-messages-list--issue-722).
Feature tests live beside the history store, gateway adapter and list UI;
`verification/eval/desktop/stories/panel-list-follow.ts` checks that the window's
list follows a chat created, archived, unarchived and deleted elsewhere.

- Product commands live in `src/conversation/application/usecases/`. The store
  is a projection: thunks call injected effects and reducers apply returned views.
  The shared tabs are `conversations` + `activeId`; beside them the
  `conversationHistory` slice holds the gateway's list of conversations, which
  is what the gateway holds rather than what this window has open. A tab's name
  is the gateway's (its view carries it) unless somebody renamed the tab. Local
  id counters live on
  `LocalTabs`, not on the model the future server will share. Other modules
  import `src/conversation` (the barrel), not files under it — `store.ts` is
  the exception, so tests do not pull the design system. Host subscriptions
  stay in adapters. See
  [adr/0002-conversation-vertical-and-gateway.md](../adr/done/0002-conversation-vertical-and-gateway.md).
  `adapters/gateway/effects.ts` owns `conversationView`, the published SDK view
  conversion used by gateway reads and browser fixtures, including note rows
  and conversion from server deadlines to the panel clock.
- `src/desktop/model/chat-address.ts` reads and writes the address of a chat,
  `nessa://session/<id>`, and of one message in it, which the server writes
  with `ConversationId::address` and `turn_address`; both are held to
  `protocol/product/samples/chat-address.json`. A reply's own words linked to
  one are drawn by `ChatLink` in
  `src/desktop/workspace/ui/transcript/chat-pill.tsx`. Opening one message
  leaves `turnAsked` in the workspace's state; `ui/transcript/turn-visit.ts`
  finds it, by `model/message-turn.ts`, and shows it once. The same
  model names a message's turn for the copy icon beside it
  (`ui/transcript/message-link.tsx`). Copying and saying that it did is
  `src/desktop/ui/use-copy.ts`, shared with the approval card.
- The desktop window's workspace is its own vertical, nested in the window:
  `src/desktop/workspace/` with `model/` (index, conversations,
  revisions, the history extent a bounded view left out — classified once in
  `src/conversation/model/history.ts` — how the window fits the side columns, failures, retention,
  session groups, the new-session lifecycle, and what a pane shows —
  `pane-item.ts`, a session or a widget, with the one codec to split panes'
  opaque key, and `last-record.ts`, the newest record of an id, which decides
  whether a pane shows a session or a new session's home), `application/` (the
  `WorkspaceSource` port and pure use cases over the workspace's state, including
  each chat's right-panel tabs in `usecases/chat-panel.ts`),
  `adapters/` (the Redux slice, commands — one list in `store/commands.ts`,
  implemented for the index, the panes, and the session in
  `store/index-commands.ts`, `store/pane-commands.ts`, and
  `store/session-commands.ts`, [the split](../design/workspace-shell-split.md) —
  effects, typed hooks, selectors, the session a pane still shows after
  the source removes it (`store/remembered-session.ts`), and
  the split panes' source in `store/`; the gateway's source and its mapping
  of conversation views in `gateway/` (its `fake-gateway.ts` keeps SDK-typed
  answer records and captured callbacks for tests and the
  [app-review fixture](../design/app-review-verification.md)); the in-memory
  source in `in-memory/`;
  focus, Escape for the widget in front (`widget-escape.ts`), the panes'
  room, what the workspace adds to a drag, first-send motion (`arrival.ts`),
  keys and focus in `dom/`; the
  host callbacks each place gives a widget's view in
  `store/widget-hosts.ts`) and `ui/` (each component once, and `layouts/`
  that only arrange them and hold the window's back and forward trail
  (`use-window-trail.ts`, over the places of `store/window-places.ts`);
  `ui/panes/` a session's pane and the window over
  them (`widget-window.tsx`), which share one header bar
  (`pane-header-frame.tsx`); `ui/chrome/panel-content.tsx` a chat's right
  panel, its widgets as tabs;
  `ui/overview/` the Agents overview, with its rules in `model/overview/`;
  the list uses immediate final placement, while `settling.ts` holds an
  answered request until the source catches up, following ADR 238),
  with `testing.ts` the fake source, the store, and the animation frames its
  tests share. A failed, cancelled, or unresolved turn keeps the gateway's
  status and diagnostic on the message, including an earlier authentication
  refusal. While Claude or Codex recovery is showing, the pane omits that
  refusal's terminal. The transcript keeps the mark, so a local retry that
  hides the card shows the failure. OpenCode, an unknown agent, and
  no agent keep the failure, because they have no sign-in card. An independent
  required-work failure on that
  refusal is the protocol's `requiredWorkFailed` flag; the terminal keeps the
  gateway's diagnostic. Questions the view lists, and the
  gateway's `interactionViewError`, are on the transcript; answering a
  question checks it is on screen, then that the view still lists it, then
  sends `answerQuestion`. A second card joins that send when its choices and
  initiator match. A different answer is not sent and is not reported as
  delivered. Those orderings are
  [desktop question flights](../design/desktop-question-flights.md). The next frame drops the question. The window has its own store (`src/desktop/store.ts`) and composition
  (`src/desktop/dependencies.ts`). Where its workspace comes from is the
  window's too: the host's gateway, a browser's, a seeded run, or the sample, by
  `src/desktop/model/workspace-backend.ts`, with the desktop app's connection
  in `src/desktop/adapters/host-gateway.ts`. How the window's keys are matched and
  written on this platform is the window's, not the workspace's:
  `src/desktop/model/keyboard.ts`, with the platform read once in
  `src/desktop/adapters/platform.ts`. The shared binding adapter consumes a matched
  chord before running its command; availability does not release native key
  defaults ([workspace shortcuts](../design/workspace-shortcuts.md)).
  So is the one id encoder
  (`src/desktop/model/id-encoding.ts`), which writes any string, a lone
  surrogate too, in an alphabet a separator is never part of; whatever joins
  ids into one string encodes them through it. Views select what they show — a pane its own
  session, a row its own summary — and the architecture check refuses a view
  that selects the whole workspace. Settings is `src/desktop/settings/`
  (its map is `index.ts`), a typed catalogue (`model/`) rendered generically
  (`ui/`). Its Integrations tab manages the gateway's stored MCP servers
  (#391): the reducer and its sentences in `model/mcp-servers.ts`, the
  window's client read into them in `adapters/mcp-servers-gateway.ts`, and
  the tab in `ui/integrations-tab.tsx`, given by composition
  (`dependencies.ts`, `main.tsx`) only where the window has a gateway.
  A remote row shows its URL and redacted authorization facts, and
  Authorize and Revoke call `mcpServers.authorize` and `mcpServers.revoke`.
  Settings › Plugins (PLUGIN-017) is one read model over both plugin tiers:
  `model/plugins.ts` turns the installed apps listing, the MCP servers, each
  agent's own hooks and the cookie helpers into cards, and
  `ui/plugins-tab.tsx` reads each through what its owner publishes
  (`useMcpServerList` in `ui/use-mcp-servers.ts`, which Settings › MCP
  servers uses too; `useNativeHooksChoice`; `useCookieHelpers`, over the
  source in `adapters/cookie-helpers-source.ts` that `main.tsx` passes to
  composition only in the desktop app) and sends
  each card that is not an app on to the page that owns it
  (`SettingsOpenTab`). An installed app's page (PLUGIN-022) is
  `installed-apps/ui/app-settings.tsx`, over `installed-apps/model/app-changes.ts`. What the person
  could add (PLUGIN-018) is read by `useAppCatalogue` in
  `installed-apps/ui/use-app-catalogue.ts`, and Add goes through the setup
  sheet of `installed-apps/ui/installed-apps-context.tsx`. The tabs an app's page
  asks for (APPTAB) go through its frame bridge: `installed-apps/model/app-tabs.ts`
  reads the ask and words a refusal, the gateway's `product/app_tabs.rs` answers
  it, and `issues/ui/use-app-places.ts` puts an allowed one in the app's place.
  What it asks the person for (APPPICK) goes through the same bridge:
  `installed-apps/model/app-pick.ts` reads the ask and
  `installed-apps/ui/app-pick.tsx` opens the composer's model picker, the
  dialog that connects an account (`settings/ui/connect-account.tsx`) or the
  folder window. That window is `src/desktop/folder-picker/`: `ui/choose-folder.tsx`
  is what others open, `model/folder-view.ts` owns where it is and
  `adapters/gateway/machine-folders.ts` reads the folders of a computer from its
  gateway (`machineFolders.`).
  Settings › Agents and skills (DEFSPAGE) is `settings/definitions/`: `model/` holds
  the order, search, changed lines and what goes with what as plain functions,
  `adapters/definitions-gateway.ts` asks the gateway (`definitions.`), and
  `application/desk.ts` keeps, for each gateway, the open place, the draft and the change
  under way, also while the page is closed.
  What stands beside a chat (COMPANION) is kept in memory by
  `nessa-conversation/src/application/companions.rs`, answered by
  `nessa-gateway-sessions/src/companions/`, and checked against the installed
  views by `nessa-server/src/composition/companion_views.rs`. The window draws its
  button in `workspace/ui/panes/composer-companions.tsx` and the big view in
  `workspace/ui/chat-views/chat-companion.tsx`.
  Nessa's own views there are the services, the keys, the databases, the requests and the simulator. The keys (CHATSECRET)
  are in `src/desktop/secrets/`: `model/chat-keys.ts` puts a chat's asks beside the saved keys,
  `application/give-key.ts` keeps a key before the ask is answered, and
  `workspace/ui/chat-views/chat-keys.tsx` puts the page beside the chat. The services (SERVICES)
  are `src/desktop/services/`: `model/service-list.ts` owns which answer is shown and what
  was asked of each service, `adapters/gateway/services.ts` asks the gateway the chat
  runs on, and `workspace/ui/chat-views/chat-services.tsx` puts the list beside the chat.
  `application/found-servers.ts` there owns what else was found in the chat's folder, for the page and for
  the button of `workspace/ui/panes/use-services-beside.ts`.
  The databases (DATABASE) are `src/desktop/databases/`: `model/page.ts` owns which question
  the page is on and which answer still counts, `application/found-databases.ts` knows which
  chats have one, on `src/desktop/application/chat-looks.ts`, `adapters/databases-gateway.ts` asks the gateway, and
  `workspace/ui/chat-views/chat-database.tsx` puts the page beside the chat.
  The scorecard of a chat (CHATSCORE) is `src/desktop/scorecard/`, and nothing shows it yet:
  `application/ports.ts` names what a gateway must answer, `model/latest.ts` owns which answer is
  shown, `model/parts.ts` owns a list shown in parts, `ui/scorecard-row.tsx` is its row for
  Chat details and `ui/scorecard-focus.tsx` the view that row opens.
  The requests of a project (APITEST) are `src/desktop/requests/`: `model/page.ts` owns each
  request's text, draft and answer, `model/to-send.ts` decides what is sent,
  `application/found-requests.ts` knows which chats have some, also from the ports that
  `src/desktop/services` says answer, `adapters/requests-gateway.ts` asks the gateway, and
  `workspace/ui/chat-views/chat-requests.tsx` puts the page beside the chat.
  Which of the four show (PROJTOOLS) is `src/desktop/tools/`:
  `application/tool-choices.ts` is the window's one copy of what each gateway keeps, for a
  project or for all, and asks one thing of a gateway at a time, so an older answer never
  comes last. The buttons and the card an agent shows read it through
  `workspace/ui/use-tools-here.ts`, the project's page through `tools/ui/`, and Settings through
  `settings/adapters/environment-settings-gateway.ts`.
  The simulator (SIMVIEW) is `src/desktop/simulators/`:
  `model/phone-session.ts` owns which phone is shown and what was asked of it,
  `model/touch.ts` numbers the steps of a finger on it,
  `model/fold.ts` places the halves of a phone that folds and finds what is under
  the pointer on them,
  `adapters/gateway/simulators.ts` asks the gateway, `adapters/browser/phone-picture.ts`
  draws the live picture, whose JPEGs `adapters/browser/still-reader.ts` reads in a
  worker, and `workspace/ui/chat-views/chat-simulator.tsx` puts it
  beside the chat.
  The tools it lends the chat's agent (LENT) are declared in
  `nessa-app-package/src/domain/lent_tool.rs` and called as the plugin by
  `nessa-gateway/src/product/lent_tools.rs`. Those of Nessa's own view are in
  `lent_tools/simulator.json` beside it, and `lent_tools/as_person.rs` calls them by
  the sign-in of whoever put the view there. The agent's shell reaches them with
  `nessa tool` (`nessa-gateway-host/src/cli/application/lent_tool.rs`) over the relay
  socket, by the pass `ConversationGrants` gives it, and saves a picture in the
  answer to a file (`nessa-gateway-host/src/cli/infrastructure/pictures.rs`).
  `simulators/ui/agent-access.tsx` is where a person says how much is lent.
  An installed app's page turns what it asked for in Nessa on or off
  (PLUGIN-019) through `installed-apps/ui/app-permissions.tsx`, over the states
  in `installed-apps/model/app-permissions.ts`; the cards it shares with the
  setup sheet are `installed-apps/ui/ask-cards.tsx`. An installed app
  Nessa made takes the version Nessa ships from `useAppCatalogue` too
  (PLUGIN-020: `updateFor` in `installed-apps/model/app-catalogue.ts`), and
  Update goes through the installed apps context's `update`. A card's page
  takes the place of the Settings page title (`useOwnHeader`).
  Devices has two views (`DEVICELIST-001`, `DEVICELIST-002`):
  `devices/ui/devices-view.tsx`, which `settings/ui/devices-tab.tsx` draws in
  Settings, and `devices/ui/machines-view.tsx`, the sidebar's, over
  `devices/model/machines.ts`. Setting a team server up on AWS
  (`devices/ui/aws-setup.tsx`) opens from `settings/ui/spaces-tab.tsx`.
  Devices' PeerRead gateway entry (#893) is `devices/ui/add-gateway.tsx`, drawn
  by `devices/ui/add-gateway-cards.tsx`,
  with an explicitly bounded Human reauthentication scope in
  `devices/adapters/gateway-pairing.ts`. Composition injects the connector,
  stage, ids and timers. `devices/ui/gateway-invitation.ts` owns the immutable
  selected page value (status, code, approval result and keyed fingerprint).
  `devices/model/gateway-pairing.ts` formats the enrollment command as one quoted
  JSON argument. The normal panel session supplies the pinned endpoint;
  only pairing methods reach the view. Its orderings are in
  [Same person](../design/access-grants.md#desktop-human-reauthentication).
  Linked devices (#462) is the same shape: `model/linked-devices.ts` (its
  sentences in `model/linked-device-words.ts`) and
  `model/device-key.ts`, `adapters/linked-devices-gateway.ts`, and
  `ui/linked-devices-tab.tsx`, which composes the UI kit's settings rows,
  switch, pairing code, fingerprint and orbs. See
  [adr/done/238-desktop-workspace-frontend.md](../adr/done/238-desktop-workspace-frontend.md).
  `ui/source-list/overview-quiet.ts` owns delayed sidebar metadata for one
  workspace store and DOM root; `WorkspaceShell` supplies that pair through
  `OverviewQuietProvider`. The shell coordinates (`use-workspace-window.ts`)
  and `workspace-layout.tsx` renders; Settings does the same
  (`use-settings-surface.ts`, `settings-layout.tsx`). The overview owns interaction suppression on
  `.workspace-content`, leaving each region’s independent state intact.

- Widgets are the desktop window's vertical for what a plugin draws
  ([ADR 326](../adr/done/326-widgets.md)): `src/desktop/widgets/` (its map is
  `index.ts`) owns the reference (`model/widget-ref.ts`), the states and
  places, and the one table of what a host draws for each
  (`model/host-table.ts`); the registry plugins are looked up in — native
  ones registered in composition, `app` ones (MCP Apps, ADR 344) at run time —
  and a host's Escape (`application/`); the registry's React context and the
  host context read from the page (`adapters/`); the plugin contract and the
  hosts — the card in a message, a widget's body in a pane or the window
  (`ui/`); and the sample plugin composition registers while the sample
  workspace is in use (`fixture/`). The `app` kind's renderer is its own
  responsibility under `app/` (#349): reading a frame's messages into typed
  copies, the CSP built from `_meta.ui.csp`, display modes onto places, the
  host context and one view's lifecycle (`app/model/`); the `ui/*` bridge
  and its ports — the server, the tool calls, the conversation, links,
  downloads, the timers — and the one text an app's message is sent as,
  held to the client's bounds, which the gateway's conversation and the
  sample's both ask (`app-message.ts`) (`app/application/`); the frame transport, the page's
  style variables, where the sandbox proxy is and its frame's sandbox flags
  (`app/adapters/dom/`); the server port over the gateway's
  `client.plugins` and `client.files` (`app-gateway.ts`) — the typed outcomes, the resource ticket redeemed once,
  each mount's release — the conversation port over the same client, an
  app's messages and its model context, sent in the order each mount gave
  them and answered through the server port's one table of the gateway's
  codes (`app-messages.ts`, #390), and the calls an app's widgets name, read
  from a conversation view's MCP tools, with an app plugin registered per
  server (`app/adapters/gateway/`, #384); the proxy itself and the dev server's listener for
  it (`app/sandbox/`, served
  in the desktop app by `src-tauri/src/app_sandbox.rs`), and the build of the client a
  plugin's page is given (`app/sandbox/page-client.ts`, bundling
  `packages/nessa-client/src/entrances/page.ts`); the view the hosts
  draw (`app/ui/`); and a fixture server's app, whose messages land in the
  sample workspace (`app/fixture/`). How an app's
  widgets are named — `mcp:` and the server, and the call's session, execution
  and tool ids —
  is stated once, in `app/model/app-ref.ts`, which the transcript uses. It
  knows no plugin and imports no other vertical. The workspace draws the
  chrome around the hosts and carries out their callbacks with its own
  commands. The desktop's verticals depend one
  way, widgets ← workspace ← subagents ← experiments, each importing only
  those before it; `scripts/architecture/desktop-verticals.mjs` refuses an
  import against that direction, in every form of import it reads, and the
  window's composition (`main.tsx`, `dependencies.ts`), which imports them
  all, is outside the rule.
  A third-party package that runs as a plugin surface or as its own process
  is planned in [the application framework](../design/application-framework.md).
  The plan is not built. It starts from this widget host and from the MCP App
  mount, and it reuses the [access grant](../design/access-grants.md).
- Subagents are the desktop window's vertical for the agents a conversation
  puts to work ([ADR 329](../adr/todo/329-subagents.md)): `src/desktop/subagents/`
  (its map is `index.ts`) owns the child as the panel shows it
  (`model/subagent.ts`, taglines in `model/tagline.ts`), the read-only source
  and the join of several (`application/ports.ts`), what the widget answers
  (`application/widget-state.ts`), and which child a conversation's panel
  shows (`application/selection.ts`, reached from outside through
  `useOpenSubagent`). The sample source
  (`adapters/in-memory/sample-source.ts`) fills the retry-budget sample on
  the injected clock and is joined under `sample` from composition only
  while the sample workspace is in use; a window on another source keeps an
  unread source and does not register the plugin. The panel (`ui/`) is the
  native `subagents` widget: a list and a read-only transcript, in a pane
  and in the window, and the conversation's subagents in its pane header
  (`SessionAccessory`, drawn by the workspace's slot). Counts live in
  `src/desktop/model/counts.ts`. The preview is the window preference
  `useSubagentsPreview`, offered under Settings › Advanced › Experimental.
- What a person does with an artifact in the Library
  ([contract](../../design/features/desktop/library-actions.md)) is
  `src/desktop/library/`, whose map is `index.ts`. `model/library-place.ts` owns
  where the Library is, `model/library-folders.ts` what is drawn in which folder
  and what a finished move did, and `model/library-where.ts` what a row says
  about its place. `application/ports.ts` is the folder port, with its stand-in
  in `adapters/in-memory/`. `LibraryProvider` gives a window its folder source,
  chosen in `src/desktop/dependencies.ts`, and `openLibrary` opens the Library
  from another part of the window.
- A window's end of a live document
  ([contract](../../design/features/desktop/live-doc-session.md)) is
  `src/desktop/live-docs/`. `model/delivery.ts` owns when to save,
  wait or join again. What is not saved yet is in the sync engine's queue on this
  computer's disk (`@nessalabs/nessa-sync-web`), which
  `adapters/window-storage.ts` opens and `adapters/crypto/typing-lock.ts`
  locks. `adapters/gateway/courier.ts` sends what closed windows left.
  Opening one without a connection
  ([contract](../../design/features/desktop/live-doc-offline.md)) is
  `adapters/gateway/kept-copy.ts` over the engine's copies,
  `adapters/storage/kept-docs.ts` for names and unused writer numbers,
  `adapters/host/person-keys.ts` for the key in the keychain, and
  `adapters/gateway/rechecks.ts`, which asks the gateway what may stay.
  `adapters/gateway/standings.ts` says whether a gateway is still set up here, and
  `adapters/gateway/forgetting.ts` deletes what is kept of one that is gone.
  `src/desktop/library/model/library-kept.ts` makes the Library's rows of it.
  `application/ports.ts` is `DocSession`, what a live editor reads.
  `adapters/gateway/` carries it over `client.docs`, and `testing/` has a gateway
  and windows in memory. `model/shown.ts` owns what a
  view shows of a live document
  ([contract](../../design/features/desktop/live-doc-view.md)), `ui/use-live-doc.ts`
  follows it, and `ArtifactDocument` in the workspace draws it.
  `adapters/in-memory/sample-docs.ts` fills the sample window.
- What the desktop's Nessa Cloud screens read is two verticals
  ([contract](../../design/features/desktop/cloud-contract.md)).
  `src/desktop/publish/` owns published pages and `src/desktop/cloud/` owns
  copies, the devices of the account and usage (each one's map is `index.ts`): pure models,
  the ports in `application/ports.ts`, and stand-ins in `adapters/in-memory/`.
  `cloud/model/held.ts` owns what a screen holds of one port, the last value and
  the one open change, and `useHeld` (`cloud/ui/cloud-sources.tsx`) is how a
  screen uses it. The checks every adapter keeps are in `cloud/testing/` and
  `publish/testing/`. The [Share box](../../design/features/desktop/share.md) and a
  page's settings are in `publish/ui/`: `publish/model/share.ts` picks the screen
  for a standing and the next step to private, `openShareBox` opens the box from
  anywhere, and the sidebar's view says which page's settings the Library shows.
  An agent's question before it publishes is an approval drawn by
  `workspace/ui/transcript/publish-ask-card.tsx`. No gateway adapter exists yet, so
  `DesktopDependencies.cloud` is absent outside the sample window, which opens
  each state with `?cloud=<state>`.
  The devices of the account, and the notice when one signs in
  ([rules](../../design/features/gateway/nessa-cloud-devices.md)), are
  `src/desktop/cloud-devices/`: pure models of the list and of who is new, the
  dialog in Settings and the notice.
  The screens for building an app together
  ([rules](../../design/features/desktop/building-together.md)) are in
  `publish/ui/builders/`: the Builders tab, the draft strip, the two-changes box
  and the copy box. What they may publish, and over which change number, is
  decided in `publish/model/building.ts`. Their Lightbox states and
  `building-preview.html` draw from `publish/ui/builders/fixture/`.
- `dictation-preview.html` draws the composer in each state of speaking, and the
  small call window while it listens, from `fixture/dictation-preview.tsx`.
- `github-issues-preview.html` draws the GitHub issues page from
  `github-issues/fixture/`. The page makes its own feed adapter when it opens
  (`github-issues/ui/use-github-feed-gateway.ts`), so the window starts without it.
  A pull request's code is read in parts and joined by the pure
  `github-issues/model/pull-changes.ts`, and drawn by `github-issues/ui/github-pull-code.tsx`
  in the review view chats use (`src/desktop/ui/change-review.tsx`). The sample
  workspace's pull requests are in `github-issues/adapters/in-memory/`.
- The model picker stages a selection for the next message, in the window and in
  the panel ([panel](../state/services/desktop/chat/change-the-model-in-the-panel.md)).
  `src/chat-core/` decides what a message's model needs (`model/model-change.ts`),
  runs the change in order (`application/make-model-change.ts`) and asks the
  gateway for it (`adapters/ask-for-model.ts`). It imports neither app, which
  `scripts/architecture/chat-core-boundary.mjs` holds.
  `workspace/model/model-choice.ts` holds what the window keeps of a change, and
  the usable selection check shared by the subscription and Retry.
  `adapters/store/session-commands.ts` captures the target on admission and
  drains waiting messages in order. `adapters/store/model-commands.ts` gives
  the core what the window holds and settles the matching attempt. A stale
  selection refusal makes Retry refresh the existing conversation subscription.
  Team chats get the target from `adapters/store/profile-commands.ts` and bind
  the profile before submission. `model-commands.test.ts` exercises ordering,
  removal and retry.
  In `adapters/gateway/gateway-source.ts`, each pending read owns its snapshot
  requirement across subscription replacements. `gateway-source-usage-limit.test.ts`
  checks overlaps between preference and selection reads.
  `workspace/ui/decisions/decision-answers.tsx` owns answers across
  the per-chat dialog, viewer and issue entry. Its `useRetryMessage` routes
  an owner answer from the transcript, overview or profile picker through the
  same provider. The outbox keeps the original ask ID and records when delivery
  is uncertain. `observeAnswerDelivery` in `adapters/store/session-commands.ts`
  watches the outbox through direct send, queueing and Retry. The first receipt
  or matching transcript retirement triggers the provider’s decision read.
  `verification/eval/desktop/stories/model-selection-rows.ts` checks waiting
  and retry rows, replacement questions and handoff dividers in Chromium and WebKit.
- The desktop composer's draft is typed in one of two elements, both marked
  `data-composer-field` and owned by `src/desktop/ui/composer-field.tsx`: a text
  box, until the editor that draws pills (`composer-editor.tsx`) has loaded, and
  then that editor. The change waits until it cannot be noticed: nobody has
  focused or scrolled the box yet, or its message was just sent and it has the focus. Focus goes along only in the pane in
  front (`FrontPaneContext`, answered by `workspace/ui/panes/pane.tsx`). Styles, focus and stories find the field by that mark, never
  by its tag. The words that become pills are listed once, in
  `src/conversation/ui/composer-chips.ts`, for the window and the panel.
- The desktop composer's Send and Stop controls have separate DOM identities
  (`src/desktop/ui/composer.tsx`). A gesture that began on one cannot invoke
  the replacement action after a source phase change; the unsent draft stays.
  `composer-action-lifetime.test.tsx` checks both directions and activation
  of the current control under StrictMode. The replayable native-pointer,
  keyboard and focus regression for Chromium/WebKit lives beside its synthetic
  evidence in `docs/reviews/evidence/composer-action-identity-1000/` while the
  shared verification tree is held unchanged.
- The shared desktop light's fixed grain tile lives in
  `src/desktop/ui/ambient-grain.png`, drawn by `.desktop-grain` in the desktop
  stylesheet. It is pre-rendered to keep SVG turbulence out of runtime raster
  work (#370); `verification/eval/desktop/stories/desktop-smoke.ts` checks its image
  format, tile size and compositing in Chromium. The two drifting washes are the
  same idea (#1249): `DesktopAmbient` (`src/desktop/ui/ambient-light.tsx`)
  paints each once into a small texture and the stylesheet scales that
  texture by the drift, so WebKit does not re-blur a full-window gradient
  on every frame. `ambient-overview.ts` checks the overview still finishes
  inside its 10s wait.
- Split panes are a module of the desktop window's, not of the workspace:
  `src/desktop/split-panes/` (its map is `index.ts`) owns the pane layout, its
  sizing, drops and the drag's phases (`model/`, pure), the port a host
  implements (`application/ports.ts`, `SplitPanesSource`), the drag, FLIP and
  Tab order and the names a host may see of the page (`adapters/dom/`,
  `marks.ts`), and the grid and its stylesheet (`ui/`). A host supplies one
  source that reads its layout and carries out every change through its own
  commands, and spreads the grid's `frame` on its own pane root; the
  workspace is that host (`adapters/store/split-panes-source.ts`,
  `ui/panes/pane-grid.tsx`); its flight duration is composed in `styles.css`.
  `flip.test.tsx` covers the zero-duration path and interrupted-flight cleanup;
  `drag.test.tsx` covers preview retirement on that path. Other modules import the barrel, any of the pure
  model's files (a model or use case, which may not import React, must), and
  — from a test — `split-panes/testing`; split panes import no host, only the
  four desktop shared parts the rule names (motion, reduced motion, hold
  still, the resize edge).
  `scripts/architecture/split-panes-boundary.mjs` refuses the rest, in every
  form of import it reads (named, side-effect, `import()`, `vi.mock`,
  `vi.doMock` and `vi.importActual`/`vi.importMock`; not `require()`, path aliases or
  specifiers built at runtime, which the source does not use); a test may
  still read a stylesheet's text by URL.
  A name of the page's a host writes out whole, or reads through `dataset`,
  is held to the published ones by `src/desktop/styles.test.ts`; one built
  at runtime is not read. The resize edge that the grid and the side
  columns share is the desktop's (`src/desktop/ui/resize-edge.tsx`). See
  [adr/done/253-split-panes-component.md](../adr/done/253-split-panes-component.md).
- A preview offered under Settings › Advanced › Experimental is a window
  preference that decides only whether the window offers a way in; the
  feature itself lives in the vertical that owns it, as the Agents overview —
  a preview once, always offered now — lives in the workspace.
- Design-system components are consumed, not wrapped "just in case". A wrapper
  with no behaviour is a layer that only forwards.
- Decisions live in `model/` and `application/` and are tested as plain
  functions; rendering is tested as markup through `react-dom/server`. An effect
  that only React can run — one host call per mount, focus placement, cleanup
  on unmount — is tested in a file that opts into the DOM with
  `// @vitest-environment jsdom`, mounts with `react-dom/client` and React's own
  `act`, and wraps in `StrictMode` because `main.tsx` does. The global test
  environment stays `node`: the CI gateway harness copies `vitest.config.ts`
  with a fixed dependency list, and every other test needs no DOM.
  `src/onboarding/ui/use-setup-handoff.test.ts` is the example.
- Host-window interaction goes through one seam (as it already does), so the UI
  runs in a plain browser with the seam no-oping. Keep that property: it is what
  makes design work fast, and it is a real architectural boundary, not a
  convenience.
- Persisted UI preference is state with an owner. The frontend owning the
  surface choice and the tray reflecting it — rather than the tray owning it —
  is the right direction; keep new preferences pointing the same way.
- Frost is a host concern. macOS uses a native effect view; Linux and the
  browser use CSS. The shell picks via `data-host`, it does not reach for
  `backdrop-filter` on the macOS Tauri window.

The state gallery is [Lightbox](https://github.com/nessalabs/lightbox), served
only by the dev server at `/__lightbox/`. Each feature's states sit beside its
code as `*.states.tsx`; `src/desktop/lightbox.setup.tsx` names the themes,
layers and inventory, and `src/desktop/lightbox/` holds what the state files
share: driving the sample window (`window.ts`, shortcuts read from
`workspaceShortcuts`), the failure reasons split by the startup screen
(`reasons.ts`), and the inventory the coverage report counts against
(`inventory.ts`). `npx lightbox coverage` and `npx lightbox shoot --layers` run it.

## Copying send diagnostics

`src/conversation/ui/send-failure.tsx` receives clipboard writing from composition
through `ClipboardProvider`. `src/host/window.ts` selects the official Tauri
clipboard plugin in native windows and the browser Clipboard API in previews.
The native capabilities grant only text writing to `main`, `setup` and `desktop`;
`scripts/desktop/clipboard-permission.test.mjs` checks the local window scope
and excludes clipboard reading. The shared control retains the full diagnostic
for an explicit Copy action and reports write failure without claiming success.

## Provider authentication recovery

`src-tauri/src/provider_authentication/` owns the trusted-window login launch
command in `commands.rs`, the closed provider values and injected
`ProviderLogin` port in `contracts.rs`. Platform-owned adapters live in
`src-tauri/src/platform/{macos,linux,other}/provider_login.rs`; the existing
platform selection seam re-exports the adapter injected by composition. macOS
opens Terminal; Linux and other hosts report unavailable. Named tests live in
`src-tauri/tests/provider_authentication/commands.rs` and
`src-tauri/tests/platform/{macos,linux,other}/provider_login.rs`; `mod.rs` maps
ownership and declares/re-exports these modules. The provider enum chooses each
CLI's default login command. macOS keeps a bounded 120-second wait for first-use
Automation consent. The effective bundle's Apple Events entitlement and purpose
are checked by `scripts/desktop/terminal-automation.mjs`, called from the existing
macOS release verifier; its regression tests include missing effective declarations.
Tauri merges the declared `src-tauri/Info.plist` and signs with
`src-tauri/Entitlements.plist`.
`AgentError::authentication_required` reads the explicit adapter-owned refusal;
the ACP worker translates its protocol’s reserved authentication code into that
variant. Generic provider errors keep their numeric code and diagnostic.
`crates/nessa-projection/src/projection.rs` publishes it through one
`authentication_refusal` owner: a retained provider report owns dispatched
outcomes; without a report, the primary typed terminal startup cause survives
queue audit/storage wrappers. Independent failure notices remain separate. SDK
new/resume contracts and public Agent queue/storage restoration live in
`crates/nessa-acp/tests/acp/contracts/{codex,agents}.rs` and
`crates/nessa-agent-engine/tests/application/agent_execution/agents/initialization.rs`.
Live/restored projection regressions live in
`crates/nessa-projection/tests/projection.rs`. The desktop
maps the refused execution identity and latest published input across dispatched
and pending inputs, then draws
the shared `src/provider-authentication/ui/provider-sign-in.tsx` (on the
`agent-mark-card.tsx` frame), with its
workspace Redux controller in `workspace/ui/transcript/provider-sign-in.tsx`.
`src/provider-authentication/model/recovery.ts` owns recovery eligibility for both
surfaces: the refused execution must be the latest published input, and no retained
local submission may have begun after observing that input. Local sends retain
that observed identity (null before any input); repeated views preserve it.
An older delivery failure cannot hide a newly observed refusal. A local send made
after observing a refusal retires its recovery even if delivery fails, and the
pane shows the refusal's terminal that the card had replaced; `ui/transcript/transcript.test.tsx` and the
provider-sign-in browser fixture exercise both states and the accepted queued,
running and output transitions.
The floating panel carries the same typed fact through `applyView` and replaces
that turn's error divider with the shared card. It shows the required-work
diagnostic beside the card only when that turn's `requiredWorkFailed` is set.
Its App receives the login action from composition. The card imports neither a store nor a host. See [ADR 501](../adr/todo/501-provider-authentication-recovery.md)
for states and the Claude internal-error limitation.

The panel's causal recovery integration test is
`src/conversation/adapters/store/authentication-recovery.test.tsx`: local send,
retry and replacement use cases followed by the real transcript renderer.
