---
id: sdk-agent-start-stderr
title: Keep what an agent printed when it dies at start
kind: statechart
status: implemented
summary: "One drain task reads a local agent's stderr for the life of the
  process. Until initialize answers it keeps a bounded tail; then it drops the
  tail and throws later bytes away. When the agent leaves before initialize
  answers, the worker waits for the end of stderr and the exit status at most a
  short window, and logs the tail once, with the launch's environment values
  masked; at the start deadline it logs at once; other failures log nothing."
parent: sdk
sources:
  - crates/nessa-sdk/src/infrastructure/process.rs
  - crates/nessa-sdk/src/infrastructure/start_stderr.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/deletion.rs
  - crates/nessa-sdk/src/infrastructure/harness_process.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/AgentStartStderr.tla
  config: tla/services/sdk/AgentStartStderr.cfg
  steps:
    Init: The process was just spawned; nothing written, nothing kept.
    Write: The agent writes to stderr; the pipe holds at most PipeCap unread chunks.
    Drain: The drain task reads a chunk and keeps it in the tail while the start is
      not answered.
    ReadEnd: The agent has exited and every byte was read; stderr reads its end.
    Exit: The agent process exits.
    Answer: initialize answers; the tail is dropped.
    StdoutClosed: initialize fails because stdout closed after the agent exited.
    StartDeadline: initialize fails at its deadline; nothing more is waited for, and
      the agent is killed.
    WindowPasses: The short wait for the end of stderr passes.
    Log: The worker logs the tail it holds, once.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T13:57:30.030Z
  config: tla/services/sdk/AgentStartStderr.cfg
  modelDigest: ee166561a62306d674eca75b32e0b4f85c66b1036d754c22a21fe97ce581ee15
  states: 77
  held:
    - TypeOK
    - NothingKeptAfterAnswer
    - LogOnlyAfterFailure
    - LogHasEverythingWritten
    - DrainNeverStops
  broke: []
  unchecked: []
---
An agent that dies before it answers `initialize` usually says why on stderr:
a nested sandbox refused, a launcher could not find its tool, a config file
did not parse. Nessa keeps the last part of that text and writes it to the
gateway log, so whoever runs the gateway can read the cause (HOSTRT-043).

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Keeping: spawn / drain task reads stderr into a 2 KiB tail
    Keeping --> Discarding: initialize answers / tail dropped
    Keeping --> Waiting: initialize fails (stdout closed)
    Keeping --> Logged: start deadline / log what is held, agent killed after
    Waiting --> Logged: stderr ended / log tail, masked
    Waiting --> Logged: window passed / log what is held
    Discarding --> [*]: process ends
    Logged --> [*]
    class Keeping working
    class Discarding done
    class Waiting working
    class Logged done
~~~

The drain task never stops reading while the process lives, also after the
start: a pipe nobody reads fills up and blocks the agent's next write to
stderr. After the start it keeps nothing, because a running agent's stderr may
carry prompts, paths or tokens and nothing reads it.

When the start deadline passes, the agent is still running, so Nessa does not
wait for stderr to end: it logs what it holds at once, and the agent is killed
after.

The tail never reaches the wire: agent output is transport text, which stays
out of refusals by design. Before it is logged, each value of the launch's own
environment that is 8 bytes or longer is replaced by `$NAME`, so a key passed
in the environment is not written out, and a path under `HOME` still reads as
`$HOME/...`.

| Rule | Invariant |
| --- | --- |
| HOSTRT-043 Nothing of stderr is kept once initialize answered | `NothingKeptAfterAnswer` |
| HOSTRT-043 The tail is logged only for a start that failed, and once | `LogOnlyAfterFailure` |
| HOSTRT-043 A tail logged before the window passed holds the last of everything the agent wrote | `LogHasEverythingWritten` |
| HOSTRT-043 stderr is read for the whole life of the process | `DrainNeverStops` |

Negative controls: keeping the tail after the answer (`DropOnAnswer` off)
breaks `NothingKeptAfterAnswer`; stopping the drain after the answer
(`DrainAfterAnswer` off) breaks `DrainNeverStops`; logging as soon as the
start fails (`WaitForEnd` off) breaks `LogHasEverythingWritten`.

Only a conversation start logs. Any other `initialize` failure (a close the
caller asked for, a protocol fault, a refused version) logs nothing, because
the agent is still there and its stderr says nothing about the refusal. A
process started only to delete a session drops its tail once `initialize`
answers and logs nothing. A harness started here for a binding elsewhere
(`SupervisedHarness`) drops it at once; a harness a host started
(`ProcessScope::remote`) has no stderr here.

Masking works on the bytes as printed: every place a value occurs is found,
places that overlap are joined and written as the names of the values in
them. Once a masked value could have been cut at the front, the first bytes,
as many as the longest masked value, are dropped, and the tail starts at the
next line after them where there is one. An ending that is the start of any
masked value, as when the agent is still writing it, is dropped too, even a
single byte. The result is held to the last 2 KiB.

Values Nessa did not put in the launch
environment, such as a key the agent read from a file and printed, are logged
as printed. When the process scope ends, the drain task stops; a descendant
that left the process group and still writes to stderr then gets a broken
pipe, where it used to write to nothing.
