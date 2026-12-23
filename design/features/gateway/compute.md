# Compute: GPU machines rented from Modal and Lambda

## User intent

Saurav: "add clients in nessa for modal and lambda ai such that we can spin up
GPU clusters and run experiments there as needed nessa can provide these for
our own usecase or for experiments later [...] lets add those two for now see
if they have their own clients then we can use that"
([#2595](https://github.com/nessalabs/nessa-agent/issues/2595)).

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
  no such thing, so `stop_expired` ends them; the gateway has to call it
  regularly before it offers Lambda to anyone. The sweep takes no turn: it names
  exact machines, so a long start cannot hold it up.
- **A group starts whole or not at all.** A failure stops what this start
  started. Machines that ran before it are kept.
- **The record comes before the money, and never keeps a machine running.** A
  start that cannot be recorded does not start. A stop goes ahead even when the
  record fails, and then says so.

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
  Required scenarios: nothing-starts-unrecorded-and-nothing-stays-up-for-a-record, a-stop-that-could-not-look-is-recorded, commands-and-jobs-are-recorded-with-who-asked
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

## Not known until a real account is used

No test here talks to either provider and no machine was rented. The first
live run, which costs money and needs Saurav's keys, has to check:

- whether both providers take these tag names and values;
- which status names a machine has while it starts and stops;
- how long a stopped Modal machine holds its name;
- whether a job keeps running at Modal after the call that started it ends;
- the private address between Modal machines, which needs a region;
- which of Modal's GPU counts an account may use.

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

## Plan

- [x] `pieces` Groups, commands, jobs and the audit events (`crates/nessa-compute`).
- [x] `modal` The bundled client (`packages/modal-client`) and its adapter.
- [x] `lambda` The API client (`crates/nessa-lambda-client`) and the SSH adapter.
- [ ] `gateway` The keys in the vault, the gateway methods with their Cedar
  actions, the record of an account being connected, the sweep, and the evaluation check of a conversation or person that
  uses them. Until this lands nothing in Nessa calls the crate.
- [ ] `live` The first run on real accounts, with Saurav's go-ahead.

## Verification

- `cargo test -p nessa-compute -p nessa-lambda-client`: the rules against a provider in memory, an HTTP
  stand-in for Lambda, stand-in `ssh` and `node` programs, and the embedded
  client in real Node against an address that refuses it. Jobs run their real
  scripts in a real shell.
- `crates/nessa-compute/tests/fixtures/modal-calls.json` is what the gateway and
  the Modal client say to each other; both sides are tested against it.
- `vitest run packages/modal-client`: Modal's real client over a stand-in for
  its server, and that the embedded file is what the source builds.
