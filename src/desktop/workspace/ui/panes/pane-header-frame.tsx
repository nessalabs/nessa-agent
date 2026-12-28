import { useRef, type HTMLAttributes, type ReactNode, type Ref } from "react"
import { closePane } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectPaneClosable, selectPanePresent } from "../../adapters/store/selectors"
import type { PaneKey } from "../../../split-panes/model/pane-layout"
import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceFrame } from "../workspace-frame"
import { headerBar } from "./header-bar"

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
  pane: PaneKey | null
  multi: boolean
  name: ReactNode
  nameShown?: boolean
  accessories?: ReactNode
  actions: ReactNode
  ref?: Ref<HTMLElement>
}) {
  const bar = headerBar({ pane, multi })
  return (
    <header ref={ref} className="workspace-pane-header" {...bar.bar} {...props}>
      <div
        className="workspace-pane-name"
        data-flip={pane !== null ? "slide" : undefined}
        data-flip-id={pane !== null ? `name:${pane}` : undefined}
        data-shown={nameShown || undefined}
        aria-hidden={nameShown ? undefined : true}
      >
        {name}
      </div>
      <span className="workspace-spacer" />
      {accessories}
      <div className="workspace-pane-actions">{actions}</div>
    </header>
  )
}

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
      label="Close pane"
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
