import { memo } from "react"
import { AppFace, listFaceSize, tileSide } from "../../../ui/app-face/app-face"
import { agentOf, type ModelRef } from "../../model/workspace-index"

export function agentTileSide(size: number): number {
  return tileSide(listFaceSize(size))
}

export const AgentTile = memo(function AgentTile({
  model,
  size = 20,
}: {
  model: ModelRef
  size?: number
}) {
  return (
    <AppFace face={{ kind: "agent", agent: agentOf(model) }} size={listFaceSize(size)} />
  )
})
