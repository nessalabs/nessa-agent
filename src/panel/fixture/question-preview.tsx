import { configureStore } from "@reduxjs/toolkit"
import { useRef, useState } from "react"
import { Provider } from "react-redux"
import type { ChatComposerEditorHandle } from "@nessa-ui/react/chat-composer-editor"
import { ChatComposerMarkdownEditor } from "@nessa-ui/react/chat-composer-markdown-editor"
import { PillComposer, PillComposerRow } from "@nessa-ui/react/pill-composer"
import { ANSWER_HINT, textContent } from "../../conversation"
import { AskCard, useQuestionAsks } from "../../conversation/ask"
import { ComposerTray } from "../ui/composer-tray"
import { questionSamples } from "./question-samples"

const store = configureStore({ reducer: () => ({}) })

function Asked({ name }: { name: string }) {
  const editor = useRef<ChatComposerEditorHandle>(null)
  const [conversation] = useState(() => ({
    id: "preview",
    serverConversationId: "preview",
    controlPending: name === "pending",
    remote: {
      questions: Object.hasOwn(questionSamples, name)
        ? [...questionSamples[name as keyof typeof questionSamples]]
        : [...questionSamples.one],
      questionsWaiting: [],
    },
  }))
  const loading = name === "loading" || name === "failed"
  const asks = useQuestionAsks(
    loading
      ? {
          ...conversation,
          remote: {
            questions: [],
            questionsWaiting: [
              { questionSetId: "q", message: "Which one?", failed: name === "failed" },
            ],
          },
        }
      : conversation,
    { gatewayAvailable: true, drawn: true },
  )
  const [draft, setDraft] = useState("")
  const focus = () => editor.current?.focus()
  return (
    <PillComposer
      generating={false}
      onSubmit={(event) => {
        event.preventDefault()
        const text = editor.current?.getContent().text ?? ""
        asks.say(textContent(text), () => editor.current?.clear())
      }}
    >
      <AskCard
        asks={asks}
        named={asks.named(textContent(draft))}
        gatewayAvailable
        onEnd={focus}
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
          placeholder={ANSWER_HINT}
          onContentChange={({ text }) => setDraft(text)}
          aria-label="Message"
        />
      </PillComposerRow>
    </PillComposer>
  )
}

export function QuestionPreview({ name }: { name: string }) {
  return (
    <Provider store={store}>
      <Asked name={name} />
    </Provider>
  )
}
