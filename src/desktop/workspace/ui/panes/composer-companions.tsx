import { useState } from "react"
import { useFeature } from "../../../app-mode"
import { appName } from "../../../installed-apps/model/app-name"
import { useClearsComposer } from "../../../ui/clears-composer"
import { AppIcon } from "../../../ui/app-face/app-icon"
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
import {
  companionKey,
  companionLabel,
  isDatabase,
  isKeys,
  isRequests,
  isServices,
  opensFrom,
  type Companion,
} from "../../model/companion"
import { useDatabaseBeside } from "./use-database-beside"
import { useRequestsBeside } from "./use-requests-beside"
import { useKeysBeside } from "./use-keys-beside"
import { useServicesBeside } from "./use-services-beside"
import { sharedHere } from "../share-people"

function CompanionFace({ companion }: { companion: Companion }) {
  const { appId } = companion
  if (appId !== null) return <AppIcon appId={appId} name={appName(appId)} size={14} />
  if (isKeys(companion)) return <DesktopIcon name="key" />
  if (isDatabase(companion)) return <DesktopIcon name="database" />
  if (isRequests(companion)) return <DesktopIcon name="api" />
  return <DesktopIcon name={isServices(companion) ? "server" : "phone"} />
}

export function ComposerCompanions({ sessionId }: { sessionId: string }) {
  const dispatch = useWorkspaceDispatch()
  const [isOpen, setIsOpen] = useState(false)
  const { trigger, side, sideOffset } = useClearsComposer(isOpen, "top")
  const services = useFeature("services")
  const all = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.companions,
  )
  const found = useServicesBeside(sessionId)
  const keys = useKeysBeside(sessionId)
  const database = useDatabaseBeside(sessionId)
  const requests = useRequestsBeside(sessionId)
  const [first, ...others] = [
    ...opensFrom(all ?? [], {
      services,
      isHere: sharedHere(sessionId) !== undefined,
    }),
    ...(found ? [found] : []),
    ...(keys ? [keys] : []),
    ...(database ? [database] : []),
    ...(requests ? [requests] : []),
  ]
  if (!first) return null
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
        <CompanionFace companion={first} />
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
            <CompanionFace companion={companion} />
            <span className="desktop-composer-companion-title">{companion.title}</span>
            {companion.status ? <MenuShortcut>{companion.status}</MenuShortcut> : null}
          </MenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
