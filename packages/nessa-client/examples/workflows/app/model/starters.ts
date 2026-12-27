import type { AddedKind } from "./form"

export interface Starter {
  readonly name: string
  readonly line: string
  readonly words: string
  readonly byItself: boolean
  readonly steps: readonly AddedKind[]
}

export const starters: readonly Starter[] = [
  {
    name: "Morning news",
    line: "Every day at 8, an agent writes you a short summary.",
    words:
      "Every morning at 8, find today's most important news and write me a short summary.",
    byItself: true,
    steps: ["agent"],
  },
  {
    name: "Check refunds",
    line: "Small ones go through. Big ones wait for your yes.",
    words:
      "When I press Run, read the new refund requests. If one is over $50, ask me first. Then write the reply.",
    byItself: false,
    steps: ["agent", "ask", "agent"],
  },
  {
    name: "Weekly report",
    line: "On Monday, the numbers are fetched and written up.",
    words: "Every Monday at 9, get last week's numbers and write a one-page report.",
    byItself: true,
    steps: ["agent", "script", "agent"],
  },
]

export const starterName = (words: string): string | undefined =>
  starters.find((starter) => starter.words === words.trim())?.name
