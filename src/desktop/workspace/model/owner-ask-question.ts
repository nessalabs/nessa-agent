import type { AskedQuestion } from "../../../conversation"
import type { OwnerAsk } from "./workspace-index"

export function ownerAskQuestion(ask: OwnerAsk): AskedQuestion {
  return {
    questionSetId: ask.askId,
    turnId: ask.askId,
    questionId: ask.askId,
    message: ask.question,
    questions: [
      {
        key: ask.askId,
        prompt: ask.question,
        multiSelect: false,
        freeText: true,
        required: false,
        options: ask.choices.map(({ label, consequence }, at) => ({
          value: label,
          label,
          description:
            at === ask.recommended ? `Recommended. ${consequence}` : consequence,
        })),
      },
    ],
  }
}
