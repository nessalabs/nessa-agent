import type { WorkflowForm, WorkflowPlace } from "@nessa/client"

export type Point = readonly [x: number, y: number]
export type Curve = readonly [Point, Point, Point, Point]
export type Rgb = readonly [red: number, green: number, blue: number]

const ACROSS = 300
const DOWN = 120
const CROWDED = { x: 240, y: 90 }

export function inOrder(form: WorkflowForm): readonly string[] {
  const waits = new Map(form.steps.map(({ stepId }) => [stepId, 0]))
  for (const { to } of form.links) waits.set(to, (waits.get(to) ?? 0) + 1)
  const ready = form.steps
    .map(({ stepId }) => stepId)
    .filter((stepId) => waits.get(stepId) === 0)
  const order: string[] = []
  for (let at = ready.shift(); at !== undefined; at = ready.shift()) {
    order.push(at)
    for (const { from, to } of form.links) {
      if (from !== at) continue
      const left = (waits.get(to) ?? 0) - 1
      waits.set(to, left)
      if (left === 0) ready.push(to)
    }
  }
  return order
}

export function places(form: WorkflowForm): ReadonlyMap<string, WorkflowPlace> {
  const placed = new Map<string, WorkflowPlace>()
  for (const { stepId, place } of form.steps) if (place) placed.set(stepId, place)
  const order = inOrder(form)
  const column = new Map<string, number>()
  for (const stepId of order) {
    const before = form.links.filter(({ to }) => to === stepId)
    const columns = before.map(({ from }) => (column.get(from) ?? 0) + 1)
    column.set(stepId, Math.max(0, ...columns))
  }
  const crowded = (x: number, y: number) =>
    [...placed.values()].some(
      (at) => Math.abs(at.x - x) < CROWDED.x && Math.abs(at.y - y) < CROWDED.y,
    )
  for (const stepId of order) {
    if (placed.has(stepId)) continue
    const before = form.links.filter(({ to }) => to === stepId)
    const wanted = before.map(({ from, when }) => {
      const at = placed.get(from) ?? { x: 0, y: 0 }
      const beside = form.links.filter((link) => link.from === from)
      const row = beside.findIndex((link) => link.to === stepId && link.when === when)
      const split = when ? (when === "yes" ? -0.5 : 0.5) : row - (beside.length - 1) / 2
      return { x: at.x + ACROSS, y: at.y + split * DOWN }
    })
    const x = Math.max((column.get(stepId) ?? 0) * ACROSS, ...wanted.map((at) => at.x))
    const middle = wanted.reduce((sum, at) => sum + at.y, 0) / (wanted.length || 1)
    let y = middle
    for (let away = 1; crowded(x, y); away += 1)
      y = middle + Math.ceil(away / 2) * DOWN * (away % 2 ? 1 : -1)
    placed.set(stepId, { x, y: Math.round(y) })
  }
  return placed
}

export function curve(from: Point, to: Point, downwards: boolean): Curve {
  const far = Math.abs(downwards ? to[1] - from[1] : to[0] - from[0])
  const bend = Math.max(34, Math.min(210, far * 0.52))
  return downwards
    ? [from, [from[0], from[1] + bend], [to[0], to[1] - bend], to]
    : [from, [from[0] + bend, from[1]], [to[0] - bend, to[1]], to]
}

function between(a: Point, b: Point, at: number): Point {
  return [a[0] + (b[0] - a[0]) * at, a[1] + (b[1] - a[1]) * at]
}

export function beginning([p0, p1, p2, p3]: Curve, until: number): Curve {
  const a = between(p0, p1, until)
  const b = between(p1, p2, until)
  const c = between(p2, p3, until)
  const d = between(a, b, until)
  return [p0, a, d, between(d, between(b, c, until), until)]
}

export function pointOn(line: Curve, at: number): Point {
  return beginning(line, at)[3]
}

const dark: readonly Rgb[] = [
  [92, 138, 255],
  [135, 126, 255],
  [196, 124, 243],
  [255, 126, 178],
  [255, 150, 116],
  [255, 203, 146],
]
const light: readonly Rgb[] = [
  [42, 96, 236],
  [91, 75, 232],
  [154, 63, 214],
  [222, 61, 140],
  [236, 100, 48],
  [226, 142, 40],
]

export function hue(along: number, theme: "light" | "dark"): Rgb {
  const colours = theme === "dark" ? dark : light
  const at = Math.max(0, Math.min(0.9999, along)) * (colours.length - 1)
  const left = colours[Math.floor(at)] ?? [0, 0, 0]
  const right = colours[Math.floor(at) + 1] ?? left
  const mix = (a: number, b: number) => Math.round(a + (b - a) * (at % 1))
  return [mix(left[0], right[0]), mix(left[1], right[1]), mix(left[2], right[2])]
}
