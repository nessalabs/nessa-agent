# Feature: A background job comes back after a crash

## User intent

Saurav, 2027-01-02, about what the audit of Nessa's threads found: "alright lets batch
these things in related issues". The audit made one background job crash. It never ran
again, while everything beside it went on. For scheduled messages that means they stop
going out, and for the sweep of cloud machines that they may keep running and cost money.
Issue: [#3519](https://github.com/nessalabs/nessa-agent/issues/3519).

The gateway's jobs are started once, by the `Scheduler` of its
[leader](../../../docs/state/services/gateway/deployment-leader.md). A job already tries
again after an ordinary error. This feature is about the crash, a panic in its code.

## Requirements

- **KEPTJOB-001**: A job that runs for as long as the gateway leads is started again after a crash. It starts afresh with its own handles, and the jobs beside it don't notice.
  Required scenarios: a-crashed-run-starts-again, a-crash-before-the-first-wait-starts-again, a-kept-job-runs-again-beside-the-others
- **KEPTJOB-002**: The first wait is a second. Each crash in a row doubles it, up to a minute. A run that lasted a minute starts the count again. The log has the job's name, what the crash said, how many came in a row, and when it starts again.
  Required scenarios: each-wait-is-longer-up-to-a-minute, a-healthy-run-forgets-earlier-crashes
- **KEPTJOB-003**: A job that ends by itself stays ended. When the gateway's term ends, a job ends with it, also one that waits to start again, and none starts after that.
  Required scenarios: the-end-of-the-term-ends-a-kept-job, a-kept-job-that-ends-by-itself-stays-ended
- **KEPTJOB-004**: Work that has to succeed once is tried again after an error, with the same waits, until it does.
  Required scenarios: an-error-is-tried-again-until-it-works
- **KEPTJOB-005**: Where a job works through a list, a crash on one item is that item's alone. The item is let go and tried again later, and the others are done. This holds for scheduled messages, for chats whose turn is owed a retry, for each cloud whose machines are swept, for chats and threads on other machines, for issue notes and briefs, and for pages that follow a document.
  Required scenarios: a-delivery-that-crashed-is-let-go-and-sent-later, a-crash-on-one-chat-keeps-every-retry, a-sweep-that-crashed-on-one-cloud-goes-on, a-crash-on-one-copy-is-over-at-the-next-look, a-note-that-crashes-is-put-off-and-the-next-is-done, a-crash-while-telling-waits-before-the-next-try
- **KEPTJOB-006**: What the last run left unfinished is taken up at start, and tried again until that works. Background tasks are open for new work once the gateway knows what was left, so one record that can't be saved yet doesn't close them for every chat.
  Required scenarios: one-failed-save-at-start-leaves-background-tasks-on, one-crash-at-start-leaves-background-tasks-on, a-chat-stopped-before-the-retry-gets-no-result
- **KEPTJOB-007**: A sync of an issue source that crashes ends like one that failed: it no longer shows as syncing, and the next one runs.
  Required scenarios: a-crashed-sync-ends-and-the-next-one-runs

## Plan

Two parts, each with one owner:

- `nessa_timer::again` owns the waits and the two ways to do work again: `keep_running` after a
  crash, `until_done` after an error, and `contained` for one item of many. It knows no scheduler, so the Mac app can use it too.
- `Scheduler` has two kinds of job. `once` runs one once. `keep` makes and runs it again after a
  crash. `each_run` gives each run its own copy of what the job works with. Every job of the
  gateway is kept. `once` is named for what it does, so a job that must go on isn't handed to it
  by habit.
- A job whose place must outlive a crash keeps it beside the runs: where the company directory was
  read up to, and what each phone was told.

| While | Happens | Then |
| --- | --- | --- |
| running | it ends by itself | ended, for good |
| running | it crashes | waits, longer after each crash in a row |
| waiting | the wait is over | running, made afresh |
| running or waiting | the term ends | dropped where it is, never started again |
| not started | the term has ended | never runs |

A wait costs one timer. A job costs O(1) memory beside what it holds.

## Limits

- A crash that comes back at once, such as one from a damaged row, comes back each minute. The job
  then does what it can before the crash, and the log says so each time.
- What a crashed run was in the middle of is that job's own to find again. A job that keeps it only in
  memory contains the crash instead (KEPTJOB-005).
- In the other jobs that go through a list, an item that always crashes keeps the ones after it from
  their turn.
- A deleted chat that can't be fully erased at start is tried three times, then at the next start, as before.
- A job that hangs is not noticed. Only a crash is.

## Verification

- KEPTJOB-001, 002 and 004: `crates/nessa-timer/src/again/tests.rs`, on a paused clock.
- KEPTJOB-001 and 003: `crates/nessa-deployment/src/infrastructure/term_tasks.rs`.
- KEPTJOB-006: `crates/nessa-conversation/tests/conversation/background_tasks.rs`.
- KEPTJOB-007: `crates/nessa-issues/tests/application/sync.rs`.
- KEPTJOB-005: `crates/nessa-conversation/tests/conversation/scheduled_messages.rs` and
  `resumption.rs` beside it, `compute/mod.rs` and `telling_phones.rs` in
  `crates/nessa-gateway-machines/tests`, `crates/nessa-away/tests/away/chats.rs`, and
  `crates/nessa-server/tests/composition/issue_notes.rs`. Chat moves, handovers, linked folders,
  issue briefs and followed pages are contained in the same way, held by review and not by a test.
