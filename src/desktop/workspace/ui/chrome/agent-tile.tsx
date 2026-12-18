import { memo } from "react"
import { AppFace } from "../../../ui/app-face/app-face"
import { agentOf, type ModelRef } from "../../model/workspace-index"

export const AgentTile = memo(function AgentTile({
  model,
  size = 20,
}: {
  model: ModelRef
  size?: number
}) {
  return (
    <AppFace
      face={{ kind: "agent", agent: agentOf(model) }}
      size={Math.round(size * 0.8)}
    />
  )
})
