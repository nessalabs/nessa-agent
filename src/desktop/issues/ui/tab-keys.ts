import type { Binding } from "../../adapters/key-bindings"
import type { Chord } from "../../model/keyboard"
import type { ProjectTab } from "../model/project-tabs"

export type TabKind = ProjectTab["kind"] | "lead"

export type TabCommand = "newTab" | "focusAddress" | "closeTab" | "parkTab"

export const tabKeyNames: Readonly<Record<TabCommand, string>> = {
  newTab: "New tab",
  focusAddress: "Go to the address",
  closeTab: "Close tab",
  parkTab: "Park tab",
}

export type TabSurface = "window" | "browser"

const bind = (chord: Chord, command: TabCommand): Binding<TabCommand> => ({
  chord,
  command,
})

export const pageKeys: readonly Binding<TabCommand>[] = [
  bind({ code: "KeyT", command: true }, "newTab"),
  bind({ code: "KeyP", command: true, alt: true }, "parkTab"),
]

export const closeKeys: Readonly<Record<TabSurface, readonly Binding<TabCommand>[]>> = {
  window: [bind({ code: "KeyW", command: true }, "closeTab")],
  browser: [
    bind({ code: "KeyW", command: true, alt: true }, "closeTab"),
    bind({ code: "KeyW", command: true, shift: true }, "closeTab"),
  ],
}

export const takesOver: readonly TabCommand[] = ["closeTab"]

export const tabKeys: Readonly<Record<TabKind, readonly Binding<TabCommand>[]>> = {
  lead: [],
  tasks: [],
  task: [],
  chats: [],
  artifacts: [],
  artifact: [],
  history: [],
  chat: [],
  terminal: [],
  browser: [bind({ code: "KeyL", command: true }, "focusAddress")],
  new: [bind({ code: "KeyL", command: true }, "focusAddress")],
}

const sameChord = (a: Chord, b: Chord) =>
  a.code === b.code &&
  Boolean(a.command) === Boolean(b.command) &&
  Boolean(a.shift) === Boolean(b.shift) &&
  Boolean(a.alt) === Boolean(b.alt) &&
  Boolean(a.control) === Boolean(b.control)

const resolved = new Map<string, readonly Binding<TabCommand>[]>()

export function keysFor(
  kind: TabKind,
  surface: TabSurface = "window",
): readonly Binding<TabCommand>[] {
  const key = `${surface}:${kind}`
  const known = resolved.get(key)
  if (known) return known
  const own = [...tabKeys[kind], ...closeKeys[surface]]
  const keys = [
    ...own,
    ...pageKeys.filter((page) => !own.some((each) => sameChord(each.chord, page.chord))),
  ]
  resolved.set(key, keys)
  return keys
}
