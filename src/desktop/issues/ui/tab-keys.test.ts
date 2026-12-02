import { describe, expect, it } from "vitest"
import { chordEvent, matchesChord, type ChordEvent } from "../../model/keyboard"
import { workspaceShortcuts } from "../../workspace/ui/layouts/shortcuts"
import { keysFor, pageKeys, tabKeys, type TabCommand, type TabKind } from "./tab-keys"

const kinds = Object.keys(tabKeys) as TabKind[]
const chords = [...pageKeys, ...kinds.flatMap((kind) => tabKeys[kind])].map(
  (each) => each.chord,
)

function answer(kind: TabKind, event: ChordEvent, mac: boolean): TabCommand[] {
  return keysFor(kind)
    .filter((each) => matchesChord(event, each.chord, mac))
    .map((each) => each.command)
}

describe("each tab type's keys", () => {
  for (const mac of [true, false]) {
    const where = mac ? "Mac" : "elsewhere"
    it(`answers every chord once, with the front tab's own command first (${where})`, () => {
      for (const kind of kinds)
        for (const chord of chords) {
          const event = chordEvent(chord, mac)
          const own = tabKeys[kind].filter((each) => matchesChord(event, each.chord, mac))
          const page = pageKeys.filter((each) => matchesChord(event, each.chord, mac))
          const want = own.length ? own : page
          expect(answer(kind, event, mac)).toEqual(want.map((each) => each.command))
          expect(want.length).toBeLessThanOrEqual(1)
        }
    })

    it(`takes no chord the window already binds (${where})`, () => {
      for (const chord of chords) {
        const event = chordEvent(chord, mac)
        expect(
          workspaceShortcuts.filter((each) => matchesChord(event, each.chord, mac)),
        ).toEqual([])
      }
    })

    it(`opens a New tab on ⌘T from every tab, and ⌘L reaches an address field (${where})`, () => {
      const t = chordEvent({ code: "KeyT", command: true }, mac)
      const l = chordEvent({ code: "KeyL", command: true }, mac)
      for (const kind of kinds) {
        expect(answer(kind, t, mac)).toEqual(["newTab"])
        expect(answer(kind, l, mac)).toEqual(
          kind === "browser" || kind === "new" ? ["focusAddress"] : [],
        )
      }
      const shiftT = chordEvent({ code: "KeyT", command: true, shift: true }, mac)
      for (const kind of kinds) expect(answer(kind, shiftT, mac)).toEqual([])
    })
  }
})
