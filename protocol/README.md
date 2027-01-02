# Gateway protocol

The gateway serves authenticated WebSocket sessions at `/connection`. It sends
`connection.challenged`, accepts `connection.authenticate`, and returns verified session
metadata. Every product command checks current credentials, membership, and policy.
HTTP `/health` reports process liveness only.

| Source | Purpose |
| --- | --- |
| [providers/](providers/README.md) | Proposed machine-local issue and review provider contract and synthetic fixtures |
| [product/manifest.json](product/manifest.json) | Authenticated method and event catalog. Each method declares the grant Cedar is asked for, or `null` when another owner admits it, and the admission `lane` it waits in (`requests`, `controls`, `recordReads`, `appCalls`, `deletions`, `uploadBegins`, `artifactReads`, `changeReads`). `sharedErrors` names the refusals any method may give, what each means and, as `wire`, how today's answers spell it |
| [product/method-facts.json](product/method-facts.json) | For each method, whether it changes something that outlives the connection and what a repeat does: `safe` (with the `guard` param it needs or the id it `ends`), `remembered` (with the tests that prove it) or `once`. `requestIdOf` says what a `requestId` names when it is not the call's own. `errors` lists the codes a method adds to the shared refusals, `errorDetails` names the shape of what one of these codes says beside it and whether it `always` does (the key is the code, or `Enum.code` where two enums hold it), and `sharedErrorDetails` names the shape of what a shared refusal says beside its code. A new method needs a row |
| [product/v1.json](product/v1.json) | Session, credential, and termination payloads |
| [manifest.json](manifest.json) | The transport: its version, default address and the schemas of its frames |
| [schemas/v1/](schemas/v1/) | Shared payloads, frames, and shortcut documents |
| [defaults/](defaults/) | Bundled shortcut defaults, the stage → gateway port table, the Nessa GitHub App (`github-app.json`), and the macOS permissions the drag guide knows (`macos-permissions.json`) |
| [fixtures/v1/](fixtures/v1/) | Validated shared wire examples |
| [fixtures/github-relay-gap.json](fixtures/github-relay-gap.json) | Retention-gap receipt shared by Worker and native HTTP-to-inbox contract tests |

```sh
pnpm protocol:generate
pnpm protocol:check
```

Edit source schemas and manifests together with callers, fixtures, and handlers.
Generated TypeScript and Rust files name their source in their headers. No protocol
or schema version bump is needed merely to change this repository's current contract.

| Name | Purpose |
| --- | --- |
| `connection.challenged` | Per-socket nonce and accepted protocol range |
| `connection.authenticate` | Credential proof and nonce; returns verified session |
| `connection.get` | Current authenticated metadata |
| `gateway.getHealth` | Authorized health read (`machines.read`; for a plugin, `machines.read.everywhere`) |
| `gateway.getReach` | Where this gateway can be reached beyond the local network (`machines.read`, which an owner phone holds; for a plugin, `machines.read.everywhere`): the web tunnel's public address while it is ready, else `null`. A paired device keeps it to reach the gateway away from home. See [reaching the gateway through a tunnel](../docs/design/auth/tunnel.md) |
| `issueProviders.check` | [Check the configured issue provider](providers/README.md#gateway-probe) through a supervised handshake (`issues.manage`, plus `issues.setSource` admission for a bound project) |
| `gateway.getActivity` | Whether anything on the whole gateway is at work now (`machines.manage`, or for a plugin `machines.read.everywhere`; params `{}`): `runningSessions` (any principal's turns still opening, running, or holding an app review), `backgroundCommands`, `appCalls` (MCP App tool calls under way) and `openTerminals`, and `busy` when any is above zero. `gateway.drain` counts the same work before a Cloud Box sleeps |
| `gateway.drain`, `gateway.reopen` | Put the whole gateway to rest before its Cloud Box stops (`machines.manage`; params `{}`). `gateway.drain` joins admitted commands, then closes admission and terminal opening only if nothing runs, and answers `{drained, activity}`; busy, it changes nothing. `gateway.reopen` admits again. A drained gateway admits nothing until it is reopened or stops. See [cloud box sleep](../docs/state/services/gateway/cloud-box-sleep.md) |
| `sessions.create`, `sessions.get`, `sessions.send`, `sessions.steer` | Conversation creation, projection reads, and input submission. Send and steer accept `ifSelection` with `agent` and `model`. A team chat checks the bound profile, then aligns and checks the running selection. A mismatch settles the send or steer with `selection_changed` before admission. The same request replays that refusal. An admitted turn keeps its original answer. `sessions.create` accepts `base` with a `branch` and `ownCopy`: the chat works in its own Git worktree from that branch, or in the project's folder, which must be on it. With `ownCopy` and no `branch` the gateway decides, and falls back to the project's folder instead of refusing. `not_a_repository`, `branch_not_found` and `folder_on_other_branch` are answered before anything is made, and `own_copy_not_made` when Git could not make the worktree. See [a chat that starts from a branch](../design/features/gateway/chat-base.md) |
| `sessions.list` | The caller's conversations, newest first, with title and last line said, at most 500, and `complete` saying whether that is all of them; archived ones only on request; opens no provider |
| `sessions.listAll` | One catalogue page of those same summaries, creation order, when the list is not all of them. `complete` is true only when the pass is finished. A false page, including one with no cursor, is not every stored summary. The page size is the catalogue bound. It does not raise the 500-row list, and it opens no provider |
| `sessions.followList` | Follow the caller's conversations, active or archived: a start with every row, newest first, then each row that changed or left, with what runs now and what other gateways share. `follows.changed` and `follows.ended` carry it. See [the list's page](../docs/state/services/gateway/follow-list.md) |
| `sessions.followView`, `sessions.follow` | Follow one conversation's view, or its saved events, until `follows.stop`. Each view is what `sessions.get` would return now, told whole when it differs. Events are told once each, in order, with a place that `after` goes on from; `from: "first"` starts at the first event and `kinds` tells only those. Changes come in `follows.changed` and the one end in `follows.ended`, as for every follow ([following](../design/features/gateway/following.md)) |
| `turns.followView` | Follow how one message stands, until `follows.stop`: `working`, `waiting_for_person`, or `ended` with its outcome and the whole final text, in several changes when it is long. A message that goes on after a restart or a usage limit has not ended. A turn the session doesn't have ends the follow with `turn_not_found` ([answers](../design/features/gateway/answer.md)) |
| `sessions.setCompanion`, `sessions.removeCompanion` | Put a view beside a session, or take it away: a plugin its own, a person one of Nessa's own; a person can take away any. Kept in memory and listed in the session's view |
| `sessions.archive`, `sessions.unarchive`, `sessions.rename`, `sessions.delete` | Hide or restore a conversation in the list; rename it; delete permanently (history, uploads and summary erased, audit kept, identity never reused) |
| `sessions.listDecisions` | What the conversation's agents asked its owner with `ask_owner` and what became of each (waiting, decided by the owner's next message, or replaced by a newer ask), newest first, at most 100; the owner's alone |
| `decisions.getHelper` | The caller's decision settings for a project, or their defaults: whether the helper screens, may send back, and who settles an easy-to-undo ask (`easyChoices`: `you`, `wait` or `helper`) after what wait (`easyAfterSeconds`, 60 to 86,400). Until set: `wait`, 300 seconds. `decisions.setHelper` changes them |
| `decisions.setAutoPick` | Pause or resume auto-pick on one waiting decision, the owner's alone. `sessions.listDecisions` lists when each waiting one is due (`autoPickDueAtMs`) or that it is paused; one auto-pick answered is `decided` with `auto` |
| `timers.press` | Pause, resume, cancel, undo, five more minutes, done or restart, on the timer the person sees: `ifRevision` names what was on screen, and `revision_moved` means it had changed or is gone. A timer that rang is listed under `rings` in `sessions.followList` until it is put away or an hour has passed ([timers](../docs/state/services/gateway/view-timer.md)) |
| `sessions.getWork`, `sessions.addWork`, `sessions.undoWork` | The work of a session that has a worktree of its own: whether there is any to add, bring it onto the branch the session started from, and take back what was added last. The two changes answer an `outcome` with the files in the way. Open edits are never overwritten; the owner's alone ([a chat's work](../docs/state/services/gateway/chat-work.md)) |
| `sessions.getSetup`, `sessions.answerSetup`, `sessions.retrySetup`, `sessions.closeSetup` | Getting a session's own worktree ready: the commands a person has to allow once for each folder that has lock files, how far they are, and trying again after a failure or closing it. The owner's alone, and all but the first only from Nessa's own window ([the rules](../design/features/gateway/worktree-setup.md)) |
| `reviews.retry` | Ask again the questions of one turn that nobody answered in time. Nessa tells the agent; the chat shows no message. Once per turn |
| `turns.remove`, `sessions.reorderTurns`, `reviews.answer`, `reviews.cancel`, `sessions.close` | Pending-work, permission, and lifecycle controls |
| `sessions.setModel` | Select a model on the current agent. An optional `agent` guards against a concurrent switch. The gateway first checks for a saved request, then refuses a stale agent with `selection_changed`. An idle chat with history can continue in a new session when live selection is unavailable or safely declined. The receipt gives the committed mode and effect timing. For both selection methods a settled refusal includes `details.selectionOutcome` set to `notApplied`, even when its diagnostic is `approval_mode_uncertain`. |
| `sessions.setAgent`, `sessions.fork` | Carry a conversation on under another agent and model, or start a new one from a copy of another's turns on the same agent, model, approval preset and environment. Either way the next turn runs in a new session that is given the earlier turns as text, and the view lists the point in `handoffs`, which a transcript draws as a line. A switch requires another agent and is refused while a turn runs or waits. Its receipt includes `approvalMode` exactly when `applied` is true. Retry the same request ID for the saved outcome. See [conversation handoffs](../docs/design/conversation-handoffs.md) |
| `reviews.answer`, `reviews.cancel`, `questions.answer` | Each names the key the review (`review`) or question (`question`) was listed under besides its ids. A key that is not the one waiting under those ids now, as when the ids were used again after a restart, is refused `stale_permission` and answers nothing |
| `reviews.read` | One range, at most 32 KiB as base64, of what a waiting review shows: the UTF-8 JSON of its `SessionPermission`, served from the review's live owner (the agent's pending request or the app review store), never from history. A view lists each waiting review by a small entry alone (its key, who asked, and the start of the tool's name), and never leaves one out for its size: the list has room of its own the rest of the view gives up first. The key is new for every review opened, so a review whose ids are used again is a new entry. The surface reads from 0 to `totalBytes` for each listed key, checks the whole, and offers no answer until it has; a read that fails is tried again while the review is listed. `stale_permission` once the review no longer waits. A review the SDK cannot hold (more options, or a longer label or tool name, than its limits) is declined at once with a `ReviewDeclined` event, never kept unseen When the agent asks to run one plain `git push`, `push` names the remote, the branch and at most 20 commits it would send, with the number left out. It needs `changes.read` as well, is left out whenever that can not be told for certain or the review with it does not fit in the one range asked for, and may differ, with `totalBytes`, when a review is read from the start again. See [what a waiting push would send](../design/features/gateway/push-in-a-review.md) |
| `questions.read` | One range of a waiting question, read the same way as `reviews.read`: the UTF-8 JSON of its `SessionQuestion`, served from the agent's live question, never from history. A view lists each waiting question by a small entry (its key and the start of its message), at most 8, in room of its own beside the reviews', so none is left out for its size. The surface offers no answer until it has read the question whole. `stale_permission` once it no longer waits |
| `turns.stop` | Stop one captured turn: withdraw it if queued, cancel it if active, and do not close the attachment |
| `sessions.getReceipt` | Read one creation, submit, steer, or stop receipt without admitting that command |
| `window.publish` | What a desktop window shows now (`window.change`): its arrangement, side columns, content region, the focused chat's right panel (whether it is drawn, its tabs, and the tab in front), and its panes, kept for this connection only and withdrawn when it closes or when `window` is absent. `windowId` is the window's own across its connections, so a connection it left behind is not read as a second window. A lower `revision` than the one held changes nothing (`applied: false`). The person's agents read it with the `read_window` tool. See [the window an agent shares](../docs/design/agent-window.md) |
| `window.get` | What each desktop window the person has open shows now (`window.read`, then Cedar `workspace.read` on the person's own `Workspace`; for a plugin, `window.read.everywhere` and its person's `Workspace`), the most recently published first: its `windowId`, `revision` and `window`, as `window.publish` said them. Conversations are named by id only. `complete` is false when older windows did not fit one message |
| `window.arrange`, `window.closePane` | Ask a desktop window of the caller's to change what it shows (`window.change`, then Cedar `workspace.control` on the person's own `Workspace`; for a plugin, `window.change.everywhere` and its person's): `arrange` takes one `action` (a side column or the right panel open or closed, a panel tab to the front, the panes or the Agents overview, a conversation opened here, beside, right or below, a pane focused); `closePane` takes the `sessionId` whose pane to close. `windowId` names the window, else the most recently published one. The window carries it out by the rules a click follows and answers `applied` or `unchanged` with the revision that shows it, once the gateway holds that revision, or refuses with its own code (`not_on_screen`, `no_room`, `tab_not_found`, `covered`…). The gateway's own refusals are `window_unavailable`, `window_busy` and `window_not_answering`. Each request and its outcome are recorded in `audit/window-control`. Agents call the same core through `arrange_window`, `show_panel_tab`, `open_thread`, `focus_pane` and `close_pane`. See [the window an agent shares](../docs/design/agent-window.md#changing-the-window) |
| `window.answer` | A desktop window's answer to a `window.asked` event it was sent: the command's `id` and its outcome, with only the outcome's own fields. Not offered to the CLI or MCP: only the window that was asked answers |
| `localPages.request`, `localPages.read` | Ask a page that runs on the gateway's computer, for a device that can't reach it (`terminals.manage`, then the same check as opening a terminal in the project): one HTTP request to a port on 127.0.0.1 or ::1, never to a port the gateway listens on, and no redirect followed. An answer longer than one message names an `answerId`; `localPages.read` gives the rest in parts, to the connection that asked. At most 4 MiB, then `truncated`. A stream of events or a WebSocket is not carried. Not offered to the CLI or MCP: they run where they can ask themselves |
| `services.list`, `services.start`, `services.stop`, `services.remove`, `services.getLog` | The servers that a chat's agent started through Nessa (`terminals.manage`, then the same check as opening a terminal in the chat's project). `start` starts again one that is over, and never a new one. `getLog` answers the end of the log of its last run, without colours, at most 28 KiB, with `cut` when there was more. The list is read again when the `at` of the chat's `services` companion changes. Not offered to the CLI or MCP |
| `services.listFound` | Look once for programs that listen on a port and work in the chat's folder or below it, and that Nessa did not start (`terminals.manage`, then the same check as opening a terminal in the chat's project). Each port once with the program's name, the folder below, and `onLocalhost`; at most 32, with `hasMore`. No connection is made to one, and no command line is told. A look that gives no answer is refused `services_not_looked_for`. Where Nessa can't look, such as Windows, it is `not_supported`. Not offered to the CLI or MCP. See [the plan](../design/features/gateway/found-servers.md) |
| `apiRequests.list`, `apiRequests.get` | The HTTP requests in the `.http` files of a chat's project (`terminals.manage`, then the same check as opening a terminal in the chat's project) |
| `databases.list`, `databases.listTables`, `databases.listRows` | The databases of a chat's project on this computer, only for reading (`terminals.manage`, then the same check as opening a terminal in the chat's project). `list` finds them in the project's `.env` files and SQLite files, and never gives a user or password. Every later call says which database it means, and is refused when the project names another one there by now. `listRows` takes a table with filters and an order, or one SQL query, and answers at most 200 rows and 48 KiB. Each question is a program of its own, at most 15 seconds, and a newer one of the same `viewId` ends the older. Not offered to the CLI or MCP |
| `window.publishBrowserPages`, `browserPages.list` | What the desktop's browser has open and visited last. A desktop window tells it (`window.change`): the open tabs of every project and the newest visits, replacing what the same window told before; private tabs are never told, and all of it goes with the connection. `list` (`projects.read`, then the project's own read check) gives one project's open tabs, then the visits, which are one history for all projects: at most 200, and `complete` says whether pages were left out. Neither is offered to the CLI, MCP or plugins |
| `projects.create`, `projects.list` | The person's channels (`projects.change` and `projects.read`; a paired session is refused): make one with a name, the agent, model and approval preset a new conversation in it starts with, optional notes and attached files and folders, and an optional existing folder its agents work in, or list them (notes and resources are told to agents, never listed). `projects.create` is the one method that takes a folder path; with none the gateway makes `<data>/channels/<id>`. `sessions.create` names a `projectId`, never a folder. Bounds are `x-channelRules`. Refusals are a `ProjectErrorCode`. See [channels](../docs/design/channels.md) |
| `owners.set` | Give a stored channel, with every conversation in it, or a conversation in no channel, to another owner: the caller or a group they are in (`organization.change`). The caller must be in the owner it leaves and the one it goes to, both asked of the access policy Model usage stays with the owner the egress recorded each request under. Giving to a group, here or by `projects.create` with a group `owner`, holds the registry's admission so no membership change, disable or group delete lands in between. A repeat finishes a transfer that was cut short. Refusals are a `ProjectErrorCode`. See [GroupAccess](../docs/state/services/auth/auth-group-access.md) |
| `owners.list`, `owners.listPeople` | Who the caller may give work to and who reaches it (`organization.read`): `owners.list` lists the caller, then every group they reach (deepest first, the root last), each with a name and how many people reach work it owns, at one group registry revision; `owners.listPeople` lists those people for one listed owner, the caller first, and refuses any other owner `not_allowed`. Both read the same closure the access policy reads, so a surface offers exactly what `projects.create` and `owners.set` admit. `Channel.owner` says who owns each channel. See [GroupAccess](../docs/state/services/auth/auth-group-access.md) |
| `credentials.issue`, `credentials.list`, `credentials.revoke` | Credential administration (`organization.manage`) |
| `pairings.create`, `pairings.list`, `pairings.get`, `pairings.approve`, `pairings.deny`, `pairings.cancel` | Owner side of native device pairing (`machines.manage`, then Auth's exact consent check): a one-time code, the unfinished enrollments, one enrollment, and approval of the exact claimed key, denial or cancellation. `not_supported` unless `config.json` names a native listen address. Refusals are a `PairingErrorCode` or the session's own codes. See [device pairing](../docs/design/auth/device-pairing.md#owner-routes-and-mounting-slice-2a) |
| `pairings.setLinking` | Turn native linking on or off (`machines.manage`), answered whether it is on or not: the gateway saves `native` in `config.json` (on keeps an existing listen address or names `0.0.0.0:47650`, replacing Settings' old `127.0.0.1:47650`, and the listener is announced on the local network as `_nessa-link._tcp`; off writes `"enabled": false`) and starts linking in the running gateway when it is turned on with the settings the gateway prepared; any other change that the running gateway does not match drains it and starts it again in the same process. `applies` says `unchanged`, `started` or `restarting`; a stop signal before or during that restart wins, and the gateway stays stopped. Each change is audited. `pairing_address_in_use` when the address cannot be bound, and `busy` while another change or a restart is under way; nothing is saved then. Unix only: elsewhere `unavailable`. See [device pairing](../docs/design/auth/device-pairing.md#owner-routes-and-mounting-slice-2a) |
| `pairings.setTunnel`, `pairings.getTunnel` | The web tunnel (`machines.manage`): turn it on or off, quick or named, with a named tunnel's hostname and token, saved in `config.json` `native.tunnel` and the token in a private file beside the gateway's state; applied by restarting in place, and audited. `pairings.getTunnel` reads the saved setting (whether a token is saved, never the token) and the running tunnel's status and address. `pairing_linking_off` while linking is off, `pairing_tunnel_incomplete` for a named tunnel missing its hostname or token. See [reaching the gateway through a tunnel](../docs/design/auth/tunnel.md) |
| `pairings.getAccountDevices`, `pairings.setAccountDevices` | Whether a device signed in to this computer's Nessa Cloud account waits for an owner to allow it, `ask`, or is allowed by itself, `always` (`machines.manage`). Saved in `config.json` `native.accountDevices`, followed at once and audited. An allowed device goes through the same approval as a pressed Allow, in the name of the owner whose connection is open. `pairing_linking_off` when linking was never turned on |
| `phoneAlerts.set`, `phoneAlerts.remove` | Which alerts the calling phone wants, and the token Apple gave it (`sessions.read`; a caller that is not a paired device is refused `device_not_paired`). Setting replaces what it asked for before, the same values again change nothing, and all of it goes when the phone's credential is revoked. The gateway only keeps this and sends nothing. See [the alerts a phone asks for](../design/features/gateway/phone-alerts.md) |
| `github.getStatus`, `github.connect`, `github.cancelConnect`, `github.disconnect` | The gateway's one GitHub sign-in, through the Nessa GitHub App's device flow (`issues.manage`; params `{}`): each answers a `GithubConnection` — `signed_out` (with `last`, why the last try ended), `connecting` (the `code` to enter at its `verificationUri`) or `connected` (the `account`), and the `installUrl` where the person picks the app's repositories. The gateway polls GitHub itself; a surface reads `github.getStatus` again while a code waits. Agents opened while signed in are started with `GH_TOKEN` and a git credential helper for `https://github.com`. Disconnect forgets the token here; revoking it is done on GitHub. Each step is audited. `not_supported` when the gateway has no agents or no app. Refusals are a `GithubErrorCode` or the session's own codes. See [GitHub connect](../docs/design/github-connect.md) |
| `projectFiles.list`, `projectFiles.search`, `projectFiles.read`, `projectFiles.getBranch`, `projects.listBranches` | A project's folder to look at (`projects.read`): one folder a page at a time with its changes marked, a search by name and text, a file in ranges of at most 32 KiB, the branch with its GitHub repository, and the local branches. Nothing here writes. A path that leaves the folder, also through a link, is not found. Refusals are a `ProjectFileErrorCode`. Rules SESSAREA-100 to 106 in [the sessions area](../design/features/gateway/sessions-area.md) |
| `github.getPull`, `github.findPull`, `github.listPullFiles`, `github.mergePull`, `github.createIssue` | One pull request to read and decide on, and a new issue, with the person's GitHub sign-in (`issues.manage`). `github.findPull` answers the pull request of a branch in its own repository: the open one, else the one changed last, else none. A merge names the `head` that was read and is refused with `github_head_moved` once the branch ends elsewhere; asking again after a lost answer is safe. `github.mergePull` is offered to no agent, command line or MCP call. Rules WORKAREA-046 to 049 in [the work area](../design/features/gateway/work-area.md) |
| `plugins.createStarter`, `plugins.review`, `plugins.install`, `plugins.list`, `plugins.getPackage`, `plugins.uninstall` | The owner's installed static apps (`plugins.manage`): make the starter package for a new app, verify a package and say what it holds (`PluginReview`, with `digest`, the SHA-256 of the exact manifest bytes, which pin every file), install a package only when its `digest` is the `reviewedDigest` the owner approved (`plugin_review_stale` otherwise, and nothing is kept; a retry of the same bytes answers the same app), list the installed apps, read one back verified to render it, or remove one. A package holds at most 2 MiB of decoded bytes and 8 files. Up to 44 KiB it travels inline; a larger package or page goes as a transfer (`plugins.beginTransfer`, `plugins.writeTransfer` in 32 KiB parts, checked against its size and SHA-256), named by `transfer` or `pageTransfer`, and a larger answer comes back as one, read with `plugins.readTransfer` (docs/state/services/gateway/app-package-transfer.md). Each install and uninstall is audited in `conversations/audit/apps` before and after the change. `plugins.install` and `plugins.uninstall` are not offered to the CLI or MCP: the owner installs from Settings behind a native confirmation. Refusals are an `PluginErrorCode` or the session's own codes |
| `plugins.issueCredential`, `plugins.revokeCredentials` | The owner's installed apps' own credentials (`plugins.manage`). Issue answers, once, a bearer credential for one installed app that holds exactly the rights its package requests (`PluginReview.requestedCapabilities`, approved at install), after revoking any it held before, and with a `digest` only while that version is the one installed (`plugin_review_stale` otherwise); revoke ends every one an app holds. `plugins.uninstall` revokes them first. An app signs in with `connection.authenticate` on the same `/connection` socket and is served only the methods its rights name (`right` in `product/manifest.json`, [rights by group](../design/features/gateway/plugin-rights.md)); every other method is `not_allowed`, and each request rechecks the credential, so a revoked app is closed at its next request. Neither is offered to the CLI or MCP |
| `plugins.beginTransfer`, `plugins.writeTransfer`, `plugins.readTransfer` | Bytes too large for one frame, held by the gateway for the socket connection that sent or was answered them (`plugins.manage`; `plugins.readTransfer` is `plugins.read`, since only the connection that was answered a transfer holds it, and `issues.openSlot` answers a large page as one): at most 8 at once across the gateway and 4 per connection (`plugin_transfer_limit_reached`), each used once (the method that names it, or the read of its last range, ends it) and otherwise ending 10 minutes after it was last touched, when its connection closes, or at a restart. A part out of order or a whole that is not the size and digest begun ends the transfer (`plugin_transfer_mismatch`); an id this connection does not hold is `plugin_transfer_not_found`. Not offered to the CLI or MCP |
| `plugins.stopSessions` | Stops every running conversation one installed app started (`plugins.manage`). Each ends stopped, as when Stop is pressed in it; the app keeps its credential. `plugins.revokeCredentials` stops them too, and `plugins.uninstall` deletes them. `plugins.list` answers how many conversations each app keeps and how many are running. An app's own session is answered `plugin_limit_reached` past 10000 kept or 32 running (Cedar `app_use.limits`). Not offered to the CLI or MCP |
| `voice.getStatus`, `voice.setKey`, `voice.deleteKey`, `voice.startCall` | Voice chat from a conversation's composer (`docs/design/voice-chat.md`). The first three (`voice.manage`) read, save (`{key}`) or forget the person's OpenAI key, kept only in the gateway's vault and answering `VoiceStatus` (`keySaved`, `model`); never logged, audited or returned. `voice.startCall` (`voice.change`, `{sessionId, windowTools?}`; `windowTools: true` says the caller carries out `end_call`, `open_browser_tab` and `open_place`, which the voice is told about only then) mints a `VoiceCall`: the `transport` to connect with (`webrtc`, or `scripted` for a fake provider), its `callUrl`, a client secret that expires within a minute (`expiresAt`), and the `model`. Each save, forget and call is audited first. `voice.startCall` also admits the caller to that one conversation: `session_not_found` for one that is missing or not theirs, `not_supported` on a gateway that keeps none. Refusals are a `VoiceErrorCode` (`not_supported`, `voice_key_missing`, `voice_key_rejected`, `voice_unreachable`, `unavailable`, `audit_unavailable`, `vault_locked`), those two, or the session's own codes |
| `workflows.followList`, `workflowRuns.followList`, `workflowRuns.followView` | Follow the caller's workflows, the runs of one, or one run, until `follows.stop`. Each change is what `workflows.list`, `workflowRuns.list` or `workflowRuns.get` would return now, told whole when it differs. A workflow or run that is gone ends the follow with `workflow_not_found` or `workflow_run_not_found` |
| `workflows.list`, `workflows.get`, `workflows.save`, `workflows.delete`, `workflows.runScript`, `workflowRuns.list`, `workflowRuns.get`, `workflowRuns.getStep`, `workflowRuns.start`, `workflowRuns.answer`, `workflowRuns.stop`, `workflowRuns.retry` | The person's own workflows and their runs. A workflow is steps and links; a save names the revision it changes and answers what is still missing, and one with something missing starts no run (`workflow_unfinished`). `workflows.runScript` runs one script on given values, as a step would, and keeps nothing. A look at a run gives each step's standing, the first 240 characters of what it gave, and the chat of an agent's step; `workflowRuns.getStep` answers all of it. See [workflows](../design/features/gateway/workflows.md) |
| `awayKeys.list`, `awayKeys.set`, `awayKeys.delete`, `awayKeys.lend` | The keys that agents run on when Nessa makes a machine for a thread (`machines.manage`). Save keeps a key in the vault, in place of the one before, and list says only whether one is saved. `awayKeys.lend` is what one Nessa asks of the Nessa on such a machine before each message: the key is kept in memory there. Every other gateway answers `not_supported`. No plugin may call them. Refusals are an `AwayKeyErrorCode` or the session's own codes. See [the rules](../design/features/agents/thread-keys.md) |
| `secrets.list`, `secrets.set`, `secrets.lend`, `secrets.replace`, `secrets.revoke`, `secrets.delete` | API keys and other secrets kept under a name (`account.manage`). Set keeps a key in memory for a day at most, or in the vault, and gives it to one session; the same name with another key is refused. Lend gives a kept key to another session, and revoke takes it back from one. Replace puts another value under the name and leaves the rest. List says which ones a session may use when it is given one (`inSession`). An answer holds a key's name, whose it is and its last four letters, never the key. A session's agent uses one through the `nessa-secrets` tools. Refusals are a `SecretErrorCode`. See [the rules](../design/features/gateway/named-secrets.md) and [the keys of a chat](../design/features/gateway/chat-secrets.md) |
| `computeAccounts.list`, `computeAccounts.connect`, `computeAccounts.disconnect`, `computeOffers.list`, `computePrices.list`, `computeGroups.list`, `computeGroups.get`, `computeGroups.start`, `computeGroups.stop`, `computeGroups.listAddresses`, `computeGroups.runScript`, `computeJobs.start`, `computeJobs.get`, `computeJobs.stop` | Machines rented from Boat, Modal and Lambda on the person's own accounts (`machines.manage`). Boat is signed in under cloud boxes. `computePrices.list` is the public price list and the day it was checked. Connect checks a key with the provider and keeps it only in the vault. A group is started whole with a time limit, or not at all; a command is short and waited for, a job is long and read by name. Asking the same start or job again answers the same one. A plugin may call all but `computeAccounts.connect` and `computeAccounts.disconnect` with the `compute` rights. Refusals are a `ComputeErrorCode`, with the reason in the message, or the session's own codes. See [the rules](../design/features/gateway/compute.md) |
| `worktrees.getSettings`, `worktrees.setSettings` | Whether a new worktree shares the files it has in common with the project's folder, and whether old worktrees that no chat has are cleared up (`machines.manage`). Both are on until they are turned off. See the rules of [sharing](../design/features/gateway/share-disk-space.md) and [clearing up](../design/features/gateway/worktree-clear-up.md) |
| `worktrees.listSetups`, `worktrees.setSetup` | The folders a person answered for, with the commands that get their worktrees ready (`machines.manage`). See [the rules](../design/features/gateway/worktree-setup.md) |
| `worktrees.list`, `worktrees.getContents`, `worktrees.remove`, `worktrees.restore` | The worktrees made for chats: which there are, what one takes and why it stays, and removing one no chat has or bringing it back (`machines.manage`, the last two only from Nessa's own window). See [the rules](../design/features/gateway/worktree-list.md) |
| `peerGateways.add`, `peerGateways.list`, `peerGateways.setRelay`, `peerGateways.setCopied`, `peerGateways.remove` | This gateway as a peer of another (`machines.manage`): enroll, with its own native key, into another gateway's peer invitation at an IP address and port, optionally keeping a relay to read it through when that address does not answer; list the peers it keeps; set or clear a peer's relay; choose which granted conversations to replicate and how many bytes of that local replica to keep (`peerGateways.setCopied`, default none, not sent to the peer); forget one locally (the other gateway's owner revokes its credential there). `not_supported` unless `config.json` names a native listen address. Refusals are a `PeerErrorCode` or the session's own codes. See [peer gateways](../docs/design/auth/peer-gateways.md#the-dialing-side) |
| `mcpServers.list`, `mcpServers.save`, `mcpServers.delete`, `mcpServers.check` | The gateway's configured MCP servers (`plugins.manage`, refused `not_allowed` before params are read): list them with variable names only, save one (`kind: "stdio"`, `env` values, `null` keeping a stored one, `value` required) or remove one, naming the listed `revision`; or inspect a saved one — started once outside any conversation, its tools listed with their hints and each MCP App's CSP and permissions, then stopped — within `x-mcpServerInspect` (`MCP_SERVER_INSPECT_*` in Rust, `mcpServerInspect` in TypeScript). Each change rewrites the whole of `config.json` under its lock, is audited, and reaches the next conversation; each inspection is audited. `not_supported` where the gateway holds no live MCP server set. Refusals are an `McpServersErrorCode`. See [MCP connections](../docs/design/mcp-connections.md#managing-the-stored-servers) |
| `artifacts.read` | One range, at most 32 KiB as base64, of a file a conversation holds: an artifact its agent published or an image uploaded into it, named exactly as the view names it (`artifacts.read`, so a paired device can read what it was shared). The surface assembles the ranges and checks the size and digest itself; `attachment_not_found` once the conversation no longer holds it, and `busy` while the gateway's few read slots are taken (ask the same range again) |
| `artifacts.createBlank`, `artifacts.rename`, `artifacts.move`, `artifacts.delete`, `artifacts.linkSession`, `artifacts.unlinkSession`, `artifacts.listSessions`, `artifacts.follow`, `folder.*` | Artifacts and folders named by their own ids, with or without a chat (`artifacts.change` to change, `sessions.get` to list and follow; a paired session is refused `not_allowed`) |
| `doc.*` | Edit a Markdown artifact live with others: join, send Yjs updates and presence, make a version, leave (`docs.read`, and `docs.change` for `docs.change` and `docs.saveVersion`; a paired session is refused `not_allowed`) |
| `page.*` | The signed-in Nessa Cloud account's published apps and docs, asked by an admin: read (`pages.read`), publish, restore and take down (`pages.publish`), and choose who can open them (`pages.share`) |
| `cloud.getUsage` | What the signed-in Nessa Cloud account uses and may use of its plan, asked from Nessa Cloud each time, for an admin who holds `cloud.manage`. `account` names whose numbers they are. Refusals are a `CloudUsageErrorCode` or the session's own codes. See [the rules](../design/features/gateway/nessa-cloud-usage.md) |
| `copies.*`, `cloudDevices.*` | Library copies in Nessa Cloud (`copies.read`, `copies.change`) and the devices signed in to the account (`cloudDevices.read`, `cloudDevices.change`), all for an admin |
| `attachments.beginUpload` | Single-use ticket to upload one file into a conversation (`artifacts.change`). The bytes travel on `PUT /attachments`, never in a socket message; its answer is the reference a message uses |

Frames use `req`, `res`, and `event`. A transport `id` correlates a response with
its request. On the authenticated socket, a request the gateway cannot decode
is answered when the first row holds:

| What the frame holds | What the gateway does |
| --- | --- |
| The envelope parser reads one JSON object, no decoded envelope name appears twice, `type` is `req`, and `id` is one Unicode string of 1 to 256 bytes | `invalid_request` on that `id`. A string or an envelope name that is not Unicode, such as a lone surrogate, does not hide that id and is not a second name. A repeated name inside a nested value still leaves that id |
| A decoded envelope name appears twice, `id` missing, not a string, or a string that is not Unicode, `id` empty or longer than 256 bytes, `type` not `req`, the text not one JSON object, or deeper than 127 containers | no reply; the caller's own timeout settles it |

The handshake is not this table. A text frame that does not decode, and is read
while the deadline still has time, is answered `not_signed_in` on an empty id,
and the socket closes `authentication_failed` (4001).

Mutations separately carry a stable `requestId` for explicit retries.
Credential and session `expiresAt` may be null; issuance defaults to no expiry.
Authentication challenges advertise a Unix-second deadline rounded up from
millisecond wall time. A single monotonic timeout covers challenge delivery and
authentication; expiry closes with retryable `handshake_timeout` (4006). Typed close reasons distinguish
terminal authority failures from retryable transport or dependency failures.

A conversation command can open or restore an agent, which the gateway spends a
real budget on before it can answer at all.
[defaults/agent-startup-budgets.json](defaults/agent-startup-budgets.json) is
the one table for that: the gateway compiles it into what it spends, and the
client into how long it waits. A client that gave up first deleted its request
and dropped the typed answer when it arrived, so the caller learned nothing
about a failure the gateway had described exactly.

A conversation command the gateway dispatched and refused answers with a
`SessionErrorCode`. The typed code is the contract; the message text is not.
Access and routing failures are answered by the session before a conversation
command is dispatched and carry their own codes, so this is not every code a
conversation request can receive. `agent_startup_deadline` means the agent was
still starting when its budget expired, so nothing reached the provider and the
same command, with the same `requestId`, is safe to repeat. `agent_not_configured` and `invalid_request`
reject the command until their cause is addressed.

Every refusal also says `applied`: `no` when nothing happened, so the call can be
made again, and `unknown` when it may have happened, so the caller reads the state
first or repeats with the same `requestId`. The rules are CONTRACT-019 and
CONTRACT-020 in
[method-contract.md](../design/features/gateway/method-contract.md).

## An MCP App's calls

An MCP App (ADR 344) reaches its own server through two methods, and its
host releases it through a third. Each names
its conversation, the app — the tool call whose UI it is (`McpAppReference`:
`turnId`, `toolId`) — and the server. Their shapes are
`McpAppsCallToolParams` / `McpAppsCallToolResult` and `McpAppsGetResourceParams` /
`McpAppsGetResourceResult` in [product/v1.json](product/v1.json).

- **`mcpApps.callTool`** calls a tool the conversation's own session last listed
  with `visibility` including `app`. `argumentsJson` is at most 32 KiB, and
  is sent as parsed: re-encoded, a duplicate key's last value kept.
  `resultJson` is the server's `CallToolResult`, re-encoded, at most 56 KiB
  measured as the JSON string the response carries it in.
  `isError: true` is a result, not a refusal.
- **Destructive tools** wait for approval first. A tool is destructive when
  `readOnlyHint` is not true and `destructiveHint` is not false, so a tool with
  no annotations waits. The approval is a review in the conversation's
  `permissions`, with `origin: {kind: "mcpApp", server, tool}`, whatever the
  approval mode. It shows the arguments as they will be sent. It is answered
  with `reviews.answer` or `reviews.cancel`. A conversation's open
  app reviews take at most 16 000 bytes of its view together, 16 at most: a
  review past that alone is refused `mcp_request_too_large`, and one that
  does not fit beside those open is refused `busy`.
  Allowed, the call is made only if the tool is still listed as it was.
- **A waiting call stays pending** until the person answers, or the review
  expires (`reviewDeadlineMs` in `x-mcpAppCallTiming`; `mcp_approval_expired`), or it is
  withdrawn (`mcp_cancelled`). It is withdrawn when the request is cancelled —
  its socket closes — the app is torn down (`mcpApps.release`), or the
  conversation ends. A client that stops waiting withdraws nothing: the
  review stays open, and the call is still made if the person allows it.
- **How long a call can take is published once**, as `x-mcpAppCallTiming`.
  The schema holds its values, and the generator's description of it
  (`mcpAppCallTiming` in `scripts/generate-product-protocol.mjs`, emitted
  into the generated TypeScript) is the one statement of what each covers,
  what a client waits, and what no published deadline covers; nothing here
  repeats either. A server that does not answer a call within
  `callTimeoutMs` is `mcp_timed_out`. The gateway, the SDK's caller and the
  client read the generated values
  (`MCP_APP_REVIEW_DEADLINE_MS`, `MCP_APP_CALL_TIMEOUT_MS` and
  `MCP_APP_READ_TIMEOUT_MS` in Rust, `mcpAppCallTiming` in TypeScript); no
  layer writes its own.
- **`mcpApps.getResource`** reads a resource of the app's server once and holds
  exactly those bytes. Its answer says what they are (`mediaType`, `size`,
  `sha256`, the app's `csp`, `permissions`, `domain`, `prefersBorder`) and
  gives a `ticket`. The bytes never travel on the socket. A resource whose
  URI, `csp` and `domain` take more than 48 KiB encoded is refused
  `mcp_result_too_large`: no answer could carry them.
- **App calls have a lane of their own**, 4 at once per socket, at most 3 of
  those from one mount, and 32 running at once on the gateway, each counted
  until it ends rather than until its socket goes. Past any of those they
  are refused `busy`, so one app's waiting reviews cannot
  take the lane, and held calls never stop `sessions.get` or
  `reviews.answer`.
- **`mcpApps.sendMessage`** (MCP Apps `ui/message`, #390) puts the app's text
  into its conversation as the person's turn, written by the app: the
  transcript says so (`SessionMessage.app`, `SessionPending.app`),
  and the agent is given it as the person's. Every message waits on its own
  review in `permissions`, as a destructive tool's call does; the review says
  what it asks, `ask: "message"` (a tool's, and every review the agent asks
  for, `ask: "tool"`), so a surface words it without reading its title.
  Text is at most what `sessions.send` takes, and not empty; outside the
  schema's bounds it is `invalid_request`, refused before anything is
  recorded. Blank text, whitespace only, is within them, and is
  `invalid_request` on record, the conversation's refusal. It is shown whole
  in its review, which must fit the 16 000 bytes an app's review may take of
  the view: text heavy in quotes or control characters can be past that
  while within the schema's bound, and is refused `mcp_request_too_large`
  with no review opened. While a turn runs or input waits it is refused
  `turn_running`: an app's message is never queued behind the person's. Any
  other refusal of the message is its own conversation code. Its turn is
  derived from the conversation, the mount and `requestId`: the same request
  again is the same turn, which the agent settles without anyone being asked
  again; sent again while the first is still in review or being sent, it is
  refused `busy`.
- **`mcpApps.setModelContext`** (MCP Apps `ui/update-model-context`) holds
  what a mount gives the model, in place of what it gave; an update with
  neither part, or only an empty text, clears it. The next message admitted
  into the conversation while nothing runs and no input waits — the
  person's or an app's — takes every context held and carries them ahead of
  its text: taken as it is read, they are no longer held. If that message is
  then refused, they are lost, each on record as dropped `not_sent`; if its
  turn fails, they are lost. Either way the app may give them again. A
  message queued behind a running turn, or steered into one, carries none
  and leaves them held. A conversation's updates are taken one at a time, each on record
  before it is held; the structured content is held exactly as given. They
  are not part of the transcript. A release of the mount, or the end of the
  opening, drops a context still held unsent; one a message took goes with
  that message. The schema states its bounds
  (`McpAppsSetModelContextParams`): a part past its own is `invalid_request`,
  refused before anything is recorded, as every schema bound of both
  methods is; both parts together past what one context holds are
  `mcp_request_too_large`.
- **`mcpApps.release`** says the host tore one mount of an app down. Each app
  reference carries the host's own `instanceId` for its mount, since one tool
  call can be mounted more than once. The release withdraws that mount's
  open reviews (their calls answer `mcp_cancelled`), releases its resource
  tickets, drops its context unsent, and is idempotent. Nothing is admitted, opened or issued
  for that mount again — across a close and a reopening, and when the
  release came before the conversation was open: its later calls answer
  `mcp_cancelled`. An `mcpApps.callTool` already handed to the session is not
  stopped: it may still reach the server, and answers with its own outcome. It travels on the
  control lane, never the app lane, so held calls can never stop an app
  being released.
- **What a refusal tells the host.** Nothing reached the server for
  `mcp_app_unknown`, `mcp_server_mismatch`, `mcp_tool_not_for_app`,
  `mcp_request_too_large`, `mcp_approval_denied`, `mcp_approval_expired`,
  `mcp_cancelled` or `invalid_request`; an
  `mcp_app_unknown` for a resource that is not an app's HTML, or an
  `mcp_cancelled` for one whose mount or conversation ended while it was
  read, was read, which changes nothing. The server may have been asked for
  `mcp_server_unavailable`, `mcp_timed_out`, `mcp_remote_error` (its JSON-RPC
  error in `McpRemoteErrorDetails`, or no details for an answer that is no
  MCP answer, or a code past what a JSON number keeps) or
  `mcp_result_too_large`. `busy` may come either side:
  a lane, slot or review that was full, or a busy session, asked nothing; a
  resource read that found no room, or no ticket, to hold its bytes was read;
  and a call whose task failed may have been sent.
  `audit_unavailable` says a step could not be
  recorded and was not taken — except the last: a call already made whose
  answer could not be recorded is answered `audit_unavailable` too, its
  answer withheld.

`GET /mcp-resources`, on the gateway's HTTP listener, serves a held resource,
as `PUT /attachments` takes an upload:
- **Redeeming.** The ticket goes in the `x-nessa-resource-ticket` header,
  never in the URL, and is the whole authority: 256 random bits, single use,
  valid for at most `expiresInMs` from its issue, bound to its conversation and app, and issued only after
  the socket's policy and audit. The route authenticates nobody else, and has
  the same origin checks and CORS as `/attachments`.
- **Refusals.** An unknown, used, expired or wrong-credential ticket gets the
  same `404` with no body.
- **Unrecorded.** A redemption is audited before anything is served. When
  that record cannot be written the answer is `503` with no body: the ticket
  is spent and nothing is served. Read the resource again for a new one.
- **The response.** `Content-Type: text/html;profile=mcp-app`,
  `X-Content-Type-Options: nosniff`, `Cache-Control: no-store` and
  `Content-Disposition: attachment`.
- **The host's job.** It fetches the bytes, checks their SHA-256 against
  `sha256` before rendering, and hands them to its sandbox; the frame never
  sees the ticket.

## Calling a method from the CLI or MCP

`nessa call <method> --params '<json>'` and `nessa mcp` expose one list, generated
from [product/manifest.json](product/manifest.json) minus
[product/surface-exclusions.json](product/surface-exclusions.json). Each entry's
params are the method's definition in [product/v1.json](product/v1.json). A call
opens the same `/connection` socket the app uses and sends the method. The gateway's
Cedar check is the permission decision, for the credential that signed in.

`nessa call` reads `auth/surfaces/nessa-cli.token` unless `--credential-file`
names another. `nessa mcp` reads `auth/surfaces/nessa-mcp.token`. Provisioning
that surface without `--grants` gives it every permission of a person's own reading
and work. A method outside those grants is refused with the gateway's
code. The handler's JSON is the successful output. A refusal is
`{"ok":false,"code":"..."}` on stdout for `call`, and the same JSON as the MCP
tool text. Diagnostics stay on stderr.

`pnpm protocol:check` fails when a manifest method is neither in that generated
list nor excluded with a written reason. The exclusions are the handshake, upload
byte pieces, and the follows whose changes a single call would drop.

Credential lifecycle RPC errors distinguish `credential_conflict`,
`credential_capacity`, and `credential_not_found` from
`credential_store_unavailable`. The first three reject the command; they do not
signal a transient connection failure. Empty issuance grants are invalid.

See the [authentication decision](../docs/adr/done/0010-local-authentication.md),
[local setup guide](../docs/guides/local-auth.md), and
[SDK guide](../packages/nessa-client/README.md).
