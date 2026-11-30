import { RandomAvatar } from "@nessa-ui/react/random-avatar"

export function ThreadAvatar({
  sessionId,
  name,
  className = "issue-avatar",
  working = false,
}: {
  sessionId: string
  name: string
  className?: string
  working?: boolean
}) {
  return (
    <RandomAvatar
      className={className}
      seed={sessionId}
      name={name}
      data-working={working || undefined}
    />
  )
}
