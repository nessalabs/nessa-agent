import type { Chord } from "../../../model/keyboard"
import type { Binding } from "../../../adapters/key-bindings"

export type OverviewCommand =
  | "once"
  | "always"
  | "deny"
  | "open"
  | "next"
  | "previous"
  | "first"
  | "last"
  | "leave"
  | "reply"

const bind = (chord: Chord, command: OverviewCommand): Binding<OverviewCommand> => ({
  chord,
  command,
})

export const overviewKeys: readonly Binding<OverviewCommand>[] = [
  bind({ code: "Enter", command: true }, "once"),
  bind({ code: "NumpadEnter", command: true }, "once"),
  bind({ code: "Enter", command: true, alt: true }, "always"),
  bind({ code: "Backspace", command: true }, "deny"),
  bind({ code: "Enter" }, "open"),
  bind({ code: "NumpadEnter" }, "open"),
  bind({ code: "ArrowDown" }, "next"),
  bind({ code: "ArrowUp" }, "previous"),
  bind({ code: "Home" }, "first"),
  bind({ code: "End" }, "last"),
  bind({ code: "Escape" }, "leave"),
  bind({ code: "KeyR", command: true }, "reply"),
]
