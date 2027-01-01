import { messageAnswer, quotedMessageOf, type AnsweredAsk } from "../../../conversation"
import { withoutTheTellingLine } from "../../secrets/model/named-text"
import type { TurnMessage } from "./transcript"

export function sentAnswer(message: TurnMessage): AnsweredAsk | undefined {
  const [words, ...more] = message.parts
  if (
    !message.answered ||
    message.agent ||
    message.app ||
    message.plugin !== undefined ||
    message.personWords?.length ||
    message.localImages?.length ||
    words?.kind !== "text" ||
    more.length > 0 ||
    quotedMessageOf(words.text)
  )
    return undefined
  return messageAnswer(message.answered, withoutTheTellingLine(words.text).text)
}
