import { useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ChoiceMenu } from "../../ui/choice-menu"
import { useCopy } from "../../ui/use-copy"
import { unanswered, type Answer } from "../application/ports"
import type { ScorecardAgent, SteerPlace, SteerSend } from "../model/scorecard"
import { count, sendPrompt } from "../model/words"

export function SendSteers({
  steerIds,
  place,
  sentBefore,
  isWaiting,
  agents,
  steersCommand,
  onSend,
  onOpenChat,
}: {
  steerIds: readonly string[]
  place: SteerPlace
  sentBefore: number
  isWaiting: boolean
  agents: readonly ScorecardAgent[]
  steersCommand: ((steerIds: readonly string[]) => string) | undefined
  onSend: (send: SteerSend) => Promise<Answer<{ readonly sessionId: string }>>
  onOpenChat: (sessionId: string) => void
}) {
  const [isWriting, setIsWriting] = useState(false)
  const [text, setText] = useState(sendPrompt)
  const [agentId, setAgentId] = useState(agents[0]?.id)
  const [state, setState] = useState<"idle" | "sending" | "refused">("idle")
  const start = useRef<HTMLButtonElement>(null)
  const cancel = () => {
    setIsWriting(false)
    setState("idle")
    requestAnimationFrame(() => start.current?.focus())
  }
  if (!isWriting)
    return (
      <footer className="scorecard-foot">
        <span className="scorecard-foot-words" role="status">
          {count(steerIds.length)} selected
        </span>
        {steersCommand ? <CopyCommand command={steersCommand(steerIds)} /> : null}
        <Button
          ref={start}
          type="button"
          size="sm"
          disabled={isWaiting || agents.length === 0}
          onClick={() => setIsWriting(true)}
        >
          Send to an agent
        </Button>
      </footer>
    )
  const isSending = state === "sending"
  const send = async () => {
    if (agentId === undefined || isSending || isWaiting || !text.trim()) return
    setState("sending")
    const answer = await onSend({ steerIds, prompt: text.trim(), agentId, place }).catch(
      () => unanswered,
    )
    if (answer.ok) onOpenChat(answer.value.sessionId)
    else setState("refused")
  }
  return (
    <form
      className="scorecard-foot scorecard-send"
      data-escape-cancels=""
      onKeyDown={(event) => {
        const isHere = event.currentTarget.contains(event.target as Node)
        if (event.key !== "Escape" || !isHere || event.nativeEvent.isComposing) return
        event.stopPropagation()
        cancel()
      }}
      onSubmit={(event) => {
        event.preventDefault()
        void send()
      }}
    >
      <textarea
        aria-label="What the agent should do"
        autoFocus
        rows={3}
        value={text}
        readOnly={isSending}
        onChange={(event) => setText(event.target.value)}
      />
      <p role={state === "refused" ? "alert" : undefined}>
        {state === "refused"
          ? "That did not send. Try again."
          : `${count(steerIds.length)} ${steerIds.length === 1 ? "steer" : "steers"}, each with what happened before and after.${
              place !== "chat" && sentBefore > 0
                ? ` The ${count(sentBefore)} you sent before go along, so it can spot repeats.`
                : ""
            }`}
      </p>
      <div className="scorecard-send-acts">
        <ChoiceMenu
          label="Agent"
          align="start"
          value={agentId}
          options={agents.map(({ id, name }) => ({ id, label: name }))}
          onChange={setAgentId}
          busy={isSending}
        />
        <span />
        <Button type="button" variant="ghost" size="sm" onClick={cancel}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={isSending || isWaiting || !text.trim()}>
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
