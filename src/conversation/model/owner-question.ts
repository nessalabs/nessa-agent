import { undoDiffers, undoLabels, type OwnerAskShown } from "./owner-ask"
import type { AskedQuestion } from "./question-deck"

export function ownerQuestion(ask: OwnerAskShown, folderHint: string): AskedQuestion {
  const undo = undoDiffers(ask)
  return {
    questionSetId: ask.askId,
    turnId: "",
    questionId: ask.askId,
    message: ask.summary || ask.question,
    questions: [
      {
        key: ask.askId,
        prompt: ask.question,
        multiSelect: false,
        freeText: true,
        required: false,
        options: ask.choices.map((choice, index) => ({
          value: choice.label,
          label: choice.label,
          description: [
            index === ask.recommended ? "Recommended." : "",
            choice.consequence,
            choice.picks === "folder" ? folderHint : "",
            index === ask.recommended ? ask.reason : "",
            undo && choice.undo ? `${undoLabels[choice.undo]}.` : "",
          ]
            .filter(Boolean)
            .join(" "),
        })),
      },
    ],
  }
}
