import { useState, type CSSProperties } from "react"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { IconButton } from "../../ui/icon-button"
import { useSidebarView } from "../../workspace"
import { showContent } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectTabs,
  type IssuesState,
} from "../adapters/store/issues-store"
import { closeTab, selectTab, showProject } from "../adapters/store/project-tabs-commands"
import { generalSpace } from "../model/general-tabs"
import type { ProjectTab } from "../model/project-tabs"
import { useTabLabel } from "./project-page"

type WithIssues = { issues: IssuesState }

export function GeneralTabs({ active }: { active: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const tabs = useWorkspaceSelector((root) =>
    selectProjectTabs(root as unknown as WithIssues, generalSpace),
  )
  const [open, setOpen] = useState(true)
  const go = () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
  }
  return (
    <>
      <div className="issues-side-head" data-plain="">
        <SectionFold
          id="issues-side-tabs"
          label="Recents"
          open={open}
          onToggle={() => setOpen((was) => !was)}
        />
        {tabs.tabs.length > 0 ? (
          <button
            type="button"
            className="issues-side-clear"
            onClick={() => {
              for (const tab of tabs.tabs) dispatch(closeTab(generalSpace, tab.id))
            }}
          >
            Clear
          </button>
        ) : null}
      </div>
      <ul className="issues-side-nav" aria-labelledby="issues-side-tabs" hidden={!open}>
        {tabs.tabs.map((tab) => (
          <GeneralRow
            key={tab.id}
            tab={tab}
            current={active && tabs.front === tab.id}
            onOpen={() => {
              go()
              dispatch(selectTab(generalSpace, tab.id))
            }}
            onClose={() => dispatch(closeTab(generalSpace, tab.id))}
          />
        ))}
        <SidebarMenuItem
          size="xs"
          className="issues-side-row issues-side-new"
          data-row=""
          icon={<DesktopIcon name="add" />}
          onClick={() => {
            go()
            dispatch(showProject(generalSpace))
            dispatch(issuesActions.newTabAdded({ project: generalSpace }))
          }}
        >
          New tab
        </SidebarMenuItem>
      </ul>
    </>
  )
}

function GeneralRow({
  tab,
  current,
  onOpen,
  onClose,
}: {
  tab: ProjectTab
  current: boolean
  onOpen: () => void
  onClose: () => void
}) {
  const label = useTabLabel(generalSpace, tab, undefined)
  return (
    <SidebarMenuItem
      size="xs"
      className="issues-side-row"
      data-row=""
      isActive={current}
      style={{ "--issues-count-chars": 0 } as CSSProperties}
      aria-current={current ? "page" : undefined}
      icon={<span className="issues-side-tab-icon">{label.icon}</span>}
      trailing={
        <IconButton icon="close" label="Close tab" tone="faint" onClick={onClose} />
      }
      showTrailingOnHover
      onClick={onOpen}
    >
      {label.text}
    </SidebarMenuItem>
  )
}

export function useGeneralShown(): boolean {
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  return shown.kind === "project" && shown.project === generalSpace
}

export function SectionFold({
  id,
  label,
  open,
  onToggle,
}: {
  id: string
  label: string
  open: boolean
  onToggle: () => void
}) {
  return (
    <button
      type="button"
      id={id}
      className="issues-side-fold"
      aria-expanded={open}
      onClick={onToggle}
    >
      {label}
      <DesktopIcon name="chevronDown" size={13} />
    </button>
  )
}

export function TitlebarNewTab() {
  const dispatch = useWorkspaceDispatch()
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  return (
    <IconButton
      icon="add"
      label="New tab"
      onClick={() => {
        const project = shown.kind === "project" ? shown.project : generalSpace
        if (shown.kind !== "project") {
          dispatch(showContent({ content: "panes" }))
          dispatch(showProject(generalSpace))
        }
        dispatch(issuesActions.newTabAdded({ project }))
      }}
    />
  )
}
