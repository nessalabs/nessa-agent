import { useEffect, useReducer, useRef, useState, useSyncExternalStore } from "react"
import { agentTabActive, subscribeAgentTabs } from "../../browser/agent-activity"
import { shortcutOf } from "../../adapters/key-bindings"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { type ProjectTab, leadTab, portable } from "../model/project-tabs"
import { leadOf } from "../adapters/store/project-tabs-root"
import { type HeldPages, fullIndex } from "../model/page-panes"
import { closeTab, selectTab, spinOffTab } from "../adapters/store/project-tabs-commands"
import { issuesActions } from "../adapters/store/issues-store"
import { heldAfterClose } from "../model/tab-width"
import type { Parking } from "../model/parked-tabs"
import { pageItem, paneItemKey } from "../../workspace/model/pane-item"
import { dragToZone } from "./parked-drag"
import { pageKeys } from "./tab-keys"
import { noCard, shownTab, stepCard, tabCard } from "../model/tab-card"
import type { TabPages } from "../model/tab-pages"
import { AddButton } from "./general-tabs"
import { appName } from "../../installed-apps/model/app-name"
import { selectMayOpen } from "../adapters/store/places-slice"
import { hasHome, spaceOf } from "../model/space"
import { useIssuesSelector } from "./issues-selector"
import { BrowserTabCard } from "./browser-tab-card"
import { ParkedDock } from "./parked-dock"

import { TabButton } from "./tab-button"
import { ProjectFace } from "./tab-faces"
import { useTabLabel } from "./tab-label"
import { ProjectTabList, useTabWidth } from "./tab-list"

export function TabStrip({
  project,
  tabs,
  all,
  held: heldPages,
  front,
  parking,
  favicons,
  pages,
  pageDrawn,
  prepareFront,
  closeChord,
}: {
  project: string
  tabs: readonly ProjectTab[]
  all: readonly ProjectTab[]
  held: HeldPages
  front: string
  parking: Parking
  favicons: ReadonlyMap<string, string | null>
  pages: TabPages
  pageDrawn: boolean
  prepareFront: () => void
  closeChord: string
}) {
  const dispatch = useWorkspaceDispatch()
  const named = useWorkspaceSelector(
    (root) => root.workspace.channels.find((each) => each.id === project)?.name ?? "",
  )
  const space = spaceOf(project)
  const name = space.kind === "app" ? appName(space.appId ?? "") : named
  const mayAdd = useIssuesSelector((root) => selectMayOpen(root, project, "new"))
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const leadWorking = useWorkspaceSelector((root) =>
    lead && Object.hasOwn(root.workspace.sessions, lead)
      ? root.workspace.sessions[lead]?.status === "running"
      : false,
  )
  const choose = (tab: string) => dispatch(selectTab(project, tab))
  const list = useRef<HTMLDivElement>(null)
  const strip = useRef<HTMLDivElement>(null)
  const [held, setHeld] = useState<number | null>(null)
  if (tabs.length <= 1 && held !== null) setHeld(null)
  const width = useTabWidth(strip, tabs.length + 1, held)
  const [mounted] = useState(() => new Set(tabs.map((tab) => tab.id)))
  const [card, step] = useReducer(stepCard, noCard)
  useEffect(() => step({ kind: "select" }), [front])
  const open = new Set(tabs.map((tab) => tab.id))
  for (const tab of card.kind === "idle" ? [] : [card.tab])
    if (!open.has(tab)) step({ kind: "gone", tab })
  useEffect(() => {
    if (card.kind === "wait") {
      const tab = card.tab
      const timer = setTimeout(() => step({ kind: "elapse", tab }), tabCard.delayMs)
      return () => clearTimeout(timer)
    }
    if (card.kind === "idle" && card.warm) {
      const timer = setTimeout(() => step({ kind: "cool" }), tabCard.warmMs)
      return () => clearTimeout(timer)
    }
  }, [card])
  const hover = (tab: string) => {
    if (card.kind === "idle" && pageDrawn) prepareFront()
    step({ kind: "enter", tab, front })
  }
  const carded = shownTab(card, front, open)
  const [instant, setInstant] = useState(false)
  const shownBefore = useRef<string | null>(null)
  if (shownBefore.current !== carded) {
    if (carded) setInstant(shownBefore.current !== null || card.warm)
    shownBefore.current = carded
  }
  const shut = (tab: string) => {
    const held = list.current?.contains(document.activeElement) ?? false
    setHeld(
      heldAfterClose({
        drawn: width,
        count: tabs.length + 1,
        last: tabs.at(-1)?.id === tab,
      }),
    )
    dispatch(closeTab(project, tab))
    if (held)
      requestAnimationFrame(() =>
        list.current
          ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
          ?.focus(),
      )
  }
  return (
    <ProjectTabList
      strip={strip}
      list={list}
      name={name}
      ids={
        !hasHome(project)
          ? tabs.map((tab) => tab.id)
          : tabs.length > 0
            ? [leadTab, ...tabs.map((tab) => tab.id)]
            : []
      }
      front={front}
      width={width}
      onChoose={choose}
      after={
        <>
          <span className="project-tabs-space" data-tauri-drag-region data-park-zone="" />
          <ParkedDock project={project} parking={parking} favicons={favicons} />
          {parking.parked.length > 0 ? (
            <span className="project-tabs-rule" aria-hidden />
          ) : null}
          {mayAdd ? (
            <AddButton
              shortcut={shortcutOf(pageKeys, "newTab")}
              onAdd={() => dispatch(issuesActions.newTabAdded({ project }))}
            />
          ) : null}
          {carded ? (
            <BrowserTabCard
              project={project}
              tab={tabs.find((tab) => tab.id === carded)}
              favicon={favicons.get(carded)}
              page={pages.get(carded)}
              strip={strip}
              instant={instant}
            />
          ) : null}
        </>
      }
    >
      {tabs.length > 0 && hasHome(project) ? (
        <TabButton
          project={project}
          holdsPanes
          id={leadTab}
          selected={front === leadTab}
          label={name}
          icon={<ProjectFace project={project} working={leadWorking} />}
          onSelect={choose}
        />
      ) : null}
      {tabs.map((tab) => (
        <ProjectTabButton
          key={tab.id}
          project={project}
          tab={tab}
          favicon={favicons.get(tab.id)}
          fresh={tab.kind === "new" && !mounted.has(tab.id)}
          selected={tab.id === front}
          audible={pages.get(tab.id)?.audible === true}
          described={carded === tab.id}
          onSelect={choose}
          onClose={shut}
          onPark={(id) => dispatch(issuesActions.tabParked({ project, tab: id }))}
          onSpinOff={(id) => dispatch(spinOffTab(project, id))}
          onReorder={(id, x, y) => {
            const index = reorderIndex(id, x, y)
            if (index === null) return false
            dispatch(
              issuesActions.tabMoved({
                project,
                tab: id,
                index: fullIndex(all, heldPages, id, index),
              }),
            )
            return true
          }}
          closeChord={closeChord}
          onHover={tab.kind === "browser" ? hover : undefined}
          onUnhover={tab.kind === "browser" ? () => step({ kind: "leave" }) : undefined}
        />
      ))}
    </ProjectTabList>
  )
}

function ProjectTabButton({
  project,
  tab,
  favicon,
  fresh,
  selected,
  audible,
  described,
  onSelect,
  onClose,
  onPark,
  onSpinOff,
  onReorder,
  closeChord,
  onHover,
  onUnhover,
}: {
  project: string
  tab: ProjectTab
  onPark?: (id: string) => void
  onSpinOff: (id: string) => void
  onReorder?: (id: string, x: number, y: number) => boolean
  favicon: string | null | undefined
  fresh: boolean
  selected: boolean
  audible: boolean
  described: boolean
  onSelect: (id: string) => void
  onClose: (id: string) => void
  closeChord: string
  onHover?: (id: string) => void
  onUnhover?: () => void
}) {
  const label = useTabLabel(project, tab, favicon)
  const agent = useSyncExternalStore(
    subscribeAgentTabs,
    () => tab.kind === "browser" && agentTabActive(tab.id),
    () => false,
  )
  return (
    <TabButton
      project={project}
      holdsPanes
      id={tab.id}
      selected={selected}
      fresh={fresh}
      label={label.text}
      icon={label.icon}
      agent={agent}
      privateTab={tab.kind === "browser" && tab.private === true}
      audible={audible}
      described={described}
      dragItem={tab.kind === "browser" ? paneItemKey(pageItem(tab.id)) : undefined}
      onSelect={onSelect}
      onClose={onClose}
      onDragStart={
        onPark && tab.kind !== "new"
          ? (event) =>
              dragToZone(event, {
                kind: "tab",
                label: label.text,
                zone: "[data-park-zone]",
                landOn: ".project-park",
                onDrop: () => onPark(tab.id),
                onMove: (x, y) => onReorder?.(tab.id, x, y) ?? false,
                elsewhere: portable(tab)
                  ? {
                      zone: "[data-recents-zone]",
                      onDrop: () => onSpinOff(tab.id),
                    }
                  : undefined,
              })
          : undefined
      }
      closeChord={selected ? closeChord : undefined}
      onHover={onHover}
      onUnhover={onUnhover}
    />
  )
}

function reorderIndex(id: string, x: number, y: number): number | null {
  const list = document.querySelector<HTMLElement>(".project-tabs-list")
  if (!list) return null
  const band = list.getBoundingClientRect()
  if (y < band.top - 14 || y > band.bottom + 14) return null
  const others = [...list.querySelectorAll<HTMLElement>("[data-tab]")].filter(
    (node) => node.dataset.tab !== leadTab && node.dataset.tab !== id,
  )
  const before = others.filter((node) => {
    const rect = node.getBoundingClientRect()
    return x > rect.left + rect.width / 2
  })
  return before.length
}
