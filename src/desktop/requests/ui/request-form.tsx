import { useId, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { ChoiceMenu } from "../../ui/choice-menu"
import { composing } from "../../../dom/composing"
import type { RequestText } from "../model/request"
import { hindranceWords, targetWords } from "../model/request-words"
import { readyToSend } from "../application/sendable"
import { sendable } from "../model/to-send"
import { MethodWord } from "./method-word"

type Part = "body" | "headers"

const linesIn = (text: string) =>
  text.split("\n").filter((line) => line.trim() !== "").length

export function RequestForm({
  text,
  isSending,
  onType,
  onSend,
}: {
  text: RequestText
  isSending: boolean
  onType: (text: RequestText) => void
  onSend: () => void
}) {
  const [part, setPart] = useState<Part>(() =>
    text.body === "" && text.bodyFile === undefined && text.headers !== ""
      ? "headers"
      : "body",
  )
  const note = useId()
  const checked = readyToSend(text)
  const isReady = "ready" in checked && !isSending
  const send = () => {
    if (isReady) onSend()
  }
  const method = text.method.toUpperCase()
  const methods = [
    ...sendable,
    ...(sendable.some((each) => each === method) ? [] : [method]),
  ]
  const headers = linesIn(text.headers)
  return (
    <form
      className="requests-form"
      aria-label="Request"
      data-escape-cancels=""
      onSubmit={(event) => {
        event.preventDefault()
        send()
      }}
      onKeyDown={(event) => {
        if (composing(event)) return
        if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
          event.preventDefault()
          send()
        }
        const { target, currentTarget } = event
        if (
          event.key === "Escape" &&
          target instanceof HTMLElement &&
          currentTarget.contains(target)
        )
          target.blur()
      }}
    >
      <div className="requests-line">
        <ChoiceMenu
          label="Method"
          className="requests-method-choice"
          align="start"
          value={method}
          options={methods.map((each) => ({
            id: each,
            label: each,
            face: <MethodWord method={each} />,
          }))}
          onChange={(next) => onType({ ...text, method: next })}
        />
        <Input
          aria-label="Address"
          aria-describedby={note}
          className="requests-address"
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          value={text.address}
          onChange={(event) => onType({ ...text, address: event.target.value })}
        />
        <Button
          type="submit"
          size="sm"
          className="requests-send"
          aria-disabled={!isReady || undefined}
          aria-describedby={note}
        >
          {isSending ? "Sending" : "Send"}
        </Button>
      </div>
      <p
        id={note}
        className="requests-target"
        data-hindered={"not" in checked || undefined}
      >
        {"ready" in checked ? (
          <>
            Sends <MethodWord method={checked.ready.method} /> to{" "}
            <bdi>{targetWords(checked.ready)}</bdi>
          </>
        ) : (
          hindranceWords(checked.not)
        )}
      </p>
      <div className="requests-parts">
        <SegmentedControl
          aria-label="Part of the request"
          value={part}
          onValueChange={(next) => setPart(next === "headers" ? "headers" : "body")}
        >
          <SegmentedControlOption value="body">Body</SegmentedControlOption>
          <SegmentedControlOption value="headers">
            {headers === 0 ? "Headers" : `Headers ${headers}`}
          </SegmentedControlOption>
        </SegmentedControl>
        {"ready" in checked && checked.ready.bracesInBody !== undefined ? (
          <span className="requests-note">
            {`{{${checked.ready.bracesInBody}}} is sent as it stands.`}
          </span>
        ) : null}
      </div>
      <textarea
        key={part}
        aria-label={part === "body" ? "Body" : "Headers"}
        placeholder={part === "body" ? "No body" : "Accept: application/json"}
        spellCheck={false}
        rows={Math.min(8, Math.max(3, text[part].split("\n").length))}
        value={text[part]}
        onChange={(event) => onType({ ...text, [part]: event.target.value })}
      />
    </form>
  )
}
