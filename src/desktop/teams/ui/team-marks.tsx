import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import type { TeamOwner } from "../model/owner"

export function TeamMark({ name, small }: { name: string; small?: boolean }) {
  return (
    <span
      className="teams-mark"
      data-size={small ? "small" : undefined}
      aria-hidden="true"
    >
      {[...name.trim()][0]?.toLocaleUpperCase() ?? ""}
    </span>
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
