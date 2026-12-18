import type { CSSProperties } from "react"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { AppFace } from "../../ui/app-face/app-face"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { IconButton } from "../../ui/icon-button"
import { tooltip } from "../../ui/tooltip"
import { useSidebarView } from "../../workspace"
import { showContent } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectTabs,
  type IssuesState,
} from "../adapters/store/issues-store"
import { closeTab, selectTab, showProject } from "../adapters/store/project-tabs-commands"
import {
  generalSpace,
  sameSite,
  samplePins,
  type PinnedSite,
} from "../model/general-tabs"
import type { ProjectTab } from "../model/project-tabs"
import { useTabLabel } from "./project-page"

type WithIssues = { issues: IssuesState }

export function GeneralPins({ active }: { active: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const tabsNow = () =>
    selectProjectTabs(store.getState() as unknown as WithIssues, generalSpace)
  const sidebar = useSidebarView()
  const tabs = useWorkspaceSelector((root) =>
    selectProjectTabs(root as unknown as WithIssues, generalSpace),
  )
  const frontUrl = active
    ? tabs.tabs.find((tab) => tab.id === tabs.front && tab.kind === "browser")
    : undefined
  const open = (pin: PinnedSite) => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
    const held = tabs.tabs.find(
      (tab) => tab.kind === "browser" && sameSite(tab.url, pin.url),
    )
    if (held) {
      dispatch(selectTab(generalSpace, held.id))
      return
    }
    dispatch(showProject(generalSpace))
    dispatch(issuesActions.browserOpened({ project: generalSpace, url: pin.url }))
    const tab = tabsNow().front
    dispatch(
      issuesActions.browserMoved({
        project: generalSpace,
        tab,
        url: pin.url,
        title: pin.name,
      }),
    )
  }
  return (
    <div className="issues-side-pins" aria-label="Pinned sites">
      {samplePins.map((pin) => (
        <button
          key={pin.url}
          type="button"
          className="issues-side-pin"
          data-current={
            frontUrl?.kind === "browser" && sameSite(frontUrl.url, pin.url)
              ? ""
              : undefined
          }
          aria-label={pin.name}
          {...tooltip(pin.name)}
          onClick={() => open(pin)}
        >
          <AppFace face={{ kind: "project", name: pin.name, icon: null }} size={18} />
        </button>
      ))}
      <button
        type="button"
        className="issues-side-pin"
        data-empty=""
        aria-label="Pin a site"
        {...tooltip("Pin a site")}
      >
        <DesktopIcon name="pin" size={15} />
      </button>
    </div>
  )
}

export function GeneralTabs({ active }: { active: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const tabs = useWorkspaceSelector((root) =>
    selectProjectTabs(root as unknown as WithIssues, generalSpace),
  )
  const go = () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
  }
  return (
    <>
      <div className="issues-side-head">
        <span id="issues-side-tabs">Tabs</span>
      </div>
      <ul className="issues-side-nav" aria-labelledby="issues-side-tabs">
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
