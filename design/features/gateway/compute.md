# Compute: machines rented from Boat, Modal and Lambda

## User intent

Saurav: "add clients in nessa for modal and lambda ai such that we can spin up
GPU clusters and run experiments there as needed nessa can provide these for
our own usecase or for experiments later [...] lets add those two for now see
if they have their own clients then we can use that"
([#2595](https://github.com/nessalabs/nessa-agent/issues/2595)).

Saurav, 2026-12-23, for Experiments: "during the start when users describe their
experiments then we can have the agents sugggest the enviornments [...] and we
can give them a rough eestimate with * on how much it'd take based on the public
api pricing [...] we can hardcode those list and regualrly update that file dont
bake that in binary", and "most likely we'll just be running these on boat
instances", with a GPU only when the work needs one and the person picks it.

Nessa owns five pieces, and a feature such as Experiments is made of them:

| Piece | What it is |
| --- | --- |
| Offer | A shape of machine a provider rents: the GPU, how many, the price and where there is room, when the provider tells |
| Machine | One rented machine with a time limit |
| Group | One to 64 equal machines under one name: a cluster |
| Command | A short, bounded script on one machine, with input and output |
| Job | Long work on one machine that outlives the call, read and stopped by name |

A group of one is a single machine, so there is no second way to start one. A
job is made only of commands, so a provider that can run a command can run a
job. A new provider is one implementation of `ComputeProvider`: offers, list,
start one, stop some, run a command, private address.

## Which client each provider has

- **Boat** rents computers without a GPU, in four sizes. Nessa uses the client it
  has for cloud boxes and the same sign-in, so Boat has no key here and is
  connected and let go under cloud boxes.
- **Modal** publishes clients for Python, JavaScript and Go and no public web
  API. Nessa uses the JavaScript one (`modal` on npm, 0.12.1, Apache-2.0),
  bundled into one file that the gateway embeds and runs with Node, once for
  each call: one question on its input, one answer on its output.
- **Lambda** publishes a web API and no client of its own. Nessa has one in
  Rust, `crates/nessa-lambda-client`, which knows nothing of groups or jobs and
  can be used by itself. Commands go over SSH, which is in `nessa-compute`.

Saurav, 2026-12-23, on Lambda having none: "how about to create a client for
them in rust?". Modal stays on its own client: a Rust one would have to copy a
private protocol that Modal may change at any time.

## Decisions

- **The provider keeps the record.** Which machines a group has is read from
  tags on the machines, never from a Nessa table, so nothing Nessa forgets can
  leave a machine nobody sees. The tags are the group, the place in it, the end
  of its time and a mark of what was asked for. A machine whose tags cannot be
  read is shown as broken with its time already up, so it can be stopped and the
  sweep ends it.
- **Every machine has a time limit.** Modal ends its machines itself. Lambda has
  no such thing, so the gateway's leader ends them with `stop_expired`, once a
  minute. The sweep takes no turn: it names exact machines, so a long start
  cannot hold it up. It needs a gateway that runs with its vault unlocked, and
  `computeAccounts.list` says so (`endsMachinesItself` is false for Lambda).
- **A group starts whole or not at all.** A failure stops what this start
  started. Machines that ran before it are kept.
- **The record comes before the money, and never keeps a machine running.** A
  start that cannot be recorded does not start. A stop goes ahead even when the
  record fails, and then says so.

- **Renting is the gateway manager's.** Every `compute.*` method asks Cedar for
  `machines.manage`, as cloud boxes do: it is that person's key and money. A
  plugin can call them with the `compute` rights the person gave it
  ([APPRIGHT-019](plugin-rights.md#requirements)), all but the two that take a key
  or let an account go.
- **Prices are a file, not part of the program.** `crates/nessa-compute/prices.json`
  is the public price of each shape and the day it was checked. Nessa reads the
  copy on the main branch, keeps it for a day and on disk, and so shows new prices
  without a new version. A price is an estimate for people: nothing is bought or
  refused by it, and without the list everything else works. Rejected: asking each
  provider, since Modal tells no price and none answers without an account.
- **An agent uses a machine and never rents one.** The built-in server
  `nessa-machines` lets an agent look at a machine, run a script, start, read and
  stop a job, and send a file from its chat's folder. It works only in the chats of
  a plugin that holds the right, and the machine is named by the plugin. Renting
  and giving back stay calls a person's press leads to.
- **One account for each provider, in the vault.** An entry holds the key, and
  for Lambda the SSH key Nessa made with it. Replacing an account is
  disconnecting it first, and that is refused while it has machines, since
  nothing would end them afterwards. When the provider refuses the saved key or
  the account, Nessa can neither list nor end them, so the caller has to say
  `leaveMachines`. A new key of the same account finds them again by their tags,
  and is swept at once.
- **A sweep that fails is told.** `computeAccounts.list` carries the last problem, and
  the evidence has when it began and when it was over.
- **A call goes on when its caller goes away.** The gateway runs each one to its
  end, so a closed window leaves no half-started group. Asking again answers the
  same group or job; only `computeGroups.runScript` runs twice.

## Order

One group has one turn at a time in one gateway. Two gateways that share an
account are not serialized: Modal refuses the second machine of a name, and at
Lambda the next start or a stop finds both.

| While | This happens | Then | Test |
| --- | --- | --- | --- |
| Nothing runs | a start | the intent is recorded, then each machine starts in order | `a-group-starts-whole-with-its-time-limit` |
| A group runs | the same start again | the same machines are answered, none start | `asking-again-answers-the-same-group` |
| A start runs | the same start | waits, then answers the first one's machines | `racing-starts-make-one-group` |
| A start runs | a stop | no further machine is asked for, the one being asked for gets 20 seconds to answer, the start undoes itself, then the stop ends the group | `a-stop-does-not-wait-for-a-start` |
| A start runs | a machine fails, or its answer is lost | the listing is read and every machine of this start is stopped | `no-failure-leaves-a-machine-unsaid-and-a-retry-is-whole` |
| A start was cut and its machine is not listed | the start answers, or a stop waiting on it does | both say a machine may still appear; its tags and time limit are on it, so the next stop, start or sweep ends or finds it | `a-machine-that-may-still-appear-is-said`, `a-doubt-outlives-the-start-that-had-it`, `an-unsettled-start-says-so` |
| All machines started | the record of it fails | the start undoes itself | `nothing-starts-unrecorded-and-nothing-stays-up-for-a-record` |
| A start undoes itself | the stop or the listing fails | the error is `LeftRunning` and carries both failures | `no-failure-leaves-a-machine-unsaid-and-a-retry-is-whole` |
| Part of a group is gone | a start that refills it fails | the machines that ran stay | `a-failed-refill-keeps-the-machines-that-ran` |
| A group is stopping | a start | refused as not yet possible | `a-group-that-is-stopping-is-not-started-into` |
| A start runs | the sweep | the machines whose time is up end at once | `a-long-start-does-not-hold-the-sweep` |
| A start runs | the time of its first machines runs out | the start undoes itself | `a-start-that-outlasts-its-time-is-undone` |
| A group's time is up | the same start | refused as not yet possible until it ended | `a-group-whose-time-is-up-is-not-answered` |
| Two machines hold one place | a start | the lowest ID is kept and the other is stopped | `a-machine-found-twice-is-stopped-once` |
| The caller of a start goes away | nothing more is started | what started keeps its tags and time limit; the next start, stop or sweep finds it | `asking-again-answers-the-same-group` |
| A job starts | the same job starts | one run | `racing-starts-run-a-job-once` |
| A job's script is sent | the connection is cut | nothing runs, and the name stays free | `a-cut-script-never-runs` |
| A job was made and does not run yet | a stop | the job never runs | `a-stop-before-the-job-runs-keeps-it-from-running` |
| A machine restarted | a read or a stop of its old job | lost; a process that has its number now is left alone | `another-process-is-never-taken-for-the-job` |

| A start runs | a disconnect | refused as in use | `an-account-is-not-taken-from-a-start` |
| An account is saved | another connect | refused, the saved one stays | `a-key-is-saved-only-when-the-provider-takes-it` |
| A connect ended at the provider | the record or the vault fails | nothing is saved | `an-account-that-cannot-be-recorded-or-saved-is-not-kept` |
| The vault is locked, or Lambda does not answer | the sweep | nothing is ended, and the next minute looks again | `the-sweep-ends-machines-whose-time-is-up`, `the-sweep-goes-on-after-a-failure` |

## Requirements

- **COMPUTE-001**: A start answers a whole group: every place filled, each machine tagged with its group, its place and the end of its time.
  Required scenarios: a-group-starts-whole-with-its-time-limit, a-start-that-outlasts-its-time-is-undone
- **COMPUTE-002**: The same ask names the same machines, however often or at once it is made. A place found twice keeps one machine. Another shape, region, image or smaller size under a name in use is refused, and nothing changes.
  Required scenarios: every-listing-leaves-one-machine-for-each-place, a-group-that-is-something-else-is-refused, asking-again-answers-the-same-group, racing-starts-make-one-group, a-machine-found-twice-is-stopped-once
- **COMPUTE-003**: A start that fails at any step stops the machines it started and no others, or says that machines may still run. A retry makes the group whole.
  Required scenarios: no-failure-leaves-a-machine-unsaid-and-a-retry-is-whole, a-failed-refill-keeps-the-machines-that-ran, an-unsettled-start-says-so
- **COMPUTE-004**: A stop ends every machine of its group and none of another, ends a start that is still running, and can be asked again.
  Required scenarios: a-stop-does-not-wait-for-a-start, a-machine-that-may-still-appear-is-said, a-doubt-outlives-the-start-that-had-it, a-stop-ends-only-its-group-and-can-be-asked-again, a-group-that-is-stopping-is-not-started-into
- **COMPUTE-005**: The sweep ends the machines whose time is up and no others, and one group it cannot end does not hold up the rest. A time, size or shape that cannot be kept is refused before anything starts.
  Required scenarios: only-machines-whose-time-is-up-are-ended, one-group-that-cannot-be-ended-does-not-hold-the-others, a-long-start-does-not-hold-the-sweep, a-group-whose-time-is-up-is-not-answered, a-time-or-shape-that-cannot-be-kept-is-refused-first
- **COMPUTE-006**: Every start, end and failure of a group, a command or a job is recorded with the provider, the group, the machines, the cause and who asked: a person, or Nessa itself for the sweep. Nothing starts unrecorded, and a group whose start could not be recorded as done is given back; an unrecorded stop still happens, and says so.
  Required scenarios: nothing-starts-unrecorded-and-nothing-stays-up-for-a-record, a-stop-that-could-not-look-is-recorded, commands-and-jobs-are-recorded-with-who-asked, each-record-is-a-file-with-target-cause-and-initiator
- **COMPUTE-007**: A job outlives the call that started it. Reading it says whether it runs, how it ended, and its output in bounded parts from any place.
  Required scenarios: a-job-outlives-the-call-and-tells-how-it-ended, output-is-read-in-bounded-parts
- **COMPUTE-008**: A job name on a machine is one run. Starting it again answers that run, and another script under the name is refused. A script that did not arrive whole does not run.
  Required scenarios: starting-a-job-again-runs-it-once, racing-starts-run-a-job-once, a-cut-script-never-runs
- **COMPUTE-009**: Stopping a job ends everything it started, also what it left behind when it ended, and never a process that is not its own. A job that ended stays ended, one that was killed from outside reads as lost, and an unknown one says so.
  Required scenarios: a-stop-ends-everything-the-job-started, a-job-that-ended-stays-ended, a-killed-or-unknown-job-says-so, what-a-job-left-behind-is-ended-too, a-stop-before-the-job-runs-keeps-it-from-running, another-process-is-never-taken-for-the-job
- **COMPUTE-010**: At Lambda a launch carries everything a listing reads back. The account's other machines and the ones that ended are not Nessa's. Offers say the price and where there is room.
  Required scenarios: a-launch-carries-what-a-listing-reads-back, only-live-machines-of-nessas-are-listed, offers-say-price-and-where-there-is-room
- **COMPUTE-011**: A failed call to Lambda reads as what a retry may assume: refused, not sent, or perhaps done. A stop ends the rest when one machine is already gone. Calls keep the pace Lambda allows, and a launch that waits for its turn holds up no other call.
  Required scenarios: every-refusal-reads-as-what-a-retry-may-assume, a-stop-ends-the-rest-when-one-is-already-gone, a-machine-that-goes-during-the-stop-is-not-found, calls-keep-lambdas-pace
- **COMPUTE-012**: A command at Lambda runs over SSH as the account's user. The private key is only in a file of the owner's that goes with the call. A command that never ran is told from one that may have.
  Required scenarios: a-command-runs-over-ssh-with-the-key-only-in-a-private-file, a-command-that-never-ran-is-told-from-one-that-may-have, machines-tell-their-private-address
- **COMPUTE-013**: Connecting an account makes an SSH key of Nessa's own there. The API key goes only to an `https` address, or to this computer.
  Required scenarios: connecting-makes-a-key-of-nessas-own, a-key-is-never-sent-in-the-clear
- **COMPUTE-014**: At Modal every call goes through Modal's own client. A start carries the name, tags, GPU, region and time limit; a name already taken answers its machine; a command keeps its bytes.
  Required scenarios: a-machine-is-asked-for-through-modals-client, only-live-machines-of-nessas-are-listed, a-command-keeps-its-bytes, start-carries-name-tags-gpu-and-time, a-taken-name-answers-its-machine, a-listing-reads-the-tags-back
- **COMPUTE-015**: A failed call to Modal reads as what a retry may assume. The client the gateway embeds is the one its source builds, and it runs in Node.
  Required scenarios: every-failure-reads-as-what-a-retry-may-assume, the-shipped-client-runs-in-node-and-answers, a-gone-machine-is-stopped, modals-errors-have-kinds, the-shipped-client-is-this-source
- **COMPUTE-016**: Lambda's client makes the calls Lambda documents for machines, images, SSH keys and filesystems, reads their answers, and names why a call was refused. A detail nobody needs, missing or odd, never hides a machine. An ID that could change the address of a call is not sent.
  Required scenarios: every-call-is-the-one-lambda-documents, every-refusal-has-its-reason, a-clear-no-is-a-no-whatever-the-status, what-nessa-can-do-without-never-hides-a-machine, an-odd-id-is-not-sent

- **COMPUTE-017**: Connecting asks the provider first and saves the key in the vault only when it was taken and recorded. The client keeps why a call was refused.
  Required scenarios: a-key-is-saved-only-when-the-provider-takes-it, an-account-that-cannot-be-recorded-or-saved-is-not-kept, a-refusal-keeps-its-code-and-reason
- **COMPUTE-018**: An account is disconnected only when it has no machines and nothing is starting there, or when the provider refuses its key and the caller says to leave what may run there.
  Required scenarios: an-account-with-machines-is-not-disconnected, a-key-the-provider-refuses-can-be-replaced, an-account-is-not-taken-from-a-start
- **COMPUTE-019**: While the gateway runs unlocked, machines whose time is up are ended within about a minute at a provider that does not do it, and a failure is told and tried again.
  Required scenarios: the-sweep-ends-machines-whose-time-is-up, the-sweep-goes-on-after-a-failure, a-provider-that-ends-machines-itself-is-not-swept, a-connected-account-is-swept-at-once
- **COMPUTE-020**: Who manages the gateway can connect an account, rent a group, use it and give it back through `compute.*`; nobody else can, and a plugin only as APPRIGHT-019 says. A key is never answered or recorded, a refusal says why and whether it may have happened, and a call outlives its caller, as every method of an area does (GWCALL-008).
  Required scenarios: only-who-manages-the-gateway-rents-machines, a-key-is-never-answered-and-odd-params-change-nothing, a-group-is-rented-used-and-given-back, a-refusal-says-why-and-whether-it-may-have-happened, an-unrecorded-change-may-have-happened, an-account-whose-vault-fails-may-have-changed, an-account-that-changed-but-cannot-be-read-may-have-changed, what-a-provider-was-asked-to-do-may-have-happened, a-list-that-does-not-fit-says-so, an-unrecorded-end-keeps-what-a-retry-may-assume, a-group-is-rented-and-given-back
- **COMPUTE-021**: Settings › Accounts says for each provider where it stands: loading, locked, connected, or not readable and why. One that is not connected says what it offers, beside "Connect…". A read that failed is never shown as not connected. Only the newest read is shown, and an action is followed by a new read.
  Required scenarios: each-state-has-its-words-and-one-button, a-failed-read-is-never-not-connected, unlock-reads-again, only-the-newest-read-is-shown, a-refusal-says-why-in-words
- **COMPUTE-022**: A key is typed in a dialog with the provider's own mark that names its parts, who bills and where to make one, and is gone when the dialog closes. Why it was refused is said in the dialog, or on the row when the dialog was closed first. Before someone connects a provider that does not end machines itself, and all the while it is connected, Settings says that machines run past their time and cost money while Nessa is off, asleep or locked.
  Required scenarios: a-key-is-asked-for-in-its-parts-and-forgotten, closing-the-dialog-does-not-hide-the-outcome, an-account-found-connected-closes-the-dialog, the-overrun-is-said-before-and-after-connecting, a-refusal-never-hides-the-overrun, an-account-is-connected-and-given-up-in-settings
- **COMPUTE-023**: Running groups, those at Boat too, are listed with their size and time left, looked at again every half minute while the window is in view, and stopped after one question. Until the first list is there, Settings says that it is looking. An account whose provider refuses the key is given up only after Settings says that machines may still run there.
  Required scenarios: machines-at-boat-are-listed-and-stopped, running-groups-are-looked-at-again, a-running-group-is-stopped-after-one-question, a-stopped-group-is-shown-stopping, a-refused-key-is-given-up-only-when-told, the-last-question-goes-when-the-key-works-again, time-left-is-said-in-words
- **COMPUTE-024**: Boat rents machines through the same pieces, on the account signed in for cloud boxes. Its four sizes are its offers, each machine carries its group and end, Boat ends it at that time by itself, and a job outlives the call that started it. That account is not connected or let go here.
- **COMPUTE-025**: The price list is read from its published address, not from the program, at most once a day, and from the copy on disk when the address does not answer. A list with a provider or a detail this Nessa does not know keeps the rest; one that is otherwise wrong or too large is not used.
- **COMPUTE-026**: An agent in a chat of a plugin that may rent machines can look at one, run a script, work with a job and send a file from its own folder, each recorded with the plugin and the chat. In any other chat every tool is refused, with only the reading right those that change are, and no tool rents, gives back or names an account.

## Not known until a real account is used

No test here talks to either provider and no machine was rented. The first
live run, which costs money and needs Saurav's keys, has to check:

- whether both providers take these tag names and values;
- which status names a machine has while it starts and stops;
- how long a stopped Modal machine holds its name;
- whether a job keeps running at Modal after the call that started it ends;
- the private address between Modal machines, which needs a region;
- which of Modal's GPU counts an account may use;
- whether a job at Boat keeps running after the call that started it ends, and
  how long its machine takes to be ready.

## Limits

- The first SSH connection to a Lambda machine trusts the host key it is shown;
  later ones must match it. Lambda does not tell the host key.
- Machines of a group start one after another. Lambda allows one launch every
  12 seconds, so a group of 10 takes at least two minutes there.
- Modal does not tell prices through its client, so its offers have none.
- A command that ran past its time at Lambda may still run there. Long work is
  a job.
- A job that moves a process into a session of its own keeps it from being found
  when the job is stopped. The time limit of the machine still ends it.

- A Lambda machine whose time is up keeps running, and costing money, while the
  gateway is off, asleep or locked. The next sweep ends it.
- A machine that appears at Lambda only after a start failed and its account was
  disconnected is found when that account is connected again, not before.
- Prices leave out taxes, plans, storage and what Modal adds for processor and
  memory. The list says when it was checked, and someone has to keep it.
- A machine Boat is asked for is not looked for again when Boat signs out: Boat
  ends it at its time.
- Disconnecting leaves the SSH key named `nessa-…` in the Lambda account.
- Settings unlocks the vault of the gateway on this computer. When another
  gateway is the workspace and its vault is locked, it is unlocked there.
- One call carries 24 KiB of input and answers 24 KiB of output, since a frame
  holds 64 KiB. Larger files are fetched by the machine itself.

## Plan

- [x] `pieces` Groups, commands, jobs and the audit events (`crates/nessa-compute`).
- [x] `modal` The bundled client (`packages/modal-client`) and its adapter.
- [x] `lambda` The API client (`crates/nessa-lambda-client`) and the SSH adapter.
- [x] `gateway` The keys in the vault, the `compute.*` methods, the record of an
  account being connected, and the sweep (`crates/nessa-gateway-machines/src/compute`).
- [x] `settings` Rows in Settings › Accounts to connect the two accounts, and to
  see and stop what runs (`src/desktop/settings/ui/rented-machines-rows.tsx`).
  Nothing there starts a machine; a screen that does has to show the same
  overrun warning (`overrunWarning`).
- [x] `boat` Boat as a provider (`crates/nessa-compute/src/infrastructure/boat.rs`).
- [x] `prices` The price list and `computePrices.list`.
- [x] `plugins` The `compute` rights, the agents' tools, and Experiments, which
  suggests a place, rents once its plan is approved, and gives it back.
- [ ] `live` The first run on real accounts, with Saurav's go-ahead.

## Verification

- `cargo test -p nessa-compute -p nessa-lambda-client`: the rules against a provider in memory, an HTTP
  stand-in for Lambda, stand-in `ssh` and `node` programs, and the embedded
  client in real Node against an address that refuses it. Jobs run their real
  scripts in a real shell.
- `crates/nessa-compute/tests/fixtures/modal-calls.json` is what the gateway and
  the Modal client say to each other; both sides are tested against it.
- COMPUTE-024 and 025: `spec_compute_024_*` and `spec_compute_025_*` in
  `crates/nessa-compute/tests/boat.rs`, against an HTTP stand-in for Boat, and
  in `crates/nessa-gateway-machines/tests/compute/mod.rs`.
- COMPUTE-026: `spec_compute_026_*` in
  `crates/nessa-server/tests/composition/machine_tools.rs`, and eval story
  `verification/eval/desktop/stories/app-right-machines.ts`, where a plugin rents
  from the Lambda stand-in at the listed price and its agent looks at the machine.
- `cargo test -p nessa-gateway -p nessa-gateway-machines --lib compute`: accounts, the sweep and every
  method over a provider in memory.
- `verification/eval/desktop/stories/compute-rent-and-return.ts`: a running
  gateway with an encrypted vault, against an HTTP stand-in for Lambda named by
  `NESSA_COMPUTE_LAMBDA_API`.
- `verification/eval/desktop/stories/gateway-uses-the-outside-world.ts`: a
  running gateway renting at Boat, Modal and Lambda from
  [the outside world on one computer](../tooling/outside-world.md).
  `NESSA_COMPUTE_MODAL_NODE` names the program that runs Modal's client there,
  and `NESSA_SSH_PROGRAM` the one that reaches a Lambda machine.
- `vitest run src/desktop/settings/ui/rented-machines-rows.test.tsx
  src/desktop/settings/model/rented-machines.test.ts`: the rows in Settings.
- `verification/eval/desktop/stories/compute-settings.ts`: the same rows in a
  browser window, on a running gateway and the Lambda stand-in.
- `vitest run packages/modal-client`: Modal's real client over a stand-in for
  its server, and that the embedded file is what the source builds.
