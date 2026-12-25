import { expect, it } from "vitest"
import { checkReachable } from "./check-reachable"
import {
  noPress,
  stepTitlebarPress,
  WINDOW_MOVES_AFTER,
  type Holds,
  type TitlebarEvent,
  type TitlebarPress,
} from "./titlebar-press"

const near = { x: WINDOW_MOVES_AFTER - 1, y: 0 }
const far = { x: WINDOW_MOVES_AFTER, y: 0 }
const at = { x: 0, y: 0 }
const press = (holds: Holds, clicks = 1): TitlebarEvent => ({
  type: "press",
  at,
  clicks,
  holds,
})
const move = (to: typeof at, held = true): TitlebarEvent => ({
  type: "move",
  at: to,
  held,
})
const release = (to: typeof at): TitlebarEvent => ({ type: "release", at: to })

const acts = (...events: TitlebarEvent[]) => {
  let state: TitlebarPress = noPress
  return events.flatMap((event) => {
    const next = stepTitlebarPress(state, event)
    state = next.state
    return next.act ? [next.act] : []
  })
}

it("[TITLEBAR-001|unit|free-row-moves-and-zooms] moves once the pointer has gone far enough, and zooms on a second click that stayed", () => {
  expect(acts(press("nothing"), move(near), release(near))).toEqual([])
  expect(acts(press("nothing"), move(near), move(far), move(far))).toEqual(["move"])
  expect(
    acts(press("nothing"), release(at), press("nothing", 2), move(near), release(near)),
  ).toEqual(["zoom"])
  expect(acts(press("nothing", 2), move(far), release(far))).toEqual(["move"])
  expect(acts(press("nothing", 3), release(at))).toEqual([])
})

it("[TITLEBAR-002|unit|controls-keep-their-press] leaves a control its press, and a pane its drag", () => {
  expect(acts(press("press"), move(far), press("press", 2), release(at))).toEqual([])
  expect(acts(press("drag"), move(far), release(far))).toEqual([])
  expect(acts(press("drag", 2), release(at))).toEqual(["zoom"])
})

it("[TITLEBAR-002|unit|controls-keep-their-press] forgets a press whose release it never heard", () => {
  expect(acts(press("nothing"), move(near, false), move(far))).toEqual([])
})

it("[TITLEBAR-002|unit|controls-keep-their-press] acts in no reachable state for a control, nor twice for one press", () => {
  const events: Record<string, TitlebarEvent> = {
    free: press("nothing"),
    freeSecond: press("nothing", 2),
    pane: press("drag"),
    paneSecond: press("drag", 2),
    control: press("press"),
    near: move(near),
    far: move(far),
    farUp: move(far, false),
    releaseNear: release(near),
    releaseFar: release(far),
  }
  const names = Object.keys(events)
  type Seen = { press: TitlebarPress; last: string; acted: number; act: string | null }
  const result = checkReachable<Seen>({
    initial: { press: noPress, last: "none", acted: 0, act: null },
    actions: names,
    step: (seen, name) => {
      const next = stepTitlebarPress(seen.press, events[name])
      const pressed = events[name].type === "press"
      return {
        press: next.state,
        last: pressed ? name : seen.last,
        acted: (pressed ? 0 : seen.acted) + (next.act ? 1 : 0),
        act: next.act ?? null,
      }
    },
    invariants: [
      { name: "one act for one press", check: (seen) => seen.acted <= 1 },
      {
        name: "a control never acts",
        check: (seen) => seen.last !== "control" || seen.act === null,
      },
      {
        name: "a pane never moves the window",
        check: (seen) => !seen.last.startsWith("pane") || seen.act !== "move",
      },
      {
        name: "only a second click zooms",
        check: (seen) => seen.act !== "zoom" || seen.last.endsWith("Second"),
      },
    ],
  })
  expect(result.truncated).toBe(false)
  expect(result.violation).toBeUndefined()
  expect(result.visited).toBeGreaterThan(5)
})
