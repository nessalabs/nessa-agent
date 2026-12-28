import type { ReactNode } from "react"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import { MenuItem } from "../../../ui/menu"
import { askOrEnd, askToHandOff } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectHandover, selectMayHandOff } from "../../adapters/store/selectors"
import { wishFor, wishText, type HandoverWish } from "../../model/handover"

const wishIcons: Record<HandoverWish, DesktopIconRole> = {
  cancel: "close",
  take_back: "handBack",
  hand_back: "handBack",
}

export function HandoverItems({
  sessionId,
  children,
}: {
  sessionId: string
  children?: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const handover = useWorkspaceSelector((state) => selectHandover(state, sessionId))
  const isOffered = useWorkspaceSelector((state) => selectMayHandOff(state, sessionId))
  const wish = handover ? wishFor(handover) : null
  if (handover && wish)
    return (
      <>
        <MenuItem
          data-handover-wish={wish}
          onSelect={() => dispatch(askOrEnd({ sessionId, wish }))}
        >
          <DesktopIcon name={wishIcons[wish]} />
          {wishText(wish, handover.username)}
        </MenuItem>
        {children}
      </>
    )
  if (!isOffered) return null
  return (
    <>
      <MenuItem
        data-hand-off=""
        onSelect={() => dispatch(askToHandOff({ sessionId, asks: "hand-off" }))}
      >
        <DesktopIcon name="handOff" />
        Hand off…
      </MenuItem>
      {children}
    </>
  )
}
