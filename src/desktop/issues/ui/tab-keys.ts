import type { Binding } from "../../adapters/key-bindings"
import type { Chord } from "../../model/keyboard"
import { bookmarkChord } from "../../browser/bookmarks"
import type { ProjectTab } from "../model/project-tabs"

export type TabKind = ProjectTab["kind"] | "lead"

const numbers = [1, 2, 3, 4, 5, 6, 7, 8, 9] as const

type NumberedTab = `goToTab${(typeof numbers)[number]}`

export type TabCommand =
  "newTab" | "focusAddress" | "bookmarkPage" | "closeTab" | "parkTab" | NumberedTab

export const tabKeyNames: Readonly<Record<TabCommand, string>> = {
  newTab: "New tab",
  focusAddress: "Go to the address",
  bookmarkPage: "Bookmark this page",
  closeTab: "Close tab",
  parkTab: "Park tab",
  goToTab1: "Go to tab 1",
  goToTab2: "Go to tab 2",
  goToTab3: "Go to tab 3",
  goToTab4: "Go to tab 4",
  goToTab5: "Go to tab 5",
  goToTab6: "Go to tab 6",
  goToTab7: "Go to tab 7",
  goToTab8: "Go to tab 8",
  goToTab9: "Go to tab 9",
}

export type TabSurface = "window" | "browser"

const bind = (chord: Chord, command: TabCommand): Binding<TabCommand> => ({
  chord,
  command,
})

const tabNumbers: ReadonlyMap<TabCommand, number> = new Map(
  numbers.map((number) => [`goToTab${number}` as const, number]),
)

export function tabNumberOf(command: TabCommand): number | null {
  return tabNumbers.get(command) ?? null
}

export const numberKeys: readonly Binding<TabCommand>[] = numbers.map((number) =>
  bind({ code: `Digit${number}`, command: true }, `goToTab${number}`),
)

export const parkChord: Chord = { code: "KeyP", command: true, alt: true }

export const pageKeys: readonly Binding<TabCommand>[] = [
  bind({ code: "KeyT", command: true }, "newTab"),
  bind(parkChord, "parkTab"),
  ...numberKeys,
]

export const closeKeys: Readonly<Record<TabSurface, readonly Binding<TabCommand>[]>> = {
  window: [bind({ code: "KeyW", command: true }, "closeTab")],
  browser: [
    bind({ code: "KeyW", command: true, alt: true }, "closeTab"),
    bind({ code: "KeyW", command: true, shift: true }, "closeTab"),
  ],
}

export const takesOver: readonly TabCommand[] = [
  "closeTab",
  "goToTab1",
  "goToTab2",
  "goToTab3",
  "goToTab4",
]

export const tabKeys: Readonly<Record<TabKind, readonly Binding<TabCommand>[]>> = {
  lead: [],
  tasks: [],
  task: [],
  chats: [],
  artifacts: [],
  handoffs: [],
  artifact: [],
  view: [],
  history: [],
  workflows: [],
  bookmarks: [],
  chat: [],
  terminal: [],
  browser: [
    bind({ code: "KeyL", command: true }, "focusAddress"),
    bind(bookmarkChord, "bookmarkPage"),
  ],
  new: [bind({ code: "KeyL", command: true }, "focusAddress")],
}

const sameChord = (a: Chord, b: Chord) =>
  a.code === b.code &&
  Boolean(a.command) === Boolean(b.command) &&
  Boolean(a.shift) === Boolean(b.shift) &&
  Boolean(a.alt) === Boolean(b.alt) &&
  Boolean(a.control) === Boolean(b.control)

const resolved: ReadonlyMap<string, readonly Binding<TabCommand>[]> = new Map(
  (Object.keys(closeKeys) as TabSurface[]).flatMap((surface) =>
    (Object.keys(tabKeys) as TabKind[]).map((kind) => {
      const own = [...tabKeys[kind], ...closeKeys[surface]]
      const keys = [
        ...own,
        ...pageKeys.filter(
          (page) => !own.some((each) => sameChord(each.chord, page.chord)),
        ),
      ]
      return [`${surface}:${kind}`, keys] as const
    }),
  ),
)

export function keysFor(
  kind: TabKind,
  surface: TabSurface = "window",
): readonly Binding<TabCommand>[] {
  return resolved.get(`${surface}:${kind}`) ?? pageKeys
}
