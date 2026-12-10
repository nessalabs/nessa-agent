---
id: "host-startup-save-provider-credentials-and-download-a-runtime"
title: "save provider credentials and download a runtime"
kind: "operation"
status: "implemented"
summary: "A provider API key lets an external agent authenticate; it is
  different from the token used to access Nessa's gateway."
parent: "host-startup"
sources:
  - "protocol/defaults/agent-credentials.json"
  - "src/composition/browser-gate.tsx"
  - "src/onboarding/ui/agent-api-key-form.tsx"
  - "src/onboarding/ui/agent-api-key-form.test.tsx"
  - "src/onboarding/ui/onboarding-credential-save.test.tsx"
  - "src-tauri/src/agent_credentials/infrastructure/commands.rs"
  - "src-tauri/src/agent_credentials/application/save_api_key.rs"
  - "src-tauri/src/agent_credentials/infrastructure/macos.rs"
  - "src-tauri/src/agent_credentials/infrastructure/unsupported.rs"
diagramLinks:
  Download: gateway-agent-runtime-status
model:
  spec: tla/services/host/startup/CredentialSave.tla
  config: tla/services/host/startup/CredentialSave.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:32.128Z
  config: tla/services/host/startup/CredentialSave.cfg
  modelDigest: 8076cfdf4b9e0b6aa25c34057d1ab2df087747af73186785f3c8355bb294b752
  states: 13
  held:
    - IntentBeforeEffect
    - HonestAcknowledgement
  broke: []
  unchecked: []
---
# save provider credentials and download a runtime

A provider API key lets an external agent authenticate; it is different from the token used to access Nessa's gateway. Native setup can save Claude and OpenCode keys on macOS. Codex sign-in remains external, and the other native secure-store adapter is unavailable.

Nessa records intent before writing. A failed intent record prevents the save. If the key was written but the outcome record fails, it remains saved with a warning. An uncertain write is not proof that nothing changed. Finding the agent's program is a separate owner; a found program is not signed in by saving a key.

```mermaid
stateDiagram-v2
    [*] --> EditingKey
    EditingKey --> Admitting: Save [Claude or OpenCode]
    Admitting --> Refused: Caller or canonical target refused
    Admitting --> RecordingIntent: Target admitted
    RecordingIntent --> Refused: Intent audit unavailable
    RecordingIntent --> Validating: Intent acknowledged
    Validating --> Refused: Candidate invalid
    Validating --> WritingKey: Candidate valid
    WritingKey --> RecordingOutcome: Store reports outcome
    RecordingOutcome --> Saved: Write confirmed [audit acknowledged]
    RecordingOutcome --> SavedAuditFailed: Write confirmed [audit failed]
    RecordingOutcome --> Uncertain: Store completion unconfirmed
    RecordingOutcome --> Refused: Write refused
    Saved --> Refreshing: Clear key / check readiness
    SavedAuditFailed --> Refreshing: Clear key / check readiness
    Refreshing --> Saved: Current report received
    Refreshing --> RefreshFailed: Refresh unavailable
    RefreshFailed --> Refreshing: Check again
    Refused --> EditingKey: Edit candidate
    Uncertain --> EditingKey: Person decides after checking sign-in
    note right of WritingKey
        API key save only; download uses the
        authenticated installation command separately.
        Non-macOS secure store is unavailable.
    end note
```

## Runtime ownership

Nessa is moving from downloading a pinned runtime to using the agent program installed on the gateway's computer ([#2109](https://github.com/nessalabs/nessa-agent/issues/2109)). Open the runtime status page for how each agent's program is found, checked and re-checked. Saving a key does not find or sign in the program.

```mermaid
flowchart LR
    Download[Find and check the agent's program]
```

## Further reading

[Source](../../../../../protocol/defaults/agent-credentials.json) · [Related source](../../../../../src/composition/browser-gate.tsx) · [Related tests](../../../../../src/onboarding/ui/agent-api-key-form.test.tsx)

## Bounded rule model

Owns target agreement, intent-before-store ordering and independent outcome acknowledgement. Uncertain is not refusal or confirmed write. The agent's program has its separate owner model. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `src-tauri/src/agent_credentials/application/save_api_key.rs`.
