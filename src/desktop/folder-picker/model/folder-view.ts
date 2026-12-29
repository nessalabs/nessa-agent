export interface FolderAbove {
  readonly name: string
  readonly path: string
}

export interface FolderEntry {
  readonly name: string
  readonly path: string
  readonly folder: boolean
  readonly repository: boolean
  readonly changedAtMs?: number
}

export interface FolderListing {
  readonly path: string
  readonly entries: readonly FolderEntry[]
  readonly more: boolean
}

export type FolderRefusal =
  | "gone"
  | "notAFolder"
  | "denied"
  | "taken"
  | "nameRefused"
  | "notSupported"
  | "unanswered"
  | "notConnected"

export type Listed =
  | { readonly kind: "loading" }
  | { readonly kind: "ready"; readonly listing: FolderListing }
  | { readonly kind: "refused"; readonly why: FolderRefusal }

export type Listings = ReadonlyMap<string, Listed>

export interface Spot {
  readonly machineId: string
  readonly columns: readonly [string, ...string[]]
  readonly pick: string | null
}

export interface FolderTrail {
  readonly spots: readonly [Spot, ...Spot[]]
  readonly step: number
}

export const listingKey = (machineId: string, path: string): string =>
  JSON.stringify([machineId, path])

export function listedAt(
  listings: Listings,
  machineId: string,
  path: string,
): FolderListing | undefined {
  const listed = listings.get(listingKey(machineId, path))
  return listed?.kind === "ready" ? listed.listing : undefined
}

export function trailFrom(machineId: string, path: string): FolderTrail {
  return { spots: [{ machineId, columns: [path], pick: null }], step: 0 }
}

export const spotOf = ({ spots, step }: FolderTrail): Spot => spots[step] ?? spots[0]

export const shownFolder = ({ columns }: Spot): string => columns.at(-1) ?? columns[0]

export const canGoBack = ({ step }: FolderTrail): boolean => step > 0

export const canGoForward = ({ spots, step }: FolderTrail): boolean =>
  step < spots.length - 1

export const back = (trail: FolderTrail): FolderTrail =>
  canGoBack(trail) ? { ...trail, step: trail.step - 1 } : trail

export const forward = (trail: FolderTrail): FolderTrail =>
  canGoForward(trail) ? { ...trail, step: trail.step + 1 } : trail

function sameSpot(left: Spot, right: Spot): boolean {
  return (
    left.machineId === right.machineId &&
    left.pick === right.pick &&
    left.columns.length === right.columns.length &&
    left.columns.every((path, at) => path === right.columns[at])
  )
}

function gone(trail: FolderTrail, spot: Spot): FolderTrail {
  const now = spotOf(trail)
  if (sameSpot(now, spot)) return trail
  const [first, ...rest] = trail.spots
  const kept = rest.slice(0, trail.step)
  return { spots: [first, ...kept, spot], step: kept.length + 1 }
}

export function visit(trail: FolderTrail, machineId: string, path: string): FolderTrail {
  return gone(trail, { machineId, columns: [path], pick: null })
}

export function openFrom(
  trail: FolderTrail,
  parent: string,
  { path, folder }: FolderEntry,
): FolderTrail {
  if (!folder) return trail
  const { machineId, columns } = spotOf(trail)
  const at = columns.indexOf(parent)
  const [first, ...rest] = columns
  return at < 0
    ? gone(trail, { machineId, columns: [parent, path], pick: null })
    : gone(trail, { machineId, columns: [first, ...rest.slice(0, at), path], pick: null })
}

export function pickIn(
  trail: FolderTrail,
  parent: string,
  { path, folder }: FolderEntry,
): FolderTrail {
  if (!folder) return trail
  const { machineId, columns } = spotOf(trail)
  const [first, ...rest] = columns
  const at = columns.indexOf(parent)
  return gone(trail, {
    machineId,
    columns: at < 0 ? [parent] : [first, ...rest.slice(0, at)],
    pick: path,
  })
}

export function goTo(trail: FolderTrail, path: string): FolderTrail {
  const { machineId, columns } = spotOf(trail)
  const at = columns.indexOf(path)
  const [first, ...rest] = columns
  return gone(trail, {
    machineId,
    columns: at < 0 ? [path] : [first, ...rest.slice(0, at)],
    pick: null,
  })
}

export function outward(trail: FolderTrail): FolderTrail {
  const spot = spotOf(trail)
  if (spot.pick !== null) return goTo(trail, shownFolder(spot))
  const inside = spot.columns.at(-2)
  if (inside !== undefined) return goTo(trail, inside)
  const above = stepsOf(spot.columns[0]).at(-2)
  return above
    ? gone(trail, {
        machineId: spot.machineId,
        columns: [above.path],
        pick: spot.columns[0],
      })
    : trail
}

export function chosenFolder(spot: Spot): string {
  return spot.pick ?? shownFolder(spot)
}

export function selectedIn(
  spot: Spot,
  columns: boolean,
): {
  readonly parent: string
  readonly path: string | null
} {
  if (!columns || spot.pick !== null || spot.columns.length < 2)
    return { parent: shownFolder(spot), path: spot.pick }
  return { parent: spot.columns.at(-2) ?? spot.columns[0], path: shownFolder(spot) }
}

export type RowMove = "up" | "down"

export function besideRow(
  entries: readonly FolderEntry[],
  path: string | null,
  move: RowMove,
): FolderEntry | undefined {
  const folders = entries.filter((entry) => entry.folder)
  const at = folders.findIndex((entry) => entry.path === path)
  if (at < 0) return folders[0]
  return folders[at + (move === "down" ? 1 : -1)]
}

export function freshName(
  entries: readonly FolderEntry[],
  stem: string = "New folder",
): string {
  const taken = new Set(entries.map(({ name }) => name.toLowerCase()))
  let name = stem
  for (let next = 2; taken.has(name.toLowerCase()); next++) name = `${stem} ${next}`
  return name
}

export const pathTo = (spot: Spot): readonly FolderAbove[] => stepsOf(chosenFolder(spot))

export function stepsOf(path: string): readonly FolderAbove[] {
  const between = path.startsWith("/") ? "/" : "\\"
  const names = path.split(between).filter(Boolean)
  const root = between === "/" ? "/" : `${names.shift() ?? ""}\\`
  return names.reduce<FolderAbove[]>(
    (steps, name) => {
      const above = steps.at(-1)?.path ?? root
      const joined = above.endsWith(between) ? above + name : above + between + name
      return [...steps, { name, path: joined }]
    },
    [{ name: root, path: root }],
  )
}

export function typedPath(text: string, home: string | undefined): string | null {
  const said = text.trim().replace(/^(["'])(.*)\1$/, "$2")
  if (said === "") return null
  const path =
    home !== undefined && /^~(?=$|[/\\])/.test(said) ? home + said.slice(1) : said
  return path.replace(/(?<=[^/\\:])[/\\]+$/, "")
}

const fewestShortened = 6

export function shortenedPath(
  steps: readonly FolderAbove[],
): readonly (FolderAbove | null)[] {
  const [root] = steps
  return root === undefined || steps.length <= fewestShortened
    ? steps
    : [root, null, ...steps.slice(2 - fewestShortened)]
}

export const parentOf = ({ name, path }: FolderEntry): string =>
  path.slice(0, -name.length - 1) || path.slice(0, -name.length)

export type ChoiceState = "none" | "loading" | "ready" | FolderRefusal

export function choiceState(spot: Spot | null, listings: Listings): ChoiceState {
  if (spot === null) return "none"
  const listed = listings.get(listingKey(spot.machineId, chosenFolder(spot)))
  if (listed === undefined) return "loading"
  return listed.kind === "refused" ? listed.why : listed.kind
}

export function lastName(path: string): string {
  return path.split(/[/\\]/).filter(Boolean).at(-1) ?? path
}

export const refusalNotes: Readonly<Record<FolderRefusal, string>> = {
  gone: "This folder isn't there anymore.",
  notAFolder: "This isn't a folder.",
  denied: "This computer doesn't let Nessa open this folder.",
  taken: "Something here already has this name.",
  nameRefused: "A folder can't have this name.",
  notSupported: "Nessa on this computer is too old to show folders. Update it first.",
  unanswered: "This computer didn't answer.",
  notConnected: "This computer isn't connected anymore.",
}

export const typedRefusalNotes: Readonly<Record<FolderRefusal, string>> = {
  ...refusalNotes,
  gone: "There's no folder at this path.",
}
