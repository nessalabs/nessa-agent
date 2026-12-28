---
id: "host-startup-complete-setup-choose-an-agent-and-learn-the-shortcut"
title: "complete setup, choose an agent, and learn the shortcut"
kind: "statechart"
status: "implemented"
summary: "Setup walks through welcome, agent choice and the summon shortcut,
  then linger on Linux, before finishing."
parent: "host-startup"
sources:
  - "src/onboarding/model/onboarding.ts"
  - "src/onboarding/model/onboarding.test.ts"
  - "src/onboarding/ui/use-onboarding.ts"
  - "src/onboarding/model/linger.ts"
  - "src/onboarding/ui/onboarding.tsx"
  - "src-tauri/src/linger/domain/show.rs"
  - "src/onboarding/ui/use-onboarding-startup.test.ts"
  - "src/onboarding/application/readiness-check.ts"
  - "src/onboarding/application/readiness-check.test.ts"
  - "src/onboarding/adapters/agents.ts"
  - "src/onboarding/adapters/agents.test.ts"
  - "crates/nessa-gateway/src/server/entrypoint/agents.rs"
  - "crates/nessa-gateway/tests/server/agents.rs"
  - "crates/nessa-gateway-machines/tests/agents/readiness_cache.rs"
  - "src/onboarding/application/setup-handoff.ts"
  - "src/onboarding/application/setup-recovery.ts"
  - "src-tauri/src/panel.rs"
  - "src/onboarding/ui/setup-handover.test.ts"
  - "src/onboarding/ui/use-setup-handoff.test.ts"
  - "src/composition/dependencies.ts"
diagramLinks: {}
model:
  spec: tla/services/host/startup/OnboardingChoice.tla
  config: tla/services/host/startup/OnboardingChoice.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-28T20:01:08.612Z
  config: tla/services/host/startup/OnboardingChoice.cfg
  modelDigest: e0aea2cb595e1fae3cde45ace024920d1c664ef1add39e52545f8c8ab091179d
  states: 17
  held:
    - PickerHoldsNoRuledOutChoice
    - SummonNeedsAChoiceThatStood
    - CompletionHasChoice
  broke: []
  unchecked: []
---
# complete setup, choose an agent, and learn the shortcut

Setup walks through welcome, agent choice and the summon shortcut before finishing. On Linux, when the host's linger read is not `not-applicable`, the shortcut is followed by the linger step. The claim on that step is logind's read. Claude and Codex are offered from the first frame, from the list built into the app, and either can be chosen while Nessa is still starting. Once a report arrives, only an agent reported as ready can be selected.

Ready means the probe found the required installation, configuration and authentication for that agent. Missing installation, missing configuration, missing sign-in and an unknown result remain different states. A fresh report can invalidate a choice while the picker is open. When the first report rules out a choice made before it, the shortcut or linger step returns to the picker, which says what that agent needs. A choice a report already confirmed is not taken back past the picker. Finishing before any report keeps the choice.

If the gateway cannot start, the picker and the shortcut step give way to "Nessa can’t start" with Try again, and the art on the right. Try again asks the host to start the gateway; as soon as the host reports starting, the same step is back, with the agents offered at once.

Finishing saves the chosen agent; a save or window-close failure offers recovery instead of claiming setup completed.

```mermaid
stateDiagram-v2
    [*] --> Setup
    state Setup {
        [*] --> Welcome
        Welcome --> AgentPicker: Continue
        AgentPicker --> SummonLesson: Continue [agent selected]
        SummonLesson --> AgentPicker: First report rules the choice out
        AgentPicker --> CannotStart: Gateway failed
        SummonLesson --> CannotStart: Gateway failed
        CannotStart --> AgentPicker: Starting again [failed there]
        CannotStart --> SummonLesson: Starting again [failed there]
        SummonLesson --> Linger: Finish [host did not say not-applicable]
        SummonLesson --> Done: Finish [not-applicable]
        Linger --> Done: Continue
        note right of Linger
            The claim is logind's Linger read.
            A method reply is not the screen.
        end note
    }
    Done --> ShowingPanel: Request handoff
    Setup --> ShowingPanel: Dismiss [completion false]
    ShowingPanel --> PanelUnavailable: Show failed
    PanelUnavailable --> ShowingPanel: Try again
    ShowingPanel --> RecordingCompletion: Shown [completed]
    ShowingPanel --> ClosingSetup: Shown [dismissed]
    RecordingCompletion --> ClosingSetup: Write acknowledged
    RecordingCompletion --> SaveFailed: Write failed
    SaveFailed --> RecordingCompletion: Save again / record only
    ClosingSetup --> Closed: Close acknowledged
    ClosingSetup --> CloseFailed: Close failed
    CloseFailed --> ClosingSetup: Close this window
    note right of AgentPicker
        Readiness check is a separate activity.
        New report can invalidate selection here.
        Past this step only the first report
        can take the selection back.
    end note
```

## Further reading

[Source](../../../../../src/onboarding/model/onboarding.ts) · [Related source](../../../../../src/onboarding/ui/use-onboarding.ts) · [Related tests](../../../../../src/onboarding/model/onboarding.test.ts)

## Bounded rule model

Owns which choice may stand before and after a report, the return from the shortcut step when the first report rules an early choice out, a gateway restart clearing the report, and completion versus dismissal. The screen for a gateway that cannot start, shortcut visibility lesson, Linux linger, persistence handoff and fresh final readiness probes are excluded. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `src/onboarding/model/onboarding.ts`.
