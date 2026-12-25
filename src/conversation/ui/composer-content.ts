import type { ChatComposerContent } from "@nessa-ui/react/chat-composer-editor"
import { contentText, type MessageContent } from "../model"

export const pastedTextLabel = (text: string) => `Pasted text (${text.length} chars)`

export function fromEditor(content: ChatComposerContent): MessageContent {
  const parts: MessageContent[number][] = []
  for (const part of content.parts) {
    if (part.type === "chip" && part.chip.kind === "pasted-text") {
      parts.push({ type: "pasted-text", id: part.chip.id, text: part.chip.textValue })
      continue
    }
    const text = part.type === "text" ? part.text : part.chip.textValue
    const last = parts.at(-1)
    if (last?.type === "text")
      parts[parts.length - 1] = { type: "text", text: last.text + text }
    else parts.push({ type: "text", text })
  }
  return parts
}

/** Restore a draft with the original pasted payloads, not their display labels. */
export function toEditor(content: MessageContent): ChatComposerContent {
  // Only what the editor can hold. File tiles live beside it, in the draft.
  const editable = content.filter(
    (part) => part.type === "text" || part.type === "pasted-text",
  )
  return {
    text: contentText(content),
    parts: editable.map((part) =>
      part.type === "text"
        ? part
        : {
            type: "chip",
            chip: {
              id: part.id,
              kind: "pasted-text",
              label: pastedTextLabel(part.text),
              textValue: part.text,
            },
          },
    ),
  }
}
