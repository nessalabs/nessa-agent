import { useState } from "react"
import { hasNativeHost, replayOnboarding } from "../../../host"
import { Group, ItemRow, Row, RowAction } from "./settings-controls"

export function SetupTab() {
  const [state, setState] = useState<"idle" | "opening" | "failed">("idle")
  if (!hasNativeHost())
    return (
      <Group title="Setup">
        <ItemRow
          setting="replay-onboarding"
          label="Replay onboarding"
          detail="Setup can be replayed in the Nessa app."
          unavailable
        />
      </Group>
    )
  const replay = () => {
    setState("opening")
    replayOnboarding().then(
      () => setState("idle"),
      () => setState("failed"),
    )
  }
  return (
    <Group
      title="Setup"
      note={state === "failed" ? "Setup did not open. Try again in a moment." : undefined}
    >
      <Row id="replay-onboarding">
        <RowAction disabled={state === "opening"} onClick={replay}>
          Replay
        </RowAction>
      </Row>
    </Group>
  )
}
