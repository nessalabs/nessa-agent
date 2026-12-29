import { useState } from "react"
import { appName } from "../../../installed-apps/model/app-name"
import { useClearsComposer } from "../../../ui/clears-composer"
import { AppFace } from "../../../ui/app-face/app-face"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuShortcut,
} from "../../../ui/menu"
import { tooltip } from "../../../ui/tooltip"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { companionKey, companionLabel, type Companion } from "../../model/companion"
import { sharedHere } from "../share-people"

function CompanionFace({ appId }: Pick<Companion, "appId">) {
  return appId === null ? (
    <DesktopIcon name="phone" />
  ) : (
    <AppFace face={{ kind: "app", name: appName(appId) }} size={14} />
  )
}

export function ComposerCompanions({ sessionId }: { sessionId: string }) {
  const dispatch = useWorkspaceDispatch()
  const [isOpen, setIsOpen] = useState(false)
  const { trigger, side, sideOffset } = useClearsComposer(isOpen, "top")
  const companions = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.companions,
  )
  const [first, ...others] = companions ?? []
  if (!first || sharedHere(sessionId) === undefined) return null
  const open = ({ appId, view }: Companion) =>
    dispatch(openView({ kind: "companion", sessionId, companion: { appId, view } }))
  if (others.length === 0) {
    const label = companionLabel(first)
    return (
      <button
        type="button"
        className="desktop-chip desktop-composer-companion"
        aria-label={`Open ${label}`}
        data-companion={companionKey(first)}
        {...tooltip(label, { side: "above" })}
        onClick={() => open(first)}
      >
        <CompanionFace appId={first.appId} />
      </button>
    )
  }
  const count = `${others.length + 1} open beside this chat`
  return (
    <DropdownMenu open={isOpen} onOpenChange={setIsOpen}>
      <DropdownMenuTrigger asChild>
        <button
          ref={trigger}
          type="button"
          className="desktop-chip desktop-composer-companion"
          aria-label={count}
          data-companions=""
          {...tooltip(count, { side: "above" })}
        >
          <DesktopIcon name="openWindow" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side={side}
        align="end"
        sideOffset={sideOffset}
        className="desktop-composer-companion-list"
      >
        {[first, ...others].map((companion) => (
          <MenuItem
            key={companionKey(companion)}
            data-companion={companionKey(companion)}
            onSelect={() => open(companion)}
          >
            <CompanionFace appId={companion.appId} />
            <span className="desktop-composer-companion-title">{companion.title}</span>
            {companion.status ? <MenuShortcut>{companion.status}</MenuShortcut> : null}
          </MenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
