import { describe, expect, it } from "vitest"
import { chordEvent, matchesChord, type ChordEvent } from "../../model/keyboard"
import { workspaceShortcuts } from "../../workspace/ui/layouts/shortcuts"
import {
  closeKeys,
  keysFor,
  pageKeys,
  tabKeys,
  tabNumberOf,
  takesOver,
  type TabCommand,
  type TabKind,
  type TabSurface,
} from "./tab-keys"

const kinds = Object.keys(tabKeys) as TabKind[]
const surfaces = Object.keys(closeKeys) as TabSurface[]
const chords = [
  ...pageKeys,
  ...kinds.flatMap((kind) => tabKeys[kind]),
  ...surfaces.flatMap((surface) => closeKeys[surface]),
].map((each) => each.chord)

function answer(
  kind: TabKind,
  surface: TabSurface,
  event: ChordEvent,
  mac: boolean,
): TabCommand[] {
  return keysFor(kind, surface)
    .filter((each) => matchesChord(event, each.chord, mac))
    .map((each) => each.command)
}

describe("each tab type's keys", () => {
  for (const mac of [true, false])
    for (const surface of surfaces) {
      const where = `${mac ? "Mac" : "elsewhere"}, ${surface}`
      it(`answers every chord at most once, the front tab's own first (${where})`, () => {
        for (const kind of kinds)
          for (const chord of chords) {
            const event = chordEvent(chord, mac)
            const own = [...tabKeys[kind], ...closeKeys[surface]]
              .filter((each) => matchesChord(event, each.chord, mac))
              .map((each) => each.command)
            const page = pageKeys
              .filter((each) => matchesChord(event, each.chord, mac))
              .map((each) => each.command)
            const want = own.length ? own : page
            expect(answer(kind, surface, event, mac)).toEqual(want)
            expect(want.length).toBeLessThanOrEqual(1)
          }
      })

      it(`takes over only the window chords it names (${where})`, () => {
        for (const kind of kinds)
          for (const binding of keysFor(kind, surface)) {
            const event = chordEvent(binding.chord, mac)
            const window = workspaceShortcuts.filter((each) =>
              matchesChord(event, each.chord, mac),
            )
            if (takesOver.includes(binding.command))
              expect(window.map((each) => each.command)).toEqual(
                binding.command !== "closeTab"
                  ? [`focusPane${tabNumberOf(binding.command)}`]
                  : surface === "window"
                    ? ["closePane"]
                    : [],
              )
            else expect(window).toEqual([])
          }
      })

      it(`binds the close chords on every tab, the lead's too (${where})`, () => {
        const w = chordEvent({ code: "KeyW", command: true }, mac)
        const altW = chordEvent({ code: "KeyW", command: true, alt: true }, mac)
        const shiftW = chordEvent({ code: "KeyW", command: true, shift: true }, mac)
        for (const kind of kinds) {
          const closes = ["closeTab"]
          expect(answer(kind, surface, w, mac)).toEqual(
            surface === "window" ? closes : [],
          )
          expect(answer(kind, surface, altW, mac)).toEqual(
            surface === "browser" ? closes : [],
          )
          expect(answer(kind, surface, shiftW, mac)).toEqual(
            surface === "browser" ? closes : [],
          )
        }
      })

      it(`opens a New tab on ⌘T from every tab, and ⌘L reaches an address field (${where})`, () => {
        const t = chordEvent({ code: "KeyT", command: true }, mac)
        const l = chordEvent({ code: "KeyL", command: true }, mac)
        for (const kind of kinds) {
          expect(answer(kind, surface, t, mac)).toEqual(["newTab"])
          expect(answer(kind, surface, l, mac)).toEqual(
            kind === "browser" || kind === "new" ? ["focusAddress"] : [],
          )
        }
        const shiftT = chordEvent({ code: "KeyT", command: true, shift: true }, mac)
        for (const kind of kinds) expect(answer(kind, surface, shiftT, mac)).toEqual([])
      })

      it(`names one tab by each of ⌘1 to ⌘9 on every tab, and none by ⌘0 (${where})`, () => {
        for (const kind of kinds)
          for (let digit = 0; digit <= 9; digit += 1) {
            const pressed = chordEvent({ code: `Digit${digit}`, command: true }, mac)
            expect(answer(kind, surface, pressed, mac).map(tabNumberOf)).toEqual(
              digit === 0 ? [] : [digit],
            )
          }
      })
    }
})
