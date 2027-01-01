import type { AnsweredAsk } from "./answered-ask"
import type { OwnerAskShown } from "./owner-ask"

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

export function expectedAnswer(
  ask: Pick<OwnerAskShown, "askId" | "question" | "choices">,
  text: string,
): MessageAnswered {
  const said = text.trim().toLowerCase()
  const labels = ask.choices.map(({ label }) => label.trim().toLowerCase())
  const exact = labels.indexOf(said)
  const named = labels
    .filter((label) => said.startsWith(`${label}. `))
    .sort((a, b) => b.length - a.length)[0]
  const picked = exact >= 0 || named === undefined ? exact : labels.indexOf(named)
  return {
    askId: ask.askId,
    question: ask.question,
    options: ask.choices.map(({ label }) => label),
    ...(picked < 0 ? {} : { picked }),
  }
}

export function sameMessageAnswered(
  a: MessageAnswered | undefined,
  b: MessageAnswered | undefined,
): boolean {
  return a?.askId === b?.askId && a?.picked === b?.picked
}
