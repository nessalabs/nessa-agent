import { useRef, type HTMLAttributes, type ReactNode, type Ref } from "react"
import { closePane } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectPaneClosable, selectPanePresent } from "../../adapters/store/selectors"
import type { PaneKey } from "../../../split-panes/model/pane-layout"
import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceFrame } from "../workspace-frame"
import { headerBar } from "./header-bar"

/**
 * The bar atop a session's pane and a widget over the window: its name at
 * the start, a spacer that moves the window or carries the pane
 * (`headerBar`), what a session's widgets add, and its actions at the end.
 * The two headers differ only in what they put in it.
 */
export function PaneHeaderFrame({
  pane,
  multi,
  name,
  nameShown = true,
  accessories,
  actions,
  ref,
  ...props
}: HTMLAttributes<HTMLElement> & {
  /** The pane the bar heads; none for the window. */
  pane: PaneKey | null
  multi: boolean
  /** What the bar is: a session's mark, title and state, or a widget's trail. */
  name: ReactNode
  /** Whether the name shows; hidden, it keeps its place and says nothing. */
  nameShown?: boolean
  /** What sits between the spacer and the actions: a session's widgets, a passing note. */
  accessories?: ReactNode
  actions: ReactNode
  ref?: Ref<HTMLElement>
}) {
  const bar = headerBar({ pane, multi })
  return (
    <header ref={ref} className="workspace-pane-header" {...bar.bar} {...props}>
      <div
        className="workspace-pane-name"
        // A pane's name slides on its own in a flight (`FlipScope`): where
        // its pane is in the window's corner it stands past the window's
        // controls, and stays there while the pane moves under it.
        data-flip={pane !== null ? "slide" : undefined}
        data-flip-id={pane !== null ? `name:${pane}` : undefined}
        data-shown={nameShown || undefined}
        aria-hidden={nameShown ? undefined : true}
      >
        {name}
      </div>
      <span className="workspace-spacer" {...bar.spacer} />
      {accessories}
      <div className="workspace-pane-actions">{actions}</div>
    </header>
  )
}

/**
 * A pane's ×. It keeps its room when there is nothing to close — a new
 * session's home alone — so the controls beside it stay put (`data-reserved`,
 * `ui/icon-button.css`; `layouts.test.tsx` holds it). A close drops the pane
 * key at once and the box stays, so the × that was showing stays with that
 * box. A press while the key is already gone does nothing.
 */
export function ClosePaneButton({
  pane,
  className,
}: {
  pane: PaneKey
  className?: string
}) {
  const dispatch = useWorkspaceDispatch()
  const frame = useWorkspaceFrame()
  const closable = useWorkspaceSelector((state) => selectPaneClosable(state, pane))
  const present = useWorkspaceSelector((state) => selectPanePresent(state, pane))
  const remembered = useRef(closable)
  if (present) remembered.current = closable
  const offered = present ? closable : remembered.current
  return (
    <IconButton
      icon="close"
      label="Close Pane"
      shortcut={frame.shortcut("closePane")}
      className={className}
      draggable={false}
      data-reserved={!offered || undefined}
      tabIndex={closable ? 0 : -1}
      aria-hidden={!offered || undefined}
      onClick={(event) => {
        event.stopPropagation()
        if (closable) dispatch(closePane({ pane }))
      }}
    />
  )
}
