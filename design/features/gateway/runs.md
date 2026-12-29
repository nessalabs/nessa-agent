# Feature: Every piece of work has a run

## User intent

Saurav, 2026-12-22: a private link once failed to load and nobody could make it
happen again, so critical problems need proper records on the person's computer
and in Nessa's cloud. One emitter, with adapters: storage is the first, PostHog
or another may follow. Every run has a context, and the events of our own domain
say what happened, so a problem is easy to look up by its id.

## How it works

A run is one piece of work with a random id: a request to the gateway, or a pass
of background work. Code raises facts in it (`page.changed`). A failure is told
with the steps the run went through before.

```mermaid
stateDiagram-v2
    [*] --> Running: a request arrives, or work begins
    Running --> Running: fact raised (told, and a step of the trail)
    Running --> Running: call to our cloud (a step, carries the run's id)
    Running --> Failed: call failed, error line, panic, or an outage as the answer
    Failed --> Failed: another failure, told with what came before it
    Running --> [*]
    Failed --> [*]
```

```mermaid
sequenceDiagram
    participant W as Window
    participant G as Gateway
    participant L as logs/runs.log
    participant P as nessa.page
    Note over W: run 7K2MQ4RT9XWB
    W->>G: pages.publish, with that id
    G->>L: page.change_requested
    G->>P: POST pages, x-request-id 7K2MQ4RT9XWB
    P-->>G: 503 (kept there under the same id)
    G->>L: failed: nessa-pages, POST /pages, 503, what came before
    G-->>W: publish_unconfirmed
```

| Part | Where |
| --- | --- |
| Run, fact, failure, the trail, the dispatcher | `crates/nessa-telemetry` |
| Storage, the first adapter: `runs.log` beside `gateway.log` | `RunLog` in that crate |
| A call to our cloud | `send_to(service, request)` in that crate |
| The window makes the id of each request it sends, so an error it gets has the run's id (`NessaRpcError.runId`) | `packages/nessa-client/src/protocol/run-id.ts` |
| A request's run, over the socket or by HTTP (an upload, the pages of a sign-in), and an outage as its answer | `crates/nessa-gateway/src/product/request_runs.rs` |
| The run of whoever asked an agent for something | `crates/nessa-conversation/src/application/callers_run.rs` |
| Error lines and panics | `crates/nessa-gateway-host/src/core/logging.rs` |
| Which adapters run | `crates/nessa-server/src/composition/telemetry.rs` |

Nessa's cloud has the same thing with the same ids
([run events](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/design/features/events/run-events.md)).

**To raise a fact:** `Run::here().raise(Fact::new("page.changed").id("page", id))`,
after it is true and after its audit record is written. The run is found by
itself. `tokio::spawn` starts without one: use `nessa_telemetry::spawn(work)` for
work that serves a request, and `nessa_telemetry::blocking(work)` instead of
`spawn_blocking`. Work that Nessa does by itself for as long as it runs gets a name:
`tokio::spawn(nessa_telemetry::background("copies", work))`. Each fact and each
failure of it then has a run of its own with that name. A job of the leader's
scheduler has the name it was started with. A loop whose rounds are known begins a
run for each round, `Run::of_work("page_keys")`.

Whoever begins runs is given a `Runs` by the composition: the requests in
`ProductRouteState::with_runs`, the agent tools in `Relay::with_runs`. An error
line, a panic and work without a run can be handed nothing. They use the one the
process was given, as `tracing` does for the lines themselves.

`nessa-sdk` knows nothing of runs. It has a port for what a host attached to its
caller, `nessa_agent_ports::host_context`, and takes it along where it starts a task
for that caller: an agent's start and end, another model, a new order of the queue.
`callers_run.rs` in `nessa-conversation` answers it with the run. The task that
works through an agent's queue takes nobody's, because it serves every sender.

**To add an adapter:** implement `Sink` and add it in `composition/telemetry.rs`.
One that sends anything off this computer is off until the person's
configuration turns it on.

An audit record is something else. It must not be lost and can stop what it
records. A fact may be lost and never stops anything.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| DEVRUN-001 | A failure names its run, what started it, the part, the step, the problem and the latest 30 steps before it. An answer that refuses is no failure. An answer that is an outage is one, told once, also to a read of records and when a full lane gives it. | `spec_devrun_001_*` |
| DEVRUN-002 | Work belongs to the run it was given, and to no other. Work without one gets its own. A request that names its run by a well-formed id keeps that id. | `spec_devrun_002_*`; `scheduling::host_context` in `nessa-agent-engine`; `pnpm architecture` refuses `spawn_blocking` (`blocking-runs.mjs`) |
| DEVRUN-003 | Every call to our cloud carries the run's id as `x-request-id`. A service that isn't reached, is too slow, breaks off or answers 500 or above is a failure of the run. So is a call its caller stopped waiting for after two seconds or more. A call fails once at most. | `spec_devrun_003_*` |
| DEVRUN-004 | No document or message text, key, password, code, sign-in or link is in a record. A word is written in the program. An id is told only when it looks like one and is shorter than a key. In a path only plain words are told. An error line tells its place in the program, not its words. | `spec_devrun_004_*` |
| DEVRUN-005 | The records are one private file and the one before it, 4 MiB each. The newest lines are there and whole after any order of short and long lines, restarts and lines cut off. | `spec_devrun_005_*`, every order of 6 steps |
| DEVRUN-006 | In ten minutes, 20 failures alike are kept when somebody waited, and one when nobody did. Those left out are counted in the next, unless more than 128 different failures repeat in those ten minutes. | `spec_devrun_006_*`, every order of 9 steps |
| DEVRUN-007 | Nothing leaves this computer. The records never slow or stop the work: a full queue or a full disk loses them. | `a_full_queue_drops_and_counts`, `a_run_log_keeps_no_spans`, composition tests |
| DEVRUN-008 | An outage, of our cloud or of the gateway, told in the share box, a page's settings, the toast of either, the account key's dialogs and rows, the syncing switch, the usage, the sign-in, the webhooks page and the toasts of the Library has its run as a code, `7K2M-Q4RT-9XWB`, which a button copies. A sign-in that ends after the browser opened keeps the run that started it, as `runId` of its status, when this computer could not save it or its record. A refusal, a connection that dropped and an answer that can't be read have none. | `[DEVRUN-008]`, `spec_devrun_008_*`, the stories `share-box-error-code`, `nessa-cloud-usage` and `nessa-cloud-webhooks` |
| DEVRUN-009 | An error the window did not handle is one line in `host.log`: its name, the files and lines it came from and where it was drawn, never its words. Each kind is told once per window, and at most 50. | `[DEVRUN-009]` |
| DEVRUN-010 | A change of a page, the sign-in, the account key, the vault, GitHub, voice, an app, an agent, a remote gateway, a conversation, its turns, a setting, the copies in our cloud, a shared page, an attachment, who builds a page, a linked device or gateway, rented machines, a Cloud Box, a tool's sign-in, a sandbox, what a backup needs to keep, an MCP server of this gateway, the list of agents and models, or what an agent uses and asks in a conversation is a fact of the run that made it, told once its audit record is kept. A shared page has no such record, nor has a list of enabled agents that can't be read: they are told once they are so. A request that is carried out again is told again, in its own run, except a choice about copies, which is kept once. Its name says what happened, and it says why. It never says who, which app, connector or website, a path, a file's name, what was asked or answered in words, or the name of what is in the vault. | `spec_devrun_010_*`, the stories `run-log-lost-answer`, `conversation-lifecycle-and-attachments`, `sandbox-lost-wake-refusal-and-retry`, `invalid-override-keeps-last`, `hanging-profile-does-not-block` and `ask-card-always-allow-then-no-card` |

## Events

An event's name says what happened. After the first in a row, the names leave out
the part before the dot. Each part's records name its events: `event_name` in the
sign-in's audit, `AuditRecord::event` in `nessa-vault`, where a record without a
name is not a valid record, and `fact` in the other audits.

| Event | Raised when | Details |
| --- | --- | --- |
| `page.change_requested`, `page.changed`, `page.change_failed`, `page.person_asked`, `page.person_answered` | a page is published, changed or deleted | `act`, `request`, `page`, `change`, `cause` |
| `cloud.connect_requested`, `connected`, `connect_ended`, `connect_cancelled`, `disconnect_requested`, `disconnected`, `disconnect_failed` | the sign-in to Nessa Cloud changes | `cause` (what started it), `failure`, `request` |
| `cloud.hook_create_requested`, `hook_created`, `hook_create_failed`, `hook_revoke_requested`, `hook_revoked`, `hook_revoke_failed`, `hook_delivery_admitted`, `hook_delivery_dead_lettered` | a webhook changes or gets a delivery | `cause`, `failure`, `request`, `hook` (its first 12 characters), `seq` |
| `cloud.phone_introduced`, `phone_introduction_refused`, `directory_listed`, `directory_list_failed`, `directory_removed`, `directory_remove_failed` | a phone is introduced, or the list of gateways changes | `cause`, `failure`, `request` |
| `account_key.change_requested`, `account_key.changed`, `account_key.change_failed` | the account key, its devices or an artifact's key changes | `act`, `request`, `cause` |
| `vault.setup_requested`, `set_up`, `set_up_but_locked`, `setup_failed`, `unlock_requested`, `unlocked`, `unlock_failed`, `recovery_requested`, `recovered`, `recovery_failed`, `locked` | the vault is set up, opens (`recovered`: with the recovery code) or locks. `set_up_but_locked`: the vault was made, but setting it up ended before it opened | `cause`, `result`, `after` |
| `vault.password_change_requested`, `password_changed`, `password_change_failed`, `password_change_unconfirmed`, `recovery_code_made`, `recovery_code_typed_back`, `recovery_code_change_requested`, `recovery_code_changed`, `recovery_code_change_failed`, `recovery_code_change_unconfirmed` | the password or the recovery code changes (`unconfirmed`: it may have changed) | `cause`, `result`, `after` |
| `vault.account_lock_received`, `account_locked`, `account_lock_of_another_code`, `entry_save_requested`, `entry_saved`, `entry_delete_requested`, `entry_deleted` | the cloud says that the account key is locked with a recovery code and the vault notes it (`of_another_code`: not this vault's code), or something is kept or removed | `cause`, `result`, `after` |
| `github.connect_requested`, `connect_approved`, `connect_ended`, `connect_cancelled`, `disconnect_requested`, `disconnected`, `disconnect_failed` | the sign-in to GitHub changes. `connect_approved` comes before it is saved, so `connect_ended` can still follow | `cause`, `failure`, `request` |
| `github.pull_merge_requested`, `pull_merged`, `pull_found_merged`, `pull_merge_failed`, `pull_merge_unconfirmed`, `issue_create_requested`, `issue_created`, `issue_create_failed`, `issue_create_unconfirmed` | a person merges a pull request or makes an issue on GitHub. `pull_found_merged`: GitHub refused or didn't answer, and the pull request turned out to be merged at that commit. `unconfirmed`: it may have happened | `cause`, `failure`, `request` |
| `voice.key_save_requested`, `key_saved`, `key_save_failed`, `key_forget_requested`, `key_forgotten`, `key_forget_failed` | the voice key is kept or removed | `request` |
| `voice.call_requested`, `call_allowed`, `call_refused`, `call_failed` | a window asks to talk, and the voice service allows it, refuses the key or gives no usable answer | `failure`, `request` |
| `voice.decision_call_started`, `decision_call_ended`, `decision_read`, `decision_read_refused`, `decision_read_failed` | a call about decisions starts, ends or reads something | `grant` (the call), `tool`, `cause`, `failure`, `request` |
| `remote_gateway.added`, `updated`, `removed` | the list of remote gateways changes | `gateway` (its id in that list), `request` |
| `cloud_box.create_requested`, `created`, `create_failed`, `start_requested`, `started`, `start_failed`, `stop_requested`, `stopped`, `stop_failed`, `delete_requested`, `deleted`, `delete_failed`, `not_saved`, `left_running` | a Cloud Box is made, woken, put to sleep or removed, by a person or by the list of its account. `not_saved`: what became of the box could not be written down. `left_running`: its machine may go on costing money | `cloud`, `cause` (what happened, as the box's record says it), `failure` |
| `agent.enable_requested`, `enabled`, `enable_failed`, `disable_requested`, `disabled`, `disable_failed` | an agent is turned on or off | `agent`, `failure` |
| `agent.launch_source_change_requested`, `launch_source_set`, `program_pin_change_requested`, `program_pin_set`, `own_hooks_change_requested`, `own_hooks_set` | how an agent starts is chosen: its program or the mock, one program for good, its own hooks | `agent`, `to` |
| `agent.restart_requested`, `restarting`, `restart_failed`, `restart_cancelled` | Nessa starts again so that agents start as chosen | |
| `agent.update_requested`, `updated`, `update_changed_nothing`, `update_failed` | an agent's own program is asked to bring itself up to date, and what was found afterwards | `agent`, `failure` |
| `agent.warmed_up`, `warm_up_failed` | an agent was prepared before anybody asked for it | `provider` (its program), `cause`, `failure` |
| `app.install_requested`, `installed`, `install_failed`, `update_asked`, `update_requested`, `updated`, `update_failed`, `uninstall_requested`, `uninstalled`, `uninstall_failed` | an app is installed, updated or removed | `trust`, `approvedBy`, `cause`, `failure`, `request` |
| `app.setup_step_reached`, `setup_failed`, `mount_change_requested`, `mounted`, `unmounted`, `mount_change_failed` | an app is set up (`setup_step_reached` comes before the step is saved), or shown in the sidebar | `step`, `to`, `cause`, `failure`, `request` |
| `app.permission_change_requested`, `permission_changed`, `permission_change_failed`, `permissions_renamed`, `credential_issued`, `credentials_revoked`, `team_approval_change_requested`, `team_approved`, `team_approval_removed`, `team_approval_change_failed`, `team_approval_dropped`, `trust_lowered`, `source_block_change_requested`, `source_blocked`, `source_unblocked`, `source_block_change_failed` | what an app may do, or where apps may come from, changes. `after`: what holds although it failed | `permission`, `to`, `before`, `after`, `count`, `cause`, `failure`, `request` |
| `app.record_delete_requested`, `record_deleted`, `record_delete_failed`, `conversations_stopped`, `conversations_erased`, `project_removed` | something an app kept or started ends | `chats`, `cause`, `failure`, `request` |
| `conversation.created`, `reopened`, `deleted` | a conversation is made, asked for again by its id, or deleted. `deleted` comes before its history is erased; `agentSession` says what became of the agent's own copy | `conversation`, `agentSession`, `request` |
| `conversation.agent_starting`, `agent_started`, `agent_start_failed`, `agent_start_dropped` | the agent of a conversation starts | `conversation`, `cause` |
| `conversation.agent_switch_requested`, `agent_switch_step_reached`, `agent_switched`, `agent_switch_failed` | a conversation goes on with another agent or model | `conversation`, `from`, `to`, `step`, `cause`, `failure`, `request` |
| `conversation.access_change_taken`, `access_change_deferred`, `access_change_refused`, `access_change_unconfirmed`, `access_change_undone`, `access_change_recovered` | what an agent may do without asking changes. `taken`: the agent took it, and it is saved next. `deferred`: the agent gets it when it starts. `undone` and `recovered`: how a change that wasn't finished ended | `conversation`, `from`, `to`, `request` |
| `turn.requested` | somebody sends a message to an agent, in the run of that request. `origin`: a person, another agent, an app and so on | `conversation`, `turn`, `origin`, `request` |
| `turn.admitted`, `dispatched`, `finished`, `failed`, `stopped`, `cancelled`, `joined_running_one`, `resumed`, `left_ended` | the agent's queue takes the message, and what became of it. `dispatched`: a message that waited is sent to the agent. `cancelled`: it never started. `stopped`: it was cut short on purpose or because nobody was there for it any more. `joined_running_one`: the agent took it into the turn that was running | `conversation`, `turn`, `mode`, `outcome`, `cause`, `reason`, `running`, `next` |
| `turn.result_came_late` | the agent's program reports the end of a turn that Nessa had ended already | `conversation`, `turn`, `outcome` |
| `ask.answered`, `answer_given`, `answer_not_given`, `withdrawn`, `not_shown`, `refusal_given`, `refusal_not_given` | an agent asks whether it may do something. `answered`: it is decided, by a person, the conversation's access, a rule, the time limit or a hook (`by`). `given` or `not_given`: whether the agent's program got it. `not_shown`: Nessa refused before anybody was asked | `conversation`, `turn`, `ask`, `answer`, `by`, `cause` |
| `question.ended`, `end_given`, `end_not_given`, `not_shown`, `refusal_given`, `refusal_not_given` | an agent asks a question with choices. `outcome`: it was answered, declined or withdrawn. One that was withdrawn has no `ended`, only whether the agent's program got it | `conversation`, `turn`, `question`, `outcome`, `cause` |
| `conversation.agent_closed` | an agent's session ends. Its record names only the session, so `conversation` and `turn` are told only when it ends during a turn | `conversation`, `turn`, `cause` |
| `conversation.queue_reorder_requested` | somebody puts waiting messages in another order. It comes before the change, which can still fail | `conversation`, `request` |
| `conversation.files_named` | a message points at files on this computer. It comes before the message is taken, which can still be refused | `conversation`, `turn`, `files` (how many) |
| `conversation.file_reminder_decided` | an agent named a file, and Nessa decides whether to remind it to show it | `conversation`, `turn`, `outcome` |
| `conversation.model_change_requested`, `model_change_taken`, `model_changed`, `model_change_refused`, `model_change_failed` | the running agent is asked to go on with another of its models. `taken`: its program took it. When it can't, `agent_switch_*` follows | `conversation`, `request` |
| `agent.launching`, `launching_untested_version` | the program of Claude or Codex was started, with its own hooks on or off, and Nessa opens a session with it next; any agent's program answered with a newer version than Nessa was tested with | `agent`, `hooks`, `cause`, `conversation` |
| `message_file.submitted`, `delivery_requested`, `delivered`, `delivery_failed`, `delivery_cancelled`, `delivery_unconfirmed` | a file in a message is put where the agent can read it. `submitted` comes before the message is taken, which can still be refused. `delivery`: one attempt with one file, not told with `submitted` | `conversation`, `turn`, `delivery`, `failure` |
| `agent_tool.allowed`, `agent_tool.refused` | an agent calls one of Nessa's own tools. The event is the decision, before the tool runs. `target`: the conversation it acts on | `conversation`, `turn`, `tool`, `target`, `cause` |
| `guest_tool.allowed`, `guest_tool.refused` | a tool is called in a turn that somebody started who was given access (`by`: a grant or a share) | `conversation`, `turn`, `by` |
| `connector.use_refused`, `use_not_decided` | an agent may not use a team's connector, or Nessa could not look up whether it may, which stops it too. An allowed use is not told | `conversation`, `turn` |
| `changes.guide_write_allowed`, `guide_write_refused`, `read_refused` | an agent or a person writes the guide to a conversation's changes. An allowed read is not told | `conversation`, `cause` |
| `browser.use_requested`, `asking_person`, `person_answered`, `ask_ended`, `ask_not_shown`, `use_allowed`, `not_started`, `answered_as_before`, `used`, `use_refused`, `use_unconfirmed` | an agent uses a tab of Nessa's browser. `asking_person` comes before the card opens. `ask_ended`: nobody answered it in time, or it was withdrawn. `ask_not_shown`: the card never opened. `answered_as_before`: the same call again, answered from the record | `conversation`, `turn`, `tool`, `answer`, `sites` (how many), `cause`, `failure` |
| `window.change_requested`, `changed`, `unchanged`, `change_refused`, `change_unconfirmed` | an agent, an app or a command line changes what a window shows | `act`, `by`, `conversation`, `turn`, `failure` |
| `app_call.refused`, `admitted`, `person_asked`, `approved`, `app_trusted`, `app_trust_not_kept`, `denied`, `nobody_answered`, `withdrawn`, `answered`, `failed` | an app shown in a conversation asks for something (`act`), and what became of it | `conversation`, `call`, `act`, `outcome`, `cause`, `failure` |
| `app_call.resource_ready`, `resource_fetched`, `resource_let_go`, `message_sent`, `message_not_sent`, `message_unconfirmed`, `context_held`, `context_cleared`, `context_dropped` | what such an app reads, says to the agent, or adds to the next message. `message_sent` with a `failure`: the agent has it, but its record failed | `conversation`, `turn`, `call`, `act`, `cause`, `failure` |
| `helper.requested`, `prepared`, `agent_started`, `ready`, `task_given`, `unconfirmed`, `stopping`, `ended_without_task`, `start_failed` | an agent starts a helper, and what became of it. `parent` and `helper` name one opening of each agent, not the conversations | `helper`, `parent` |
| `settings.change_requested`, `changed`, `unchanged`, `change_failed` | somebody changes something in Settings, or an app changes a project. `channel_folder_copied`: a project's folder was packed to be copied | `setting`, `channel`, `request` |
| `copies.starting`, `started`, `stopping`, `stopped`, `change_refused`, `step_failed` | sending copies to our cloud is turned on or off, by a person, a sign-out or another device. `step_failed`: starting or stopping didn't work, told once until something changes | `asked`, `artifact`, `cause` |
| `copies.artifact_left_out`, `artifact_included`, `copy_saved`, `copy_failed`, `copy_no_room`, `copy_removed`, `copy_remove_failed` | a person chooses whether an artifact is copied, or its copy changes. `change`: the count of its changes that was copied | `artifact`, `change`, `cause` |
| `shared_page.key_set`, `content_set`, `ready`, `not_ready` | our cloud took a new key or new content for a shared document or app, as when it goes public or private; then what the person who asked for it was answered | `page`, `cause` |
| `shared_page.in_step`, `connection_ended`, `not_carried` | a shared document has everything on both sides, or an app was moved; its connection ended and is made again; or it isn't carried for now, and `cause` says why | `page`, `cause` |
| `attachment.upload_allowed`, `upload_asked_again`, `upload_expired`, `upload_withdrawn`, `upload_refused`, `stored`, `already_there`, `taken_back`, `let_go`, `bytes_removed` | a file is attached to a conversation. `stored` comes before it can be used, so `taken_back` can still follow. `let_go`: the conversation no longer needs it. `bytes_removed`: no conversation did | `conversation`, `cause` |
| `page_builders.change_requested`, `changed`, `change_failed` | the people who build a page with its owner, or a draft or change of theirs. `left`: what is still to do | `act`, `page`, `left`, `cause`, `request` |
| `device_linking.change_requested`, `changed`, `change_refused`, `restarting`, `restart_failed`, `restart_cancelled` | whether other devices can link to this computer is changed in Settings (`setting`: linking, or the tunnel it goes through). `restarting` comes just before Nessa starts again, so it can be missing. `applies=unchanged`: Nessa already ran that way | `setting`, `to`, `applies`, `cause`, `request` |
| `linked_gateway.add_requested`, `added`, `add_failed`, `remove_requested`, `removed`, `remove_failed`, `relay_change_requested`, `relay_changed`, `relay_change_failed`, `follow_change_requested`, `follow_changed`, `follow_change_failed`, `state_changed`, `state_change_failed` | another gateway of the person is linked to this one, or what is copied from it changes. `added` with `after=pending`: its owner still has to approve. `state_changed`: Nessa found it, `cause` says what. `after`: what holds now | `after`, `cause`, `failure`, `request` |
| `tool_sign_in.step_requested`, `step_ended`, `team_sign_in.step_requested`, `step_ended` | the sign-in of a person, or of a team, to a tool takes a step, or an app is registered with GitHub for a team. For a person's sign-in, `phase` is where it stood at that moment: still `exchanging` when the first tokens were stored, `ready` when a refresh stored new ones, `revoking` when they were removed. There the end of `exchange` and of `refresh` is told as `store`, and one that failed before that has no `step_ended` | `act`, `server`, `phase`, `outcome` |
| `aws_setup.requested`, `step_done`, `step_failed`, `finished`, `failed`, `undo_requested`, `undone`, `undo_failed`, `left_behind` | a person sets up, updates or undoes a team gateway in their own AWS account. `finished`: AWS has applied the change. `failed`: AWS rolled it back. `left_behind`: Nessa stopped following a step before it knew how it ended, so something may still be in the account | `step` (`plan`, `discard`, `apply`, `protect`, `remove`), `cause`, `failure` |
| `machines.start_requested`, `started`, `start_failed`, `stopped`, `stop_failed`, `command_requested`, `command_succeeded`, `command_ended_with_an_error`, `command_failed`, `job_start_requested`, `job_started`, `job_start_failed`, `job_stopped`, `job_stop_failed` | machines are rented, given back or told to do something. `command_failed`: it could not be run | `cloud`, `size`, `machines` (how many), `cause`, `failure` |
| `machines.account_connect_requested`, `account_connected`, `account_connect_failed`, `account_disconnect_requested`, `account_disconnected`, `account_disconnect_failed`, `sweep_failed`, `sweep_works_again` | the account at a cloud that rents machines changes, or Nessa can't look for machines whose time is up | `cloud` |
| `backup.deletions_noted`, `backup.deletions_not_noted` | the list of what was deleted, unshared or revoked is brought up to date, so that a restored backup can't bring it back: after such a change and when Nessa starts (`cause` is `gateway`), or when a person asks (`person`). `not_noted`: the change itself holds, and the next one or the next start tries again. `listed`: how many are on the list | `listed`, `failure`, `cause` |
| `backup.conversation_restored`, `backup.conversation_not_restored` | the first time that a conversation is opened after a restore, its history is fetched from the backup. A conversation deleted in the meantime tells nothing. `failure`: the backup's file is missing (`source-missing`), is another one than was accepted (`source-changed`), the list of what was deleted can't be read (`deletions_unreadable`), and so on | `conversation`, `failure` |
| `sandbox.wake_requested`, `awake`, `reconnected`, `wake_failed`, `asleep`, `sleep_failed`, `taken_over`, `reset`, `destroying` | the machine that a team's conversation works on starts, sleeps or ends. `asleep`: the machine is at rest. `taken_over`: Nessa's store changed, and what the machine did since the last save stays behind. `last_save`: whether there is something to go on with | `conversation`, `machine` (the count of its machines), `last_save`, `cause`, `failure` |
| `sandbox.work_saved`, `sandbox.work_lost` | a sandbox's files are saved before its machine stops; or the machine is gone or can't be reached any more, and what it did since the last save is lost | `conversation`, `machine`, `last_save`, `cause` |
| `sandbox.machine_destroyed`, `machine_not_found`, `machine_not_destroyed`, `save_delete_asked`, `save_not_deleted` | a machine or an old save is given back to the cloud. `machine_not_destroyed`: the cloud didn't confirm it, so it may still run and cost money. It is told once for a machine, and Nessa asks again every minute while the cloud lists it. `machine_not_found`: the cloud lists no such machine, mostly because it is gone already; one that the cloud lists later is destroyed then | `conversation`, `machine`, `cause` |
| `sandbox.check_failed`, `sandbox.check_works_again` | Nessa can't look after the sandboxes, or after one (`conversation`), as it does every minute. A machine that the cloud refuses to stop, so that it keeps costing money, is told so too, and `saves_unread` says that saves left over can't be listed. Told once until it works | `conversation`, `cause` |
| `mcp_server.save_requested`, `saved`, `save_refused`, `save_failed`, `remove_requested`, `removed`, `remove_refused`, `remove_failed` | a person adds, changes or removes an MCP server of this gateway. `live_set`: whether chats opened from now on follow (`replaced`, `withdrawn`), or keep the servers they had (`kept`): Nessa is stopping, or the removed server wasn't in use. `durable=no`: a power cut may undo it | `live_set`, `durable`, `failure` |
| `mcp_server.saved_not_in_use`, `removed_not_shut_out` | the change is stored, but the old sign-in to that server could not be shut out, so chats keep the servers they had, also the removed one if it was in use | `failure` |
| `mcp_server.inspect_requested`, `inspected`, `inspect_failed` | an MCP server is started once to see what it offers, and stopped. `cut`: what it was cut short by | `tools` (how many), `cut`, `failure`, `started` |
| `catalog.change_accepted`, `override_removal_accepted`, `change_refused` | the list of agents and models changes: by a person's `override.json`, by the agents it is given, or by what an agent says it offers (`cause`). `accepted` comes before it is saved and in use, so `refused` can still follow, and both can be told again when Nessa tries again. `refused`: the last good list stays, or Nessa's built-in one if the last good one can't be read or no longer fits at a start. Turning an agent on or off is `agent.*` | `cause`, `agent` |
| `catalog.enabled_agents_unreadable` | Nessa starts and can't read which agents a person turned on, so those stay off and none can be turned on until it starts again | |

A shared page has a run for each connection, called `shared_page`. What a person's
change of it does until the page is ready is in the run of that request; when two
wait for the same page, in the later one, and both are told `ready` or `not_ready`.
A key or content whose answer was lost is told as the failure of that call only. A
page that is no longer shared gets no last event, and a copy that was already in our
cloud is told as `copy_saved` too, when this computer notes it.

A turn has a run of its own, called `turn`, from `admitted` to its end, also when
that comes much later. `turn` is the same in the request that sent it. A `turn` or
`request` of more than 40 characters is told as `long-` and the start of its SHA-256,
the same each time. After a restart of Nessa, or past 4,096 turns, that run is forgotten:
then the end has a run of its own, and a turn that `finished`, `failed` or `stopped`
is told without its conversation. So is one whose id two conversations used at once. An ask in it is told without its
conversation also when another conversation used the id among the latest 256 ended turns.
A `cancelled` turn is told again when it could not be noted at first.

What an agent asks, and what became of it, is in the run of its turn, also when it
is told just after the turn's end: the latest 256 ended turns are remembered for
that. A tool call has a run of its own,
`agent tool`, with what the browser, a window or a guide did for it; `turn` joins it
to the turn. An `allowed` says what was decided, not that the tool worked.

A change to what already was is told too: `app.mounted` says that the app is in the
sidebar now, not that it wasn't before. An app installed again while it is there is
told as `app.installed` without `install_requested`.

`request` is the `operationId` of the audit records, without the word in front of
it. They have the rest. The vault's journal is in order and has no such id.
A webhook delivery has its hook and number instead, and the events of agents have
none. Attachments, rented machines and sign-ins to tools have none either: the run joins
their events. An app's change made by an upgrade of its store has no `request`. A sign-out that failed has
no `failure`: its audit record doesn't say why either.

The sandbox's audit is kept in memory only, so after a restart of Nessa these events
are what is left. An upload of a save that ended without one is told as `sleep_failed`
or `check_failed`. A sleep or a round that another change or another leader overtook is
not a failure, nor is one that was done while its audit was full. Each sleep of an idle sandbox and each round of looking after them
has a run of its own, `sandbox_sleep` and `sandbox_sweep`.

The catalog looks for changes every ten seconds, each time in a run called `catalog_check`, and at its start in `catalog_start`.
What is wrong with an `override.json` is in its audit record and in Settings, not here, as
it may repeat what the file says. A change that waits because its audit record can't be
written is told once it is kept.

## Reading the records

```sh
grep 7K2MQ4RT9XWB ~/.nessa/logs/runs.log
```

## Plan

- The two parts that hold state, the bounded file and the count of repeats, are
  searched through every order of their steps instead of a TLA+ model: they run
  on one thread, so there are no interleavings to search. The tests compare the
  file with what was written, and fail when a cut-off line isn't ended or a
  repeat is told too early.
- Raising is O(1). A failure copies at most 30 steps.
- In a real conversation: the story `run-log-lost-answer` loses the cloud's
  answer while an agent publishes, and finds the failure by the cloud's id. It also
  turns an agent's own hooks off and finds both events in one run.

## Left for the next pull requests

- Names for the rest of the background work, such as the listener for devices. Until
  then its failures are told as `background`.
- A change whose audit record could not be kept at once is told in the run that
  keeps it later, often a background one: of the account key, or an app that was
  removed. So is a sign-in to GitHub that ended because the vault locked, and a
  conversation whose deletion couldn't be finished at once. The facts
  of both runs carry the same `request`.
- A read of records that answers `unverifiable` is told as a failure when the
  person's access could not be looked up. When what the read itself needs could not
  be looked up, it isn't yet: that answer is a refusal too.
- A panic while records are read is told in a run of its own, beside the failure of
  the read.
- The delivery of a file with a queued message is told in a run of its own, which
  `delivery` joins: the agent's queue does it, and the queue works for every sender.
- The start and end of a helper an agent starts itself are told in runs of their own:
  the coordinator of helpers in `nessa-agent-engine` does them in plain tasks.
- Who sees a review, and an allowed use of a connector or read of the changes, are not
  told: one comes with every refresh or request, and nothing changes by it. Their
  audit records have them. Nor is where a sandbox connects to, for the same reason.
- What an agent says it offers can be of no use to the catalog. It is asked again every
  half minute, and that refusal has no audit record, so it is only a warning in the
  gateway's own output.
- The commands that check, stage and accept a backup are programs of their own that
  print their answer. They have no run. Making a backup isn't in the product yet.
- Nothing in the product destroys a sandbox for good yet, so nobody sees
  `sandbox.destroying` today.
