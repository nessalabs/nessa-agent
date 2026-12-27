import type { Trouble } from "./phone-session"
import type { PictureState } from "./picture-retry"

export type SimulatorRefusal = "denied" | "stopped" | "failed" | "unanswered"

const didNot = {
  start: "The phone didn’t start",
  stop: "The phone didn’t turn off",
  install: "The download didn’t begin",
  cancel: "The download couldn’t be cancelled",
  input: "The phone didn’t take that",
} as const

export type AskedOf = keyof typeof didNot

export function troubleOf(
  asked: AskedOf,
  { why, words }: { readonly why: SimulatorRefusal; readonly words?: string },
): Trouble {
  switch (why) {
    case "denied":
      return { words: "You can’t use simulators on this Mac" }
    case "stopped":
      return { words: "The phone was turned off" }
    case "unanswered":
      return { words: didNot[asked], reason: "Nessa didn’t get an answer" }
    case "failed":
      return { words: didNot[asked], ...(words ? { reason: words } : {}) }
  }
}

export function pictureNote({ is, failures }: PictureState): string | undefined {
  switch (is) {
    case "shown":
      return undefined
    case "opening":
      return failures > 0 ? "The picture stopped. Reconnecting" : undefined
    case "waiting":
      return "The picture stopped. Reconnecting"
    case "lost":
      return "Couldn’t reconnect"
    case "denied":
      return "You can’t see this phone"
  }
}
