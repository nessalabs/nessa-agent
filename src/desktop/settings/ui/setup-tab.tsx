import { useState } from "react"
import { replayOnboarding } from "../../../host"
import { Group, Row, RowAction } from "./settings-controls"

export function SetupTab() {
  const [state, setState] = useState<"idle" | "opening" | "failed">("idle")
  const replay = () => {
    setState("opening")
    replayOnboarding().then(
      () => setState("idle"),
      () => setState("failed"),
    )
  }
  return (
    <Group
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
