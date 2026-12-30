import type { ParkedTab } from "./parked-tabs"
import { close, noTabs, type ProjectTab, type ProjectTabs } from "./project-tabs"
import { spaceOf } from "./space"

export interface WaitingTab {
  readonly place: string
  readonly tab: ProjectTab
  readonly parked: boolean
  readonly behind: readonly string[]
  readonly insteadOf: string | null
}

export interface TabsInPlaces {
  readonly projects: Readonly<Record<string, ProjectTabs>>
  readonly parked: readonly ParkedTab[]
}

export interface Needs {
  readonly project: string | null
  readonly session: string | null
}

export function needsOf(place: string, tab: ProjectTab): Needs {
  return {
    project: spaceOf(place).kind === "project" ? place : null,
    session:
      tab.kind === "chat"
        ? tab.sessionId
        : tab.kind === "browser" && tab.cloud !== undefined
          ? (tab.origin ?? null)
          : null,
  }
}

const onceAnywhere = (tab: ProjectTab) => tab.kind === "chat" || tab.kind === "browser"

function isOpen({ projects, parked }: TabsInPlaces, { place, tab }: WaitingTab): boolean {
  const same = (home: string, id: string) =>
    id === tab.id && (home === place || onceAnywhere(tab))
  return (
    parked.some((each) => same(each.project, each.tab.id)) ||
    Object.entries(projects).some(([home, { tabs }]) =>
      tabs.some((each) => same(home, each.id)),
    )
  )
}

export function letIn<T extends TabsInPlaces>(
  open: T,
  arriving: readonly WaitingTab[],
  shown: string | null = null,
): T {
  return arriving.reduce((held, waiting) => {
    if (isOpen(held, waiting)) return held
    const { place, tab, behind, insteadOf } = waiting
    const at = Object.hasOwn(held.projects, place)
      ? (held.projects[place] as ProjectTabs)
      : noTabs
    if (waiting.parked)
      return {
        ...held,
        projects: { ...held.projects, [place]: at },
        parked: [...held.parked, { key: `${place}/${tab.id}`, project: place, tab }],
      }
    const index = at.tabs.reduce(
      (after, each, position) => (behind.includes(each.id) ? position + 1 : after),
      0,
    )
    const takesFront = insteadOf === at.front && place !== shown
    return {
      ...held,
      projects: {
        ...held.projects,
        [place]: {
          tabs: [...at.tabs.slice(0, index), tab, ...at.tabs.slice(index)],
          front: takesFront ? tab.id : at.front,
        },
      },
    }
  }, open)
}

const mustWait = (place: string, tab: ProjectTab): boolean => {
  const { project, session } = needsOf(place, tab)
  return project !== null || session !== null
}

export function heldBack({ projects, parked }: TabsInPlaces): {
  readonly open: TabsInPlaces
  readonly waiting: readonly WaitingTab[]
} {
  const waiting: WaitingTab[] = []
  const open = new Map<string, ProjectTabs>()
  for (const [place, all] of Object.entries(projects)) {
    const later = all.tabs.filter((tab) => mustWait(place, tab))
    const now = later.reduce((left, tab) => close(left, tab.id), all)
    for (const tab of later)
      waiting.push({
        place,
        tab,
        parked: false,
        behind: all.tabs.slice(0, all.tabs.indexOf(tab)).map(({ id }) => id),
        insteadOf: tab.id === all.front ? now.front : null,
      })
    if (spaceOf(place).kind !== "project") open.set(place, now)
  }
  for (const { project: place, tab } of parked)
    if (mustWait(place, tab))
      waiting.push({ place, tab, parked: true, behind: [], insteadOf: null })
  return {
    open: {
      projects: Object.fromEntries(open),
      parked: parked.filter(({ project, tab }) => !mustWait(project, tab)),
    },
    waiting,
  }
}
