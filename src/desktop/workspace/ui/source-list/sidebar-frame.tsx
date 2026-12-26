import { useRef, type ReactNode } from "react"
import type { EdgePeekControls } from "../../../adapters/use-edge-peek"
import {
  slidingGuards,
  useFocusLeavesOnFold,
  useParkedAfterSlide,
} from "../../adapters/dom/parked"
import { IdentityFooter } from "../chrome/identity-footer"
import { PlacesList, useSidebarView } from "../chrome/sidebar-view"
import { useSidebarPeek } from "../workspace-frame"
import { WorkspaceSwitcher } from "../workspace-switcher"
import "./source-list.css"

function departures(peek: EdgePeekControls | null) {
  if (!peek) return {}
  const { onPointerLeave, onBlur } = peek.holders
  return { onPointerLeave, onBlur }
}

export function SidebarFrame({
  variant,
  open,
  children,
}: {
  variant: string
  open: boolean
  children: ReactNode
}) {
  const peek = useSidebarPeek()
  const view = useSidebarView()
  const places = view !== null && view.state.view === "places"
  const revealed = peek !== null && peek.shown && !peek.handingOff
  const away = !open && !revealed
  const asideRef = useRef<HTMLElement>(null)
  const parked = useParkedAfterSlide(asideRef, away)
  useFocusLeavesOnFold(asideRef, away)
  return (
    <aside
      ref={asideRef}
      id="workspace-sidebar"
      className="workspace-sidebar"
      data-variant={variant}
      data-flip="slide"
      data-flip-docked="left"
      data-flip-id="sidebar"
      aria-label="Sidebar"
      inert={parked}
      data-parked={parked || undefined}
      aria-hidden={away || undefined}
      {...(away
        ? { ...slidingGuards(!parked), ...departures(peek) }
        : open
          ? {}
          : peek?.holders)}
    >
      <WorkspaceSwitcher />
      <div className="workspace-sidebar-tasks" hidden={places || undefined}>
        {children}
      </div>
      {view && places ? <PlacesList view={view} /> : null}
      <IdentityFooter />
    </aside>
  )
}
