import { Button } from "@nessa-ui/react/button"
import { useState } from "react"
import { named, Saying, spoken } from "../../../../conversation"
import { DesktopIcon } from "../../../ui/icons"
import { sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel, selectSession } from "../../adapters/store/selectors"
import type { ChatSetup, SetupState, SetupStep } from "../../model/chat-setup"
import { useSetup } from "../chrome/setup-source"
import { WorkingWords } from "../chrome/working-words"
import { askToLook, refusedWords, troubleWords } from "./setup-words"
import "./publish-ask-card.css"
import "./setup-card.css"

type Steps = {
  state: SetupState
  step: (step: SetupStep, first?: () => Promise<boolean>) => Promise<void>
}

export function SetupCard({ sessionId }: { sessionId: string }) {
  const { state, isWorking, step } = useSetup(sessionId)
  const { setup } = state
  switch (setup?.state) {
    case "asks":
      return isWorking ? null : (
        <SetupQuestion sessionId={sessionId} setup={setup} state={state} step={step} />
      )
    case "running":
      return (
        <div className="workspace-live" role="status" data-chat-setup="running">
          <WorkingWords working settled>
            Getting the project ready
          </WorkingWords>
        </div>
      )
    case "failed":
      return <SetupFailed sessionId={sessionId} setup={setup} state={state} step={step} />
    case "done":
    case undefined:
      return null
  }
}

function SetupQuestion({
  sessionId,
  setup,
  state,
  step,
}: Steps & { sessionId: string; setup: ChatSetup }) {
  const project = useWorkspaceSelector((all) => {
    const channelId = selectSession(all, sessionId)?.channelId
    return channelId === undefined ? undefined : selectChannel(all, channelId)?.name
  })
  const isBusy = state.doing !== null
  const title = [
    "Get ",
    project === undefined ? "the project" : named(project),
    " ready for each new chat?",
  ]
  const answer = (allows: boolean) =>
    void step({ kind: "answer", commands: setup.commands, allows })
  return (
    <div
      className="publish-ask"
      role="group"
      aria-label={spoken(title)}
      data-chat-setup="asks"
    >
      <strong className="publish-ask-title">
        <Saying said={title} />
      </strong>
      <div className="publish-ask-facts">
        <span>When one starts, Nessa runs:</span>
        <ul className="setup-commands">
          {setup.commands.map((command) => (
            <li key={command}>{command}</li>
          ))}
        </ul>
      </div>
      <Refused state={state} />
      <div className="publish-ask-answers" data-end="">
        <Button
          variant="tinted"
          size="30"
          disabled={isBusy}
          onClick={() => answer(false)}
        >
          Don’t run
        </Button>
        <Button
          variant="inverse"
          size="30"
          disabled={isBusy}
          onClick={() => answer(true)}
        >
          Run
        </Button>
      </div>
    </div>
  )
}

function SetupFailed({
  sessionId,
  setup,
  state,
  step,
}: Steps & { sessionId: string; setup: Extract<ChatSetup, { state: "failed" }> }) {
  const dispatch = useWorkspaceDispatch()
  const [isOpen, setOpen] = useState(false)
  const isBusy = state.doing !== null
  const asksToLook = () =>
    step({ kind: "close" }, async () => {
      const text = askToLook(setup)
      const asked = sendMessage({ sessionId, text, initiator: "person" })
      return (await dispatch(asked)) === "sent"
    })
  return (
    <div
      className="publish-ask"
      role="group"
      aria-label="The project isn’t ready"
      data-chat-setup="failed"
    >
      <div className="setup-head">
        <strong className="publish-ask-title">The project isn’t ready</strong>
        <Button
          variant="plain"
          size="icon-sm"
          aria-label="Close"
          disabled={isBusy}
          onClick={() => void step({ kind: "close" })}
        >
          <DesktopIcon name="close" aria-hidden="true" />
        </Button>
      </div>
      <div className="publish-ask-facts">
        <span>{troubleWords(setup)}</span>
        {setup.said === "" ? null : (
          <>
            <button
              type="button"
              className="setup-more"
              aria-expanded={isOpen}
              onClick={() => setOpen(!isOpen)}
            >
              {isOpen ? "Hide log" : "Show log"}
            </button>
            {isOpen ? (
              <pre className="setup-log" tabIndex={0}>
                {setup.said}
              </pre>
            ) : null}
          </>
        )}
      </div>
      <Refused state={state} />
      <div className="publish-ask-answers" data-end="">
        <Button
          variant="tinted"
          size="30"
          disabled={isBusy}
          onClick={() => void step({ kind: "again" })}
        >
          Try again
        </Button>
        <Button
          variant="inverse"
          size="30"
          disabled={isBusy}
          onClick={() => void asksToLook()}
        >
          Ask the agent to look
        </Button>
      </div>
    </div>
  )
}

const Refused = ({ state: { refused } }: { state: SetupState }) => (
  <span className="setup-refused" role="status">
    {refused === null ? null : refusedWords(refused)}
  </span>
)
