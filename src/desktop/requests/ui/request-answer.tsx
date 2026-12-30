import { useMemo, useState } from "react"
import { CodeBlock } from "@nessa-ui/react/code-block"
import { EmptyState } from "@nessa-ui/react/empty-state"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { ColorSchemeCodeBlocks } from "../../ui/color-scheme-code-blocks"
import { contentOf, kindOf, sizeWords, statusWord, timeWords } from "../model/answer"
import type { Outcome } from "../model/page"
import type { Answer } from "../model/request"
import { cutWords, notAnsweredWords } from "../model/request-words"
import { readyToSend } from "../application/sendable"

const mostColored = 100_000

const portOf = ({ sent }: Outcome) => {
  const checked = readyToSend(sent)
  return "ready" in checked ? checked.ready.port : undefined
}

export function RequestAnswer({
  outcome,
  isChanged,
}: {
  outcome: Outcome
  isChanged: boolean
}) {
  if ("refused" in outcome) {
    const { title, words } = notAnsweredWords(outcome.refused, portOf(outcome))
    return (
      <div className="requests-none" role="alert">
        <EmptyState title={title} description={words} />
      </div>
    )
  }
  return <Answered answer={outcome.answer} isChanged={isChanged} />
}

function Answered({ answer, isChanged }: { answer: Answer; isChanged: boolean }) {
  const [part, setPart] = useState<"body" | "headers">("body")
  const { status, milliseconds, size, isCut, headers, leftOut } = answer
  const cut = cutWords(answer)
  return (
    <section className="requests-answer" aria-label="Answer">
      <div className="requests-status">
        <b role="status" data-kind={kindOf(status)}>
          {statusWord(status)}
        </b>
        <span>{timeWords(milliseconds)}</span>
        <span>{isCut ? `Over ${sizeWords(size)}` : sizeWords(size)}</span>
        <span className="requests-gap" />
        <SegmentedControl
          aria-label="Part of the answer"
          value={part}
          onValueChange={(next) => setPart(next === "headers" ? "headers" : "body")}
        >
          <SegmentedControlOption value="body">Body</SegmentedControlOption>
          <SegmentedControlOption value="headers">Headers</SegmentedControlOption>
        </SegmentedControl>
      </div>
      {isChanged ? (
        <p className="requests-note">The request has changed since this answer.</p>
      ) : null}
      {part === "headers" ? (
        <div className="requests-heads">
          <dl>
            {headers.map(({ name, value }, at) => (
              <div key={`${at} ${name}`}>
                <dt>{name}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
          {leftOut.length > 0 ? (
            <p className="requests-note">Nessa set these itself: {leftOut.join(", ")}.</p>
          ) : null}
        </div>
      ) : (
        <>
          {cut ? <p className="requests-note">{cut}</p> : null}
          <AnswerBody answer={answer} />
        </>
      )}
    </section>
  )
}

function AnswerBody({ answer }: { answer: Answer }) {
  const content = useMemo(() => contentOf(answer), [answer])
  if (content.is === "text")
    return content.language === "json" && content.text.length <= mostColored ? (
      <div className="requests-body">
        <ColorSchemeCodeBlocks>
          <CodeBlock code={content.text} language="json" />
        </ColorSchemeCodeBlocks>
      </div>
    ) : (
      <pre className="requests-body requests-plain" tabIndex={0}>
        {content.text}
      </pre>
    )
  const [title, words] =
    content.is === "nothing"
      ? ["No body", undefined]
      : content.is === "events"
        ? ["A stream of events", "Nessa can’t show one yet."]
        : ["Not text", [content.type, sizeWords(answer.size)].filter(Boolean).join(", ")]
  return (
    <div className="requests-none">
      <EmptyState title={title} description={words} />
    </div>
  )
}
