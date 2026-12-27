import type { ComponentProps } from "react"
import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectHandover } from "../../adapters/store/selectors"
import { standing } from "../../model/handover"
import { CloudSign } from "./cloud-sign"

export function ChatSign({ sessionId, className }: ComponentProps<typeof CloudSign>) {
  const handover = useWorkspaceSelector((state) => selectHandover(state, sessionId))
  if (!handover) return <CloudSign sessionId={sessionId} className={className} />
  return (
    <DesktopIcon
      name={handover.side === "given" ? "handOff" : "handBack"}
      size={13}
      className={className}
      role="img"
      aria-hidden={false}
      aria-label={standing(handover)}
      data-handover-sign={handover.stage}
    />
  )
}
