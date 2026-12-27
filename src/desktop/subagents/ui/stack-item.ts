import type { AvatarStackItem } from "@nessa-ui/react/avatar-stack"
import type { Subagent } from "../model/subagent"

export function stackItem(subagent: Subagent): AvatarStackItem {
  const working = subagent.lifecycle === "open" && subagent.activity === "working"
  return {
    seed: subagent.seed,
    name: working ? `${subagent.name}, working` : subagent.name,
    busy: working,
  }
}
