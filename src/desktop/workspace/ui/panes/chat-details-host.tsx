import { Suspense, useState, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { closeChatDetails } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import type { ChatDetailsCard } from "./chat-details-card"

type Props = ComponentProps<typeof ChatDetailsCard>

export const chatDetailsSurface = lazySurface<Props>("Chat details", () =>
  import("./chat-details-card").then((module) => ({ default: module.ChatDetailsCard })),
)

export function ChatDetailsHost(props: Props) {
  const dispatch = useWorkspaceDispatch()
  const [opened, setOpened] = useState(false)
  if (props.card && !opened) setOpened(true)
  const leaving = opened && chatDetailsSurface.load().kind === "ready"
  if (!props.card && !leaving) return null
  return (
    <SurfaceBoundary place="overlay" onClose={() => dispatch(closeChatDetails())}>
      <Suspense fallback={null}>
        <chatDetailsSurface.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}
