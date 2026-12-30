import {
  type ReactNode,
  useEffect,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { useBrowserRuntime } from "../../browser/browser-runtime"
import { shortcutOf } from "../../adapters/key-bindings"
import { hoverCardTimes, noCard, shownTab, stepCard } from "../../model/hover-card"
import { useWorkspaceDispatch } from "../../workspace/adapters/store/hooks"
import { type ProjectTab, leadTab, portable } from "../model/project-tabs"
import { type HeldPages, fullIndex, stripIds } from "../model/page-panes"
import { closeTab, selectTab, spinOffTab } from "../adapters/store/project-tabs-commands"
import { issuesActions } from "../adapters/store/issues-store"
import { heldAfterClose } from "../model/tab-width"
import type { Parking } from "../model/parked-tabs"
import { pageItem, paneItemKey } from "../../workspace/model/pane-item"
import { dragToZone } from "./parked-drag"
import { pageKeys } from "./tab-keys"
import type { TabPages } from "../model/tab-pages"
import { AddButton, useAddShown } from "./general-tabs"
import { selectKeepsChats } from "../adapters/store/places-slice"
import { hasHome } from "../model/space"
import { useHomeTab } from "./home-tab"
import { useIssuesSelector } from "./issues-selector"
import { BrowserTabCard } from "./browser-tab-card"
import { ParkedDock } from "./parked-dock"

import { TabButton } from "./tab-button"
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
  tools,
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
  tools?: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const home = useHomeTab(project)
  const addShown = useAddShown(project)
  const keepsChats = useIssuesSelector((root) => selectKeepsChats(root, project))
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
  for (const at of card.kind === "idle" ? [] : [card.at])
    if (!open.has(at)) step({ kind: "gone", at })
  useEffect(() => {
    if (card.kind === "wait") {
      const at = card.at
      const timer = setTimeout(
        () => step({ kind: "elapse", at }),
        hoverCardTimes.tabDelayMs,
      )
      return () => clearTimeout(timer)
    }
    if (card.kind === "idle" && card.warm) {
      const timer = setTimeout(() => step({ kind: "cool" }), hoverCardTimes.warmMs)
      return () => clearTimeout(timer)
    }
  }, [card])
  const hover = (tab: string) => {
    if (card.kind === "idle" && pageDrawn) prepareFront()
    step({ kind: "enter", at: tab, front })
  }
  const carded = shownTab(card, front, open)
  const [instant, setInstant] = useState(false)
  const shownBefore = useRef<string | null>(null)
  if (shownBefore.current !== carded) {
    if (carded) setInstant(shownBefore.current !== null || card.warm)
    shownBefore.current = carded
  }
  const focusFrame = useRef(0)
  useEffect(
    () => () => {
      if (focusFrame.current) cancelAnimationFrame(focusFrame.current)
    },
    [],
  )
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
    if (held) {
      if (focusFrame.current) cancelAnimationFrame(focusFrame.current)
      focusFrame.current = requestAnimationFrame(() => {
        focusFrame.current = 0
        list.current
          ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
          ?.focus()
      })
    }
  }
  return (
    <ProjectTabList
      strip={strip}
      list={list}
      name={home.text}
      ids={stripIds(hasHome(project), tabs)}
      front={front}
      width={width}
      onChoose={choose}
      after={
        <>
          <span className="project-tabs-space" data-park-zone="" />
          <ParkedDock project={project} parking={parking} favicons={favicons} />
          {parking.parked.length > 0 && (addShown || tools) ? (
            <span className="project-tabs-rule" aria-hidden />
          ) : null}
          {addShown ? (
            <AddButton
              shortcut={shortcutOf(pageKeys, "newTab")}
              onAdd={() => dispatch(issuesActions.newTabAdded({ project }))}
            />
          ) : null}
          {tools}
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
      {(tabs.length > 0 || keepsChats) && hasHome(project) ? (
        <TabButton
          project={project}
          holdsPanes
          id={leadTab}
          selected={front === leadTab}
          label={home.text}
          icon={home.icon}
          onSelect={choose}
        />
      ) : null}
      {tabs.map((tab) => (
        <ProjectTabButton
          key={tab.id}
          project={project}
          tab={tab}
          splits={!all.some((each) => each.id === front && each.kind === "artifact")}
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
  splits,
}: {
  project: string
  tab: ProjectTab
  splits: boolean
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
  const { agentTabs } = useBrowserRuntime()
  const label = useTabLabel(project, tab, favicon)
  const agent = useSyncExternalStore(
    agentTabs.subscribe,
    () => tab.kind === "browser" && agentTabs.active(tab.id),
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
      chatId={tab.kind === "chat" ? tab.sessionId : undefined}
      icon={label.icon}
      agent={agent}
      privateTab={tab.kind === "browser" && tab.private === true}
      audible={audible}
      described={described}
      dragItem={
        splits && tab.kind === "browser" ? paneItemKey(pageItem(tab.id)) : undefined
      }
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
