import { describe, expect, it } from "vitest"
import {
  initialSidebarView,
  nextSidebarView,
  sidebarPlaces,
  type SidebarViewEvent,
  type SidebarViewState,
} from "./sidebar-view"

const states: SidebarViewState[] = (["tasks", "places"] as const).flatMap((view) =>
  sidebarPlaces.map((place) => ({ view, place: place.id })),
)
const events: SidebarViewEvent[] = [
  { type: "flip" },
  { type: "workspaceMoved" },
  ...sidebarPlaces.map((place) => ({ type: "pick" as const, place: place.id })),
]

/** Every state reachable from the first by any run of events. */
function reachable(): SidebarViewState[] {
  const key = (state: SidebarViewState) => `${state.view}/${state.place}`
  const seen = new Map([[key(initialSidebarView), initialSidebarView]])
  const queue = [initialSidebarView]
  while (queue.length) {
    const state = queue.shift()!
    for (const event of events) {
      const next = nextSidebarView(state, event)
      if (!seen.has(key(next))) {
        seen.set(key(next), next)
        queue.push(next)
      }
    }
  }
  return [...seen.values()]
}

describe("the sidebar's view, every state by every event", () => {
  it("opens on Tasks", () => {
    expect(initialSidebarView.view).toBe("tasks")
  })

  it("reaches every state, and only the declared ones", () => {
    expect(reachable()).toHaveLength(states.length)
  })

  for (const state of states)
    describe(`from ${state.view} on ${state.place}`, () => {
      it("the mark flips the view and keeps the place", () => {
        const next = nextSidebarView(state, { type: "flip" })
        expect(next.view).toBe(state.view === "tasks" ? "places" : "tasks")
        expect(next.place).toBe(state.place)
        // Flipped twice, back where it was.
        expect(nextSidebarView(next, { type: "flip" })).toEqual(state)
      })

      it("the workspace moving shows Tasks, keeping the place", () => {
        const next = nextSidebarView(state, { type: "workspaceMoved" })
        expect(next).toEqual({ view: "tasks", place: state.place })
        // Already on Tasks it is nothing: the same object, so nothing renders.
        if (state.view === "tasks") expect(next).toBe(state)
      })

      for (const place of sidebarPlaces)
        it(`picking ${place.name} shows it in Places`, () => {
          const next = nextSidebarView(state, { type: "pick", place: place.id })
          expect(next).toEqual({ view: "places", place: place.id })
          if (state.view === "places" && state.place === place.id)
            expect(next).toBe(state)
        })
    })
})
