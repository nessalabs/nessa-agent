---
id: "sdk-runtime-stop-cancels-owned-work-and-confirms-process-cleanup"
title: "Turn Stop and attachment cleanup have different owners"
kind: "operation"
status: "mixed"
summary: "Turn Stop targets captured turns and owned descendants; attachment close owns process cleanup."
sourceRevision: "aa91831b5331d3461969f6a7be723a6d3325f29b"
parent: "sdk-runtime"
sources:
  - "src/conversation/adapters/store/slice.ts"
  - "crates/nessa-conversation/src/application/service/sending/mutation.rs"
  - "crates/nessa-conversation/tests/conversation/mutation_commands.rs"
  - "crates/nessa-conversation/src/application/provider_sessions.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/provider_sessions.rs"
  - "docs/adr/done/182-conversation-deletion.md"
  - "crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs"
  - "crates/nessa-acp/src/executions/worker.rs"
  - "crates/nessa-acp/src/process.rs"
  - "crates/nessa-acp/src/sessions/cleanup.rs"
  - "crates/nessa-agent-ports/src/agent_execution/providers/close.rs"
  - "crates/nessa-agent-ports/src/agent_execution/providers/reports.rs"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/ending/close.rs"
  - "crates/nessa-sdk/docs/agent_execution/transport.md"
  - "crates/nessa-acp/tests/acp/process.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/conformance/automatic_cleanup.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/conformance/local_cancellation.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/review_regressions/cleanup_audit.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/coordination/first_stop.rs"
  - "crates/nessa-conversation/tests/conversation/retirement.rs"
  - "crates/nessa-mcp/src/shell/application/service.rs"
  - "crates/nessa-mcp/src/shell/infrastructure/runner.rs"
  - "crates/nessa-mcp/tests/mcp/shutdown.rs"
  - "crates/nessa-mcp/tests/shell/infrastructure/runner.rs"
diagramLinks:
  Fenced: "sdk-cleanup"
---

# Turn Stop and attachment cleanup have different owners

Turn Stop targets a captured turn and, by default, unfinished owned descendant turns; attachment close fences work and owns process cleanup. A queued turn is withdrawn, an active turn uses provider cancellation, and a finished turn sends nothing. Turn Stop leaves attachments open. Archive only changes list visibility; closing a populated tab only detaches its view.

The cleanup chart below follows attachment close, including failure-driven cleanup, rather than the turn Stop command. Physical process cleanup, release of installed-runtime use and audit delivery are separate results. A repeated close can retry unfinished cleanup. Delete additionally asks the provider to dispose of its session and erases Nessa-owned data. A provider may archive or retain its record, so local erasure must not be presented as proof that every external copy was deleted.

```mermaid
stateDiagram-v2
    [*] --> Fenced: Attachment close / fence generation and work
    Fenced --> Draining: Seal controls / drain admitted answers
    Draining --> Teardown: Record cancellations, closure and finish / bounded cancel
    Teardown --> Checking: Close pipes, wait, terminate or kill / reap child
    Checking --> Retained: Process cleanup unconfirmed
    Retained --> Checking: Same-owner cleanup retry
    Checking --> PhysicallyReleased: Process tree gone
    PhysicallyReleased --> Retained: Durable executable-use release still pending
    PhysicallyReleased --> ReleaseConfirmed: Directory and executable-use release confirmed
    ReleaseConfirmed --> ReleaseEligible: Retain close result including audit failure
    ReleaseEligible --> ResourcesReleased: Gateway retires confirmed owner and releases eligible holds
    ReleaseEligible --> CloseFailed: Hold release fails / retain close and release errors
    ResourcesReleased --> CloseAcknowledged: Close and release both acknowledged
    ResourcesReleased --> CloseFailed: Audit or completion failed despite confirmed release
    note right of PhysicallyReleased
        Physical release cannot erase audit failure.
        Turn Stop and populated-tab detachment do not request this close.
    end note
```

A cleanup record can fail after physical release is confirmed. The gateway then retires that owner and attempts eligible image-hold release while returning the failure. Audit success is not a prerequisite for physical release or slot retirement. A proven-empty idle tab has a separate automatic-close exception; ordinary populated-tab detachment only removes the view.

## Turn cancellation and ownership

[The command owner](../../../../../crates/nessa-conversation/src/application/service/sending/mutation.rs) checks the exact turn and saves its attempt before effects. [Agent cancellation](../../../../../crates/nessa-agent-engine/src/agent_execution/agents/agent.rs) accepts only the active turn on a capable attached provider. Moving from queue to execution is retried within a bounded wait; a concurrent close is answered from the turn's eventual final state. A saved attempted Stop without a terminal receipt stays interrupted after restart and is not sent again.

The SDK's [parent and child close settlement](../README.md#parent-and-child-close-settlement) is a separate ownership lifecycle. Product parent Stop has now landed in [PR #981](https://github.com/nessalabs/nessa-agent/pull/981): by default it captures unfinished owned descendant turns and uses durable exact Stop bindings. It does not seal those lifetimes or close their attachments. The [turn Stop flow](../../desktop/chat/stop-active-and-queued-work.md#owned-descendants) owns the current selection, recovery and opt-out rules. This 2026-11-02 correction reviewed the product Stop boundary only; the remaining process-cleanup sections retain their existing evidence.

## Confirming the process group

`ProcessScope` closes the child's stdin, waits out `shutdown_grace`, then
`SIGTERM` and `SIGKILL`, each followed by at most `kill_timeout`. Those bounds
are real time. They are not what made macOS CI report `CleanupUncertain` on a
harness that had already answered and then exited on EOF: a cooperative exit
is reaped in well under `kill_timeout`, and `SIGKILL` does not wait for the
child to be scheduled. The shared fixture keeps `kill_timeout` at two seconds
because that wait is the escalation for a process that survives `SIGTERM`, not
a slack factor for a slow runner.

A `kill` or `waitpid` result is a verdict only when it says the group was
signalled or that it is gone (`ESRCH` after the leader is reaped). Anything
else keeps the same budget.

| Call | Result | Verdict | Next |
| --- | --- | --- | --- |
| `kill` | 0 | delivered | wait for `ESRCH` or the budget |
| `kill` | `ESRCH` | group already empty | reap; not a failure |
| `kill` | `EPERM` | no verdict (macOS: exiting or unreaped leader; otherwise a real refusal) | keep waiting; `CleanupUncertain` only if `ESRCH` never arrives |
| `kill` | `EINTR` | no verdict (macOS `kill(2)` when a caught signal interrupts the call) | retry, then the same as no verdict; not a failure |
| `kill` | anything else | cannot tell | `CleanupUncertain` |
| `waitpid` | exited or still running | observed | probe the group |
| `waitpid` | `EINTR` | no verdict | keep polling inside the same budget |
| `waitpid` | anything else | cannot tell | this phase is not confirmed |
| probe `kill(0)` | 0 | a member exists | keep polling |
| probe `kill(0)` | `ESRCH` | gone | confirmed |
| probe `kill(0)` | `EPERM`, `EINTR`, or anything else | no verdict | keep polling until the budget |

On Windows the group is a job object
([how](../../gateway/agent-accounts.md#process-groups-on-windows)). Closing stdin
is the only polite request there; after `shutdown_grace` the job is ended, and it
is gone once it counts no process.

Held by `process::tests` in `nessa-acp`: `an_interrupted_group_kill_retries_then_returns_the_verdict` (the injected signal: interrupt then absence, a refusal asked once, and sixteen interrupts), `an_interrupted_group_signal_is_not_a_cleanup_failure`, `a_group_probe_classifies_delivery_refusal_and_absence`, `an_interrupted_reap_keeps_the_same_cleanup_budget`, `signalling_an_exited_unreaped_group_is_not_a_cleanup_failure` (the macOS zombie), and `a_group_that_refuses_signals_is_never_confirmed_gone`.

## Linux container acceptance (#630)

Linux cleanup requires an init that reaps adopted descendants: use Docker
`--init`, or launch the owning process under `tini -s --`. A non-reaping PID 1
can retain a killed descendant as a zombie, so process-group absence remains
unconfirmed and private directories remain owned. The SDK does not enable a
process-global subreaper or treat a zombie as an absent group.

The opt-in [container harness](../../../../../scripts/process-cleanup/README.md)
uses the same explicitly selected SDK library test executable and fixture mounts
in four disposable PID namespaces. Its orderings are specified before the harness:

| Ordering | Required observation | Evidence test |
| --- | --- | --- |
| Directory test exits under non-reaping PID 1; inspect before PID 1 exits | One failed test, selected-test panic caused by `CleanupUncertain`, new PPID-1 zombie, retained private directory | negative directory acceptance; missing-zombie and wrong-failure unit cases |
| ACP TERM-resistant parent creates child before `running`; close kills group; inspect after test exits | One failed test, selected-test panic caused by `CleanupUncertain`, new PPID-1 zombie | negative ACP acceptance |
| Either test runs with Docker `--init`; init adopts and reaps descendants before inspection | One passing test, no new orphan zombie, no retained private directory | both positive acceptances; zero-test and positive-failure unit cases |
| Image inspection is interrupted, or timeout, repeated interrupt, malformed/missing proof, validation or Docker failure occurs during a scenario | Harness fails; inspection receives cancellation; required identities, flags and metadata are validated; diagnostics recorded before validation/removal; removal attempted independently of cancelled work | orchestration removal-on-interrupt, rejected-evidence and failure tests |

Acceptance publication has one owner, after independent container removal:

| Ordering | Publisher result | Evidence test |
| --- | --- | --- |
| Docker output splits a UTF-8 character across chunks, contains malformed bytes, or crosses the retained-output budget | One bounded capture owner preserves incremental decoding and retains at most 128 KiB of diagnostic UTF-8 bytes per stream; overflow rejects | multibyte boundary, split Unicode and malformed-output tests |
| Selected test panics for another cause; unrelated output mentions `CleanupUncertain` | Reject; the selected panic header and following unwrap error must establish the cause | incidental-token/wrong-panic tests |
| Interrupt arrives during successful removal, before acceptance is written | Retain diagnostics with `accepted: false`; fail the run | last-removal interrupt test |
| Interrupt arrives while the acceptance record is being written | Publisher observes cancellation after the write, replaces that entry with rejected diagnostics and fails the run | final-write interrupt test |
| Acceptance write fails | Publisher fails; captured diagnostics remain unaccepted | acceptance-write failure test |
| Publication checks finish before a later interrupt | Confirm that scenario; overall acceptance requires four confirmed entries and a successful harness exit | complete orchestration and real four-case acceptance |

This diagram illustrates the table with the harness's actual functions:

```mermaid
sequenceDiagram
    participant Check as checkContainers
    participant Scenario as runScenario
    participant Docker
    participant Publisher as publishAcceptance
    participant Evidence as acceptance.json
    Check->>Scenario: Run exact test in fresh container
    Scenario->>Evidence: Capture proof with accepted false
    Scenario->>Scenario: Validate proof and selected panic cause
    Scenario->>Docker: rm --force independently of cancellation
    Docker-->>Scenario: Removal completes
    Scenario-->>Check: Validated proof
    Check->>Publisher: Proof and AbortSignal
    alt Cancellation observed before acceptance
        Publisher->>Evidence: Rejected diagnostics
        Publisher-->>Check: Fail run
    else Publication begins
        Publisher->>Evidence: Await accepted record write
        alt Cancellation observed after write
            Publisher->>Evidence: Replace entry with rejected diagnostics
            Publisher-->>Check: Fail run
        else Publication checks complete
            Publisher-->>Check: Scenario confirmed
        end
    end
```

The harness supervisor waits only for its direct test process. Inspection occurs
while that supervisor remains alive; container removal then destroys the disposable
PID namespace, including its intentionally unreaped zombies.

## Further reading

[Source](../../../../../src/conversation/adapters/store/slice.ts) · [Related source](../../../../../crates/nessa-conversation/src/application/provider_sessions.rs) · [Related tests](../../../../../crates/nessa-acp/tests/acp/process.rs)

## Model coverage

Shared owner model: [sdk-cleanup](../cleanup.md). Fence admission, retire owners, and separate physical release from audit and finalization.

Whole parent/child lifetime coordination is separately modeled in sdk-ownership; OS process termination is not proven. This relationship applies only to the stated scope, not every step of this journey. This scoped mapping retains earlier source checkpoints and is not executed implementation-test evidence.
