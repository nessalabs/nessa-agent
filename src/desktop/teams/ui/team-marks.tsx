import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import type { AgentId } from "../../../onboarding/model/onboarding"
import { AgentMark } from "../../../onboarding/ui/agent-mark"
import { MarkTile } from "../../ui/mark-tile"
import type { TeamOwner } from "../model/owner"

const letters = new Intl.Segmenter(undefined, { granularity: "grapheme" })

function firstCharacter(name: string): string {
  const [first] = letters.segment(name.trim())
  return first?.segment.toLocaleUpperCase() ?? ""
}

export function TeamMark({ name, small }: { name: string; small?: boolean }) {
  return (
    <span
      className="teams-mark"
      data-size={small ? "small" : undefined}
      aria-hidden="true"
    >
      {firstCharacter(name)}
    </span>
  )
}

export function AgentTeamMark({ id, name }: { id: AgentId; name: string }) {
  return (
    <MarkTile>
      <AgentMark id={id} name={name} />
    </MarkTile>
  )
}

export function PersonMark({ id, name }: { id: string; name: string }) {
  return <RandomAvatar className="teams-person" seed={id} name={name} />
}

export function OwnerMark({ owner, name }: { owner: TeamOwner; name: string }) {
  return owner.kind === "person" ? (
    <PersonMark id={owner.id} name={name} />
  ) : (
    <TeamMark name={name} />
  )
}
