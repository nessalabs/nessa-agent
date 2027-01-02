import { useRef, useState } from "react"
import type { ChatComposerEditorHandle } from "@nessa-ui/react/chat-composer-editor"
import { ChatComposerMarkdownEditor } from "@nessa-ui/react/chat-composer-markdown-editor"
import { PillComposer, PillComposerRow } from "@nessa-ui/react/pill-composer"
import { ANSWER_HINT, textContent, type OwnerAskView } from "../../conversation"
import { AskCard } from "../../conversation/ask"
import { ComposerTray } from "../ui/composer-tray"
import { PanelOwnerScreening, useOwnerQuestion } from "../ui/owner-ask"

const ask: OwnerAskView = {
  askId: "preview",
  question: "Retry failed payment events in place, or through a queue?",
  summary: "About 40 events a day fail while the database is busy.",
  choices: [
    {
      label: "Retry in place",
      consequence: "Tries three times, then logs it.",
      undo: "easy",
    },
    {
      label: "Add a retry queue",
      consequence: "Failed events wait and replay in order.",
      undo: "costly",
    },
  ],
  recommended: 1,
  reason: "A refund must not arrive before its charge.",
}

export function DecisionPreview({ name }: { name: string }) {
  const editor = useRef<ChatComposerEditorHandle>(null)
  const [draft, setDraft] = useState("")
  const shown = name === "screening" ? { ...ask, screeningDeadlineMs: 60_000 } : ask
  const asks = useOwnerQuestion(
    shown,
    async () => (name === "failed" ? "failed" : "sent"),
    { gatewayAvailable: true, drawn: true },
  )
  return (
    <PillComposer
      generating={false}
      onSubmit={(event) => {
        event.preventDefault()
        asks.say(textContent(draft), () => editor.current?.clear())
      }}
    >
      <PanelOwnerScreening ask={shown} />
      <AskCard
        asks={asks}
        named={asks.named(textContent(draft))}
        gatewayAvailable
        onEnd={() => editor.current?.focus()}
      />
      <PillComposerRow>
        <ComposerTray
          disabled={false}
          onChoose={() => {}}
          onSignOut={() => {}}
          onOpenNessa={() => {}}
          approval={undefined}
        />
        <ChatComposerMarkdownEditor
          ref={editor}
          placeholder={name === "screening" ? "Ask me anything" : ANSWER_HINT}
          onContentChange={({ text }) => setDraft(text)}
          aria-label="Message"
        />
      </PillComposerRow>
    </PillComposer>
  )
}
