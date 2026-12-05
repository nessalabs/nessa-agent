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
import { chordLabel, chordShortcut, matchesChord, type Chord } from "../model/keyboard"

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

/** Key events a page's own keys took: the window's keys leave them alone. */
const taken = new WeakSet<Event>()

/**
 * Runs the command a window-wide key event is bound to. The listener is bound
 * once and reads the latest `run` through a ref, so a render never rebinds it.
 * A matched binding owns the key even when its action is unavailable
 * (`key-bindings.test.ts`); command availability does not release native defaults.
 *
 * `over` is for a page inside the window that answers some of the window's
 * own chords for itself (a project page's ⌘W closes its tab, where the
 * window's closes a pane). Its keys hear each event first, and when `run`
 * takes it (anything but `false`), the window's keys never see it; when `run`
 * answers `false` (the page is covered, say), the window's keys still get it.
 * Either way the matched key is owned, as above. Which chords a page may take over is the
 * page's own list to say.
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
      event.preventDefault()
      if (run(binding.command, event) !== false && over) taken.add(event)
    }
    // A page's keys listen as the event comes down, so they hear it before
    // the window's, whatever order the two were mounted in.
    window.addEventListener("keydown", onKeyDown, over)
    return () => window.removeEventListener("keydown", onKeyDown, over)
  }, [over])
}
