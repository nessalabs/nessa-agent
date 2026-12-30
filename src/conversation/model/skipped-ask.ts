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
  const question = [spoken(title), about].filter((part) => part !== undefined).join(" ")
  return { question: short(oneLine(question)), command }
}

export function skippedLine(call: MissedCall, agent: string): string {
  const { question, command } = asked(call, agent)
  return `Not answered: ${command === undefined ? question : short(oneLine(command))}`
}

export function askAgainWords(calls: readonly MissedCall[], agent: string): string {
  const questions = [
    ...new Set(
      calls.map((call) => asked(call, agent).question.replace(/[\u2068\u2069]/g, "")),
    ),
  ]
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
