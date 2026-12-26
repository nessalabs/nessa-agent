import { chatTabId, type ProjectTab } from "./project-tabs"

export interface ParkedTab {
  readonly key: string
  readonly project: string
  readonly tab: ProjectTab
}

export interface Parking {
  readonly parked: readonly ParkedTab[]
  readonly front: string | null
}

export const noParking: Parking = { parked: [], front: null }

export const parkedKey = (project: string, tab: string) => `${project}/${tab}`

export function canPark(tab: ProjectTab | undefined): tab is ProjectTab {
  return (
    tab !== undefined &&
    (tab.kind === "chat" || tab.kind === "terminal" || tab.kind === "browser")
  )
}

export function parkedOf(parking: Parking, key: string): ParkedTab | undefined {
  return parking.parked.find((each) => each.key === key)
}

export function park(parking: Parking, project: string, tab: ProjectTab): Parking {
  const key = parkedKey(project, tab.id)
  const held = parkedOf(parking, key)
  if (held?.tab === tab) return parking
  const entry = { key, project, tab }
  return {
    parked: held
      ? parking.parked.map((each) => (each.key === key ? entry : each))
      : [...parking.parked, entry],
    front: parking.front,
  }
}

export function showParked(parking: Parking, key: string): Parking {
  const entry = parkedOf(parking, key)
  if (!entry || parking.front === key) return parking
  return {
    parked: [...parking.parked.filter((each) => each.key !== key), entry],
    front: key,
  }
}

export function hideParked(parking: Parking): Parking {
  return parking.front === null ? parking : { ...parking, front: null }
}

export function unpark(parking: Parking, key: string): Parking {
  if (!parkedOf(parking, key)) return parking
  return {
    parked: parking.parked.filter((each) => each.key !== key),
    front: parking.front === key ? null : parking.front,
  }
}

export function frontParked(parking: Parking): ParkedTab | null {
  return parking.front === null ? null : (parkedOf(parking, parking.front) ?? null)
}

export function retitleParked(
  parking: Parking,
  key: string,
  url: string,
  title: string | null,
  privately?: boolean,
  cloud?: string,
): Parking {
  const at = parkedOf(parking, key)
  if (at?.tab.kind !== "browser") return parking
  const priv = privately ?? at.tab.private
  if (
    at.tab.url === url &&
    at.tab.title === title &&
    at.tab.private === priv &&
    at.tab.cloud === cloud
  )
    return parking
  const { cloud: _was, ...rest } = at.tab
  const tab = {
    ...rest,
    url,
    title,
    private: priv,
    ...(cloud === undefined ? {} : { cloud }),
  }
  return {
    ...parking,
    parked: parking.parked.map((each) => (each.key === key ? { ...each, tab } : each)),
  }
}

export function parkingIn(parking: Parking, project: string): Parking {
  const parked = parking.parked.filter((each) => each.project === project)
  const front = parked.some((each) => each.key === parking.front) ? parking.front : null
  return { parked, front }
}

export function renameParkedSession(parking: Parking, from: string, to: string): Parking {
  const at = parking.parked.find(
    (each) => each.tab.kind === "chat" && each.tab.sessionId === from,
  )
  if (!at) return parking
  const tab: ProjectTab = { kind: "chat", id: chatTabId(to), sessionId: to }
  const key = parkedKey(at.project, tab.id)
  if (parkedOf(parking, key)) return parking
  return {
    parked: parking.parked.map((each) =>
      each === at ? { key, project: at.project, tab } : each,
    ),
    front: parking.front === at.key ? key : parking.front,
  }
}

export function rehomeParked(
  parking: Parking,
  from: string,
  into: string,
  kept: (tab: ProjectTab) => boolean,
): Parking {
  if (!parking.parked.some((each) => each.project === from)) return parking
  const taken = new Set(parking.parked.map((each) => each.key))
  const front = parkedOf(parking, parking.front ?? "")
  const parked = parking.parked.flatMap((each) => {
    if (each.project !== from) return [each]
    const key = parkedKey(into, each.tab.id)
    return kept(each.tab) && !taken.has(key)
      ? [{ key, project: into, tab: each.tab }]
      : []
  })
  const shown = front?.project === from ? parkedKey(into, front.tab.id) : parking.front
  return { parked, front: parked.some((each) => each.key === shown) ? shown : null }
}

export interface HeldBrowser {
  readonly id: string
  readonly title: string
  readonly url: string
  readonly front: boolean
  readonly private: boolean
}

export function heldBrowsers(
  tabs: readonly ProjectTab[],
  parking: Parking,
  front: string | null,
): HeldBrowser[] {
  return [...tabs, ...parking.parked.map((each) => each.tab)].flatMap((tab) =>
    tab.kind === "browser"
      ? [
          {
            id: tab.id,
            title: tab.title ?? "",
            url: tab.url,
            front: tab.id === front,
            private: tab.private === true,
          },
        ]
      : [],
  )
}
