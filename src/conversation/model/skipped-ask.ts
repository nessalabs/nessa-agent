import { askWords } from "./permission-words"
import { spoken } from "./said"

export interface SkippedAsk {
  readonly toolId: string
  readonly toolName: string
}

export interface MissedCall {
  readonly skipped: SkippedAsk
  readonly argumentsJson: string
}

const LONGEST_ASKED = 300
const LONGEST_REPEATED = 80

const short = (words: string) =>
  words.length <= LONGEST_ASKED ? words : `${words.slice(0, LONGEST_ASKED - 1)}…`

const oneLine = (words: string) => words.replace(/\s+/g, " ").trim()

function asked({ skipped, argumentsJson }: MissedCall, agent: string) {
  const { title, detail, command } = askWords(
    {
      reviewId: "",
      turnId: "",
      permissionId: "",
      toolId: skipped.toolId,
      title: "",
      toolName: skipped.toolName,
      argumentsJson,
      options: [],
      origin: { kind: "harness" },
      ask: "tool",
    },
    agent,
  )
  const about = command ?? (detail === undefined ? undefined : spoken(detail))
  return { title: spoken(title), about: about?.trim(), command }
}

const joined = (...parts: readonly (string | undefined)[]) =>
  oneLine(parts.filter((part) => part !== undefined).join(" "))

export function skippedLine(call: MissedCall, agent: string): string {
  const { title, about, command } = asked(call, agent)
  return `Not answered: ${short(command === undefined ? joined(title, about) : oneLine(command))}`
}

const readsInAMessage = (about: string | undefined) =>
  about !== undefined &&
  about.length <= LONGEST_REPEATED &&
  !about.includes("\n") &&
  !about.includes("://")

export function askAgainWords(calls: readonly MissedCall[], agent: string): string {
  const missed = new Map<string, Set<string>>()
  for (const call of calls) {
    const { title, about } = asked(call, agent)
    const said = joined(title, readsInAMessage(about) ? about : undefined).replace(
      /[\u2068\u2069]/g,
      "",
    )
    missed.set(said, (missed.get(said) ?? new Set()).add(joined(title, about)))
  }
  const questions = [...missed].map(([said, { size }]) =>
    size === 1 ? said : `${said} (${size} different ones)`,
  )
  return questions.length === 1
    ? `I missed this question: ${questions[0]}\nPlease ask me again.`
    : `I missed these questions:\n${questions.map((question) => `- ${question}`).join("\n")}\nPlease ask me again.`
}

export function offersAskAgain(chat: {
  readonly newest: boolean
  readonly waiting: number
  readonly reachable: boolean
}): boolean {
  return chat.newest && chat.waiting === 0 && chat.reachable
}
