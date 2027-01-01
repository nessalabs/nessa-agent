import type { AnsweredAsk } from "./answered-ask"
import { contentText, type MessageContent } from "./content"
import type { Turn, UserTurn } from "./types"

export interface MessageAnswered {
  readonly askId: string
  readonly question: string
  readonly options: readonly string[]
  readonly picked?: number
}

export type AskedDecision = Omit<MessageAnswered, "picked">

const MOST_WORDS = 500

const startsWith = (said: string, label: string) =>
  said.slice(0, label.length).toLowerCase() === label.toLowerCase()

function namedChoice(options: readonly string[], text: string): number | undefined {
  const said = text.trim()
  const labels = options.map((option) => option.trim())
  const exact = labels.findIndex(
    (label) => said.length === label.length && startsWith(said, label),
  )
  if (exact >= 0) return exact
  return labels.reduce<number | undefined>(
    (best, label, index) =>
      startsWith(said, label) &&
      said.slice(label.length).startsWith(". ") &&
      label.length >= (best === undefined ? 0 : (labels[best] ?? "").length)
        ? index
        : best,
    undefined,
  )
}

export function expectedAnswer(
  { askId, question, options }: AskedDecision,
  content: MessageContent,
  turns: readonly Turn[],
): MessageAnswered | undefined {
  const answeredAlready = turns.some(
    (turn) =>
      turn.from === "user" &&
      turn.answered?.askId === askId &&
      turn.receipt !== "failed" &&
      !turn.notSent,
  )
  if (answeredAlready) return undefined
  const picked = namedChoice(options, contentText(content))
  return { askId, question, options, ...(picked === undefined ? {} : { picked }) }
}

export function messageAnswer(
  { askId, question, options, picked }: MessageAnswered,
  message: string,
): AnsweredAsk | undefined {
  const said = message.trim()
  const label = picked === undefined ? undefined : options[picked]
  if (label !== undefined && !startsWith(said, label)) return undefined
  const ownWords =
    label === undefined ? said : said.slice(label.length).replace(/^\. /, "").trim()
  if (ownWords.length > MOST_WORDS || (label === undefined && !ownWords)) return undefined
  return {
    message: question,
    questions: [
      {
        key: askId,
        prompt: question,
        options: options.map((option, index) => ({
          value: String(index),
          label: option,
        })),
      },
    ],
    choices: [
      {
        key: askId,
        values: label === undefined ? [] : [String(picked)],
        ...(ownWords ? { ownWords } : {}),
      },
    ],
  }
}

export function turnAnswer(
  turn: Pick<UserTurn, "answered" | "agent" | "plugin" | "content">,
): AnsweredAsk | undefined {
  const wordsAlone = turn.content.every(
    ({ type }) => type === "text" || type === "pasted-text",
  )
  return turn.answered && !turn.agent && turn.plugin === undefined && wordsAlone
    ? messageAnswer(turn.answered, contentText(turn.content))
    : undefined
}

export function sameMessageAnswered(
  a: MessageAnswered | undefined,
  b: MessageAnswered | undefined,
): boolean {
  return a?.askId === b?.askId && a?.picked === b?.picked
}
