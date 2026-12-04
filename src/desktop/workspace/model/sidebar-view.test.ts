import { describe, expect, it } from "vitest"
import {
  initialSidebarView,
  nextSidebarView,
  sidebarPlaces,
  type SidebarViewEvent,
  type SidebarViewState,
} from "./sidebar-view"

const chats = [null, "chat-a", "chat-b"] as const
const states: SidebarViewState[] = [
  ...(["tasks", "places"] as const).flatMap((view) =>
    sidebarPlaces.map((place) => ({ view, place: place.id, shared: null })),
  ),
  ...sidebarPlaces.flatMap((place) =>
    chats.map((shared) => ({ view: "shared" as const, place: place.id, shared })),
  ),
]
const events: SidebarViewEvent[] = [
  { type: "flip" },
  { type: "workspaceMoved" },
  ...sidebarPlaces.map((place) => ({ type: "pick" as const, place: place.id })),
  ...chats.map((chat) => ({ type: "showShared" as const, chat })),
]

/** Every state reachable from the first by any run of events. */
function reachable(): SidebarViewState[] {
  const key = (state: SidebarViewState) => `${state.view}/${state.place}/${state.shared}`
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
    describe(`from ${state.view} on ${state.place} with ${state.shared}`, () => {
      it("the mark flips the view and keeps the place", () => {
        const next = nextSidebarView(state, { type: "flip" })
        expect(next.view).toBe(state.view === "places" ? "tasks" : "places")
        expect(next.place).toBe(state.place)
        expect(next.shared).toBeNull()
        // Flipped twice, back where it was, unless Shared with you was open.
        if (state.view !== "shared")
          expect(nextSidebarView(next, { type: "flip" })).toEqual(state)
      })

      it("the workspace moving shows Tasks, keeping the place", () => {
        const next = nextSidebarView(state, { type: "workspaceMoved" })
        expect(next).toEqual({ view: "tasks", place: state.place, shared: null })
        // Already on Tasks it is nothing: the same object, so nothing renders.
        if (state.view === "tasks") expect(next).toBe(state)
      })

      for (const place of sidebarPlaces)
        it(`picking ${place.name} shows it in Places`, () => {
          const next = nextSidebarView(state, { type: "pick", place: place.id })
          expect(next).toEqual({ view: "places", place: place.id, shared: null })
          if (state.view === "places" && state.place === place.id)
            expect(next).toBe(state)
        })

      for (const chat of chats)
        it(`Shared with you opens ${chat ?? "its list"}`, () => {
          const next = nextSidebarView(state, { type: "showShared", chat })
          expect(next).toEqual({ view: "shared", place: state.place, shared: chat })
          if (state.view === "shared" && state.shared === chat) expect(next).toBe(state)
        })
    })
})
