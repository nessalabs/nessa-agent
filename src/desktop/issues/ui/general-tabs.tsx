import { useMemo, useState, type CSSProperties } from "react"
import { Button } from "@nessa-ui/react/button"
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
  type IssuesState,
} from "../adapters/store/issues-store"
import {
  closeTab,
  openGeneralSpace,
  showProject,
} from "../adapters/store/project-tabs-commands"
import { isGeneral } from "../model/general-tabs"
import { noTabs, type ProjectTabs } from "../model/project-tabs"
import { useStripShown, useTabLabel } from "./project-page"

type WithIssues = { issues: IssuesState }

const emptySpaces: readonly string[] = []

function spacesOf(projects: Readonly<Record<string, ProjectTabs>>): readonly string[] {
  const spaces = Object.keys(projects).filter(
    (project) => isGeneral(project) && (projects[project]?.tabs.length ?? 0) > 0,
  )
  return spaces.length > 0 ? spaces : emptySpaces
}

export function GeneralTabs({ active }: { active: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const projects = useWorkspaceSelector(
    (root) => (root as unknown as WithIssues).issues.places.projects,
  )
  const spaces = useMemo(() => spacesOf(projects), [projects])
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  const [open, setOpen] = useState(true)
  const go = () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
  }
  const closeSpace = (space: string) => {
    for (const tab of projects[space]?.tabs ?? []) dispatch(closeTab(space, tab.id))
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
        {spaces.length > 0 ? (
          <button
            type="button"
            className="issues-side-clear"
            onClick={() => {
              for (const space of spaces) closeSpace(space)
            }}
          >
            Clear
          </button>
        ) : null}
      </div>
      <ul className="issues-side-nav" aria-labelledby="issues-side-tabs" hidden={!open}>
        {spaces.map((space) => (
          <GeneralRow
            key={space}
            space={space}
            tabs={projects[space] ?? noTabs}
            current={active && shown.kind === "project" && shown.project === space}
            onOpen={() => {
              go()
              dispatch(showProject(space))
            }}
            onClose={() => closeSpace(space)}
          />
        ))}
        <SidebarMenuItem
          size="xs"
          className="issues-side-row issues-side-new"
          data-row=""
          icon={<DesktopIcon name="add" />}
          onClick={() => {
            go()
            dispatch(openGeneralSpace())
          }}
        >
          New tab
        </SidebarMenuItem>
      </ul>
    </>
  )
}

function GeneralRow({
  space,
  tabs,
  current,
  onOpen,
  onClose,
}: {
  space: string
  tabs: ProjectTabs
  current: boolean
  onOpen: () => void
  onClose: () => void
}) {
  const front = tabs.tabs.find((tab) => tab.id === tabs.front) ?? tabs.tabs[0]
  const label = useTabLabel(space, front, undefined)
  const more = tabs.tabs.length - 1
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
        <span className="issues-side-space-end">
          {more > 0 ? (
            <span className="issues-side-space-count" aria-label={`${more + 1} tabs`}>
              {more + 1}
            </span>
          ) : null}
          <IconButton icon="close" label="Close" tone="faint" onClick={onClose} />
        </span>
      }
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
  return shown.kind === "project" && isGeneral(shown.project)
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

export function AddButton({ shortcut, onAdd }: { shortcut?: string; onAdd: () => void }) {
  return (
    <Button
      variant="tinted"
      size="28"
      className="issues-add"
      aria-keyshortcuts={shortcut}
      onClick={onAdd}
    >
      <DesktopIcon name="add" size={14} />
      Add
    </Button>
  )
}

export function TitlebarNewTab() {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  const project = shown.kind === "project" ? shown.project : null
  const strip = useStripShown(project)
  if (strip || shown.kind === "page") return null
  return (
    <AddButton
      onAdd={() => {
        if (project !== null) {
          dispatch(issuesActions.newTabAdded({ project }))
          return
        }
        sidebar?.dispatch({ type: "workspaceMoved" })
        dispatch(showContent({ content: "panes" }))
        dispatch(openGeneralSpace())
      }}
    />
  )
}
