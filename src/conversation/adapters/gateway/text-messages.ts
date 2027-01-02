import { createPeople } from "../../application/people"
import { createSendings } from "../../application/sendings"
import type { TextMessages } from "../../application/text-messages"
import { readPerson, type ReadsContacts } from "./person"
import { sendText, type SendsTexts } from "./send-text"

export function textMessagesThrough(
  connected: () => Promise<ReadsContacts & SendsTexts>,
): TextMessages {
  return {
    people: createPeople(async (address) => readPerson(await connected(), address)),
    sendings: createSendings(async (text) => sendText(await connected(), text)),
  }
}
