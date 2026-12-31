import { useEffect, useRef } from "react"
import { Button } from "@nessa-ui/react/button"
import { wholeLabel as count } from "../../model/counts"
import { ChoiceMenu } from "../../ui/choice-menu"
import { useCopy } from "../../ui/use-copy"
import type { ScorecardAgent, SteerPlace } from "../model/scorecard"
import { sendRefusalWords } from "../model/words"
import type { SteerDraft } from "./use-steer-draft"

export function SendSteers({
  steerIds,
  place,
  isWaiting,
  agents,
  steersCommand,
  draft,
}: {
  steerIds: readonly string[]
  place: SteerPlace
  isWaiting: boolean
  agents: readonly ScorecardAgent[]
  steersCommand: ((steerIds: readonly string[]) => string) | undefined
  draft: SteerDraft
}) {
  const { state, refused, open, cancel, send } = draft.sender
  const { text } = draft
  const agentId = agents.some(({ id }) => id === draft.agentId)
    ? draft.agentId
    : agents[0]?.id
  const start = useRef<HTMLButtonElement>(null)
  const wasOpen = useRef(false)
  const isOpen = state !== "closed"
  useEffect(() => {
    if (wasOpen.current && !isOpen) start.current?.focus()
    wasOpen.current = isOpen
  }, [isOpen])
  if (!isOpen)
    return (
      <footer className="scorecard-foot">
        <span className="scorecard-foot-words" role="status">
          {count(steerIds.length)} selected
        </span>
        <span className="scorecard-foot-acts">
          {steersCommand ? <CopyCommand command={steersCommand(steerIds)} /> : null}
          <Button
            ref={start}
            type="button"
            size="sm"
            disabled={isWaiting || agents.length === 0}
            onClick={open}
          >
            Send to an agent
          </Button>
        </span>
      </footer>
    )
  const isSending = state === "sending"
  const cannotSend = isSending || isWaiting || !text.trim() || agentId === undefined
  return (
    <form
      className="scorecard-foot scorecard-send"
      onSubmit={(event) => {
        event.preventDefault()
        if (!cannotSend) send({ steerIds, prompt: text.trim(), agentId, place })
      }}
    >
      <textarea
        aria-label="What the agent should do"
        autoFocus
        rows={3}
        value={text}
        readOnly={isSending}
        onChange={(event) => draft.onText(event.target.value)}
      />
      <p role={refused === null ? undefined : "alert"}>
        {refused === null
          ? `${count(steerIds.length)} ${steerIds.length === 1 ? "steer" : "steers"}, each with what happened before and after.`
          : sendRefusalWords[refused]}
      </p>
      <div className="scorecard-send-acts">
        <ChoiceMenu
          label="Agent"
          align="start"
          value={agentId}
          options={agents.map(({ id, name }) => ({ id, label: name }))}
          onChange={draft.onAgent}
          busy={isSending}
        />
        <span />
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={isSending}
          onClick={cancel}
        >
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={cannotSend}>
          {isSending ? "Starting" : "Start chat"}
        </Button>
      </div>
    </form>
  )
}

function CopyCommand({ command }: { command: string }) {
  const copied = useCopy(command)
  if (!copied) return null
  return (
    <Button type="button" variant="ghost" size="sm" onClick={copied.copy}>
      {copied.said === "copied"
        ? "Copied"
        : copied.said === "refused"
          ? "Not copied"
          : "Copy as command"}
    </Button>
  )
}
