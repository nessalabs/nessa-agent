import {
  focusPane,
  movePane,
  paneShowing,
  showInPane,
  splitPane,
  type PaneKey,
  type PaneLayout,
  type Side,
  type Zone,
} from "./pane-layout"
import { arrange, placements, type Arranged, type PaneRoom } from "./pane-sizing"

export type Carried =
  | { readonly kind: "pane"; readonly pane: PaneKey }
  | { readonly kind: "item"; readonly item: string }

export interface Pointer {
  readonly x: number
  readonly y: number
  readonly velocity: { readonly x: number; readonly y: number }
  readonly travel: { readonly x: number; readonly y: number }
}

export const edgeShare = 1 / 3
export const edgeFloor = 90
export const edgeCap = 300

export const headingReach = 1.4

export const travelled = 24

export const toward = 0.7

export const settlingSpeed = 0.25

export const zoneHold = 12

export const plainly = 2

export const edgeHug = 16

const outward: Record<Side, { x: number; y: number }> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  top: { x: 0, y: -1 },
  bottom: { x: 0, y: 1 },
}

const across: Record<Side, "x" | "y"> = { left: "x", right: "x", top: "y", bottom: "y" }

export function edgeReach(
  size: { readonly width: number; readonly height: number },
  side: Side,
): number {
  const extent = across[side] === "x" ? size.width : size.height
  const reach = Math.min(Math.max(edgeShare * extent, edgeFloor), edgeCap)
  return Math.min(reach, extent / 2)
}

export function zonesAt(
  pointer: Pointer,
  size: { readonly width: number; readonly height: number },
  now: Zone | null = null,
  refused: ReadonlySet<Zone> = new Set(),
): { readonly within: Zone; readonly zone: Zone } {
  const distance: Record<Side, number> = {
    left: pointer.x,
    right: size.width - pointer.x,
    top: pointer.y,
    bottom: size.height - pointer.y,
  }
  const sides = Object.keys(distance) as Side[]
  const { x: vx, y: vy } = pointer.velocity
  const speed = Math.hypot(vx, vy)
  const moving = speed > 0
  const headingTo = (side: Side) =>
    moving ? (vx * outward[side].x + vy * outward[side].y) / speed : 0
  const plain = !moving
    ? null
    : Math.abs(vx) >= plainly * Math.abs(vy)
      ? "x"
      : Math.abs(vy) >= plainly * Math.abs(vx)
        ? "y"
        : null
  const { x: tx, y: ty } = pointer.travel
  const distanceCome = Math.hypot(tx, ty)
  const cameToward = (side: Side) =>
    distanceCome >= travelled
      ? (tx * outward[side].x + ty * outward[side].y) / distanceCome
      : 0
  const settling = speed < settlingSpeed
  const reach = (side: Side) => {
    const extent = across[side] === "x" ? size.width : size.height
    const heading =
      (side === now && settling) ||
      headingTo(side) >= toward ||
      cameToward(side) >= toward
        ? headingReach
        : 1
    return Math.min(edgeReach(size, side) * heading, extent / 2)
  }
  const hold = (side: Side) =>
    side === now ? zoneHold : now === "center" ? -zoneHold : 0
  const candidates = sides.filter(
    (side) =>
      distance[side] <
        Math.min(
          reach(side) + hold(side),
          (across[side] === "x" ? size.width : size.height) / 2,
        ) &&
      (plain === null ||
        across[side] === plain ||
        side === now ||
        distance[side] <= edgeHug),
  )
  const depth = (side: Side) =>
    (distance[side] - (side === now ? zoneHold : 0)) / reach(side)
  const [nearest] = candidates.sort((a, b) => depth(a) - depth(b))
  const within: Zone = nearest ?? "center"
  if (!refused.has(within)) return { within, zone: within }
  const cameAlong =
    distanceCome < travelled
      ? null
      : Math.abs(tx) >= plainly * Math.abs(ty)
        ? "x"
        : Math.abs(ty) >= plainly * Math.abs(tx)
          ? "y"
          : null
  const [beside] = sides
    .filter(
      (side) =>
        !refused.has(side) &&
        distance[side] <= cornerReach &&
        (cameAlong === null || across[side] === cameAlong),
    )
    .sort((a, b) => distance[a] - distance[b])
  return { within, zone: beside ?? "center" }
}

export const zoneAt = (
  pointer: Pointer,
  size: { readonly width: number; readonly height: number },
  now: Zone | null = null,
  refused: ReadonlySet<Zone> = new Set(),
): Zone => zonesAt(pointer, size, now, refused).zone

export const cornerReach = 48

export interface Rect {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

export function paneAt(
  point: { readonly x: number; readonly y: number },
  panes: Iterable<readonly [PaneKey, Rect]>,
): { key: PaneKey; x: number; y: number; box: Rect } | null {
  let nearest: { key: PaneKey; x: number; y: number; box: Rect; off: number } | null =
    null
  for (const [key, box] of panes) {
    const x = Math.min(Math.max(point.x - box.left, 0), box.width)
    const y = Math.min(Math.max(point.y - box.top, 0), box.height)
    const off = Math.hypot(point.x - box.left - x, point.y - box.top - y)
    if (!nearest || off < nearest.off) nearest = { key, x, y, box, off }
  }
  return nearest && { key: nearest.key, x: nearest.x, y: nearest.y, box: nearest.box }
}

export interface PointerSample {
  readonly x: number
  readonly y: number
  readonly t: number
}

export const headingWindow = 100

export const restAfter = 150

export function pointerVelocity(
  samples: readonly PointerSample[],
  now: number,
): { x: number; y: number } {
  const last = samples.at(-1)
  if (!last || now - last.t >= restAfter) return { x: 0, y: 0 }
  const first =
    samples.slice(0, -1).find((sample) => last.t - sample.t <= headingWindow) ??
    samples.at(-2) ??
    last
  const span = last.t - first.t
  return span > 0
    ? { x: (last.x - first.x) / span, y: (last.y - first.y) / span }
    : { x: 0, y: 0 }
}

export interface Targets {
  readonly grid: Rect
  readonly panes: readonly (readonly [PaneKey, Rect])[]
  readonly covered: readonly Rect[]
  readonly refused: ReadonlyMap<PaneKey, ReadonlySet<Zone>>
}

const within = (point: { readonly x: number; readonly y: number }, box: Rect) =>
  point.x >= box.left &&
  point.x <= box.left + box.width &&
  point.y >= box.top &&
  point.y <= box.top + box.height

export function inReach(
  point: { readonly x: number; readonly y: number },
  targets: Targets | null,
): targets is Targets {
  return (
    targets !== null &&
    within(point, targets.grid) &&
    !targets.covered.some((column) => within(point, column))
  )
}

export interface Aim {
  readonly target: PaneKey
  readonly zone: Zone
  readonly within: Zone
}

export function aimAt(
  path: readonly PointerSample[],
  now: number,
  was: Aim | null,
  targets: Targets | null,
  from: PointerSample,
): Aim | null {
  const pointer = path.at(-1)
  if (!pointer || !inReach(pointer, targets)) return null
  const over = paneAt(pointer, targets.panes)
  if (!over) return null
  const refused = targets.refused.get(over.key) ?? noZones
  const { within, zone } = zonesAt(
    {
      x: over.x,
      y: over.y,
      velocity: pointerVelocity(path, now),
      travel: { x: pointer.x - from.x, y: pointer.y - from.y },
    },
    over.box,
    was?.target === over.key ? was.within : null,
    refused,
  )
  return refused.has(zone) ? null : { target: over.key, zone, within }
}

const noZones: ReadonlySet<Zone> = new Set()

export interface DropOutcome extends Arranged {
  readonly lands: PaneKey
  readonly does: "swap" | "move" | "replace" | "split" | "go-to"
}

export function dropOutcome(
  layout: PaneLayout,
  carried: Carried,
  target: PaneKey,
  zone: Zone,
  room: PaneRoom | undefined,
): DropOutcome | null {
  if (carried.kind === "pane") {
    const placed = arrange(layout, movePane(layout, carried.pane, target, zone), room)
    return placed
      ? { ...placed, lands: carried.pane, does: zone === "center" ? "swap" : "move" }
      : null
  }
  const shown = paneShowing(layout, carried.item)
  if (shown)
    return {
      layout: focusPane(layout, shown.key),
      takesSpare: false,
      lands: shown.key,
      does: "go-to",
    }
  if (zone === "center") {
    const shownThere = showInPane(layout, target, carried.item)
    return shownThere === layout
      ? null
      : { layout: shownThere, takesSpare: false, lands: target, does: "replace" }
  }
  const placed = arrange(layout, splitPane(layout, target, zone, carried.item), room)
  return placed ? { ...placed, lands: layout.nextKey, does: "split" } : null
}

const zones: readonly Zone[] = ["left", "right", "top", "bottom", "center"]

function movesNothing(layout: PaneLayout, outcome: DropOutcome): boolean {
  if ((outcome.does !== "move" && outcome.does !== "swap") || outcome.takesSpare)
    return false
  const before = placements(layout.columns).panes
  const after = new Map(
    placements(outcome.layout.columns).panes.map((placement) => [
      placement.key,
      placement,
    ]),
  )
  return (
    before.length === after.size &&
    before.every((placement) => {
      const moved = after.get(placement.key)
      return (
        moved !== undefined &&
        Math.abs(moved.x - placement.x) < 1e-9 &&
        Math.abs(moved.y - placement.y) < 1e-9 &&
        Math.abs(moved.width - placement.width) < 1e-9 &&
        Math.abs(moved.height - placement.height) < 1e-9 &&
        moved.column === placement.column &&
        moved.row === placement.row
      )
    })
  )
}

export function refusedZones(
  layout: PaneLayout,
  carried: Carried,
  room: PaneRoom | undefined,
): ReadonlyMap<PaneKey, ReadonlySet<Zone>> {
  return new Map(
    placements(layout.columns).panes.map(({ key }) => [
      key,
      new Set(
        zones.filter((zone) => {
          const outcome = dropOutcome(layout, carried, key, zone, room)
          return outcome === null || movesNothing(layout, outcome)
        }),
      ),
    ]),
  )
}
