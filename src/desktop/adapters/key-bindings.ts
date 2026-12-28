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

export function labelOf<Command extends string>(
  bindings: readonly Binding<Command>[],
  command: Command,
): string | undefined {
  const binding = bindings.find((candidate) => candidate.command === command)
  return binding ? chordLabel(binding.chord, isMac) : undefined
}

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
