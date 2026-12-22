/**
 * The window's keyboard: chords as data, bound to commands. Whoever owns
 * some keys lists the chords it binds to which commands (the workspace's
 * `workspace/ui/layouts/shortcuts.ts`, the window's zoom in
 * `window-zoom.ts`); the keyboard hook and every label read that one list,
 * so a menu never names a chord that does something else. How a chord is
 * matched and written on this platform is `model/keyboard.ts`'s, not this
 * file's.
 */
import { useEffect, useRef } from "react"
import { isMac } from "./platform"
import {
  chordEvent,
  chordLabel,
  chordShortcut,
  matchesChord,
  type Chord,
  type ChordEvent,
} from "../model/keyboard"

export interface Binding<Command extends string> {
  readonly chord: Chord
  readonly command: Command
}

/** The label of the first chord bound to `command`, for a menu or tooltip. */
export function labelOf<Command extends string>(
  bindings: readonly Binding<Command>[],
  command: Command,
): string | undefined {
  const binding = bindings.find((candidate) => candidate.command === command)
  return binding ? chordLabel(binding.chord, isMac) : undefined
}

/** The first chord bound to `command`, as `aria-keyshortcuts` names it. */
export function shortcutOf<Command extends string>(
  bindings: readonly Binding<Command>[],
  command: Command,
): string | undefined {
  const binding = bindings.find((candidate) => candidate.command === command)
  return binding ? chordShortcut(binding.chord, isMac) : undefined
}

export function pressOf<Command extends string>(
  bindings: readonly Binding<Command>[],
  command: Command,
): ChordEvent | undefined {
  const binding = bindings.find((candidate) => candidate.command === command)
  return binding ? chordEvent(binding.chord, isMac) : undefined
}

const taken = new WeakSet<Event>()

const typing = ({ target }: KeyboardEvent) =>
  target instanceof HTMLElement &&
  (target.isContentEditable || target.matches("input, textarea, select"))

/**
 * Runs the command a window-wide key event is bound to. The listener is bound
 * once and reads the latest `run` through a ref, so a render never rebinds it.
 * A matched binding owns the key even when its action is unavailable
 * (`key-bindings.test.ts`); command availability does not release native defaults.
 *
 * With `over`, these keys hear each event first and the window's keys skip
 * any event `run` takes; `run` answering `false` passes it on.
 */
export function useKeyBindings<Command extends string>(
  bindings: readonly Binding<Command>[],
  run: (command: Command, event: KeyboardEvent) => boolean | void,
  { over = false }: { over?: boolean } = {},
): void {
  const latest = useRef({ bindings, run })
  latest.current = { bindings, run }
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (taken.has(event)) return
      const { bindings, run } = latest.current
      const binding = bindings.find((candidate) =>
        matchesChord(event, candidate.chord, isMac),
      )
      if (!binding) return
      if (over && !isMac && event.getModifierState("AltGraph") && typing(event)) return
      event.preventDefault()
      let answer: boolean | void = undefined
      try {
        answer = run(binding.command, event)
      } finally {
        if (over && answer !== false) taken.add(event)
      }
    }
    window.addEventListener("keydown", onKeyDown, over)
    return () => window.removeEventListener("keydown", onKeyDown, over)
  }, [over])
}
