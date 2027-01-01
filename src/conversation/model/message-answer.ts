import type { AnsweredAsk } from "./answered-ask"
import { contentText } from "./content"
import type { UserTurn } from "./types"

export interface MessageAnswered {
  readonly askId: string
  readonly question: string
  readonly options: readonly string[]
  readonly picked?: number
}

const MOST_WORDS = 500

const startsWith = (said: string, label: string) =>
  said.slice(0, label.length).toLowerCase() === label.toLowerCase()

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
