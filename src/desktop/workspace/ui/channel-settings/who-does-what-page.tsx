import { useCallback, useEffect, useReducer, useRef } from "react"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import { useDescribedAgents } from "../../../../onboarding/ui/use-described-agents"
import { agentForProvider } from "../../../model/composer-options"
import { Group, ItemRow, RowAction } from "../../../settings/ui/settings-controls"
import { ReadFailure } from "../../../teams"
import { CatalogueModelPicker } from "../../../ui/catalogue-model-picker"
import { channelFailure } from "../../application/ports"
import { gatewayModels } from "../../application/workspace-state"
import { readStepAgents, setStepAgents } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import {
  pickedSteps,
  readingStepAgents,
  restingSteps,
  shownStepAgents,
  stepAgentsReducer,
  suggestedProviders,
  type StepAgentsFailure,
  type StepChange,
  type WorkStep,
} from "../../model/step-agents"

const words: Record<WorkStep, { readonly label: string; readonly detail: string }> = {
  planning: { label: "Planning", detail: "Works out the steps first" },
  plan_review: { label: "Plan review", detail: "Looks for gaps in the plan" },
  work: { label: "Work", detail: "Does the task" },
  work_review: { label: "Work review", detail: "Checks the result" },
  docs: { label: "Docs", detail: "Writes down what was done" },
}

const failureText: Record<StepAgentsFailure, string> = {
  invalid: "That model can’t start here. Pick another.",
  not_allowed: "You can’t change this project.",
  unavailable: "Couldn’t save that. Try again in a moment.",
}

const list = new Intl.ListFormat("en", { type: "conjunction" })

export function WhoDoesWhatPage({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  useDescribedAgents()
  const gatewayId = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.gatewayId ?? LOCAL_GATEWAY_ID,
  )
  const models = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, gatewayId),
  )
  const [state, step] = useReducer(stepAgentsReducer, readingStepAgents)
  const saves = useRef({ seq: 0, last: Promise.resolve() })

  const read = useCallback(async () => {
    step({ type: "asked" })
    try {
      step({ type: "answered", agents: await dispatch(readStepAgents(channelId)) })
    } catch (error) {
      channelFailure(error)
      step({ type: "unanswered" })
    }
  }, [dispatch, channelId])
  useEffect(() => void read(), [read])

  const save = (change: StepChange) => {
    const seq = (saves.current.seq += 1)
    step({ type: "pick", seq, change })
    saves.current.last = saves.current.last.then(async () => {
      try {
        const agents = await dispatch(setStepAgents(channelId, change))
        step({ type: "saved", seq, agents })
      } catch (error) {
        const reason = channelFailure(error)
        const failure =
          reason === "invalid" || reason === "not_allowed" ? reason : "unavailable"
        step({ type: "refused", seq, failure })
        await read()
      }
    })
  }

  if (state.kind === "reading") return null
  if (state.kind === "unread")
    return (
      <ReadFailure
        text="Nessa couldn’t read which agents can start here."
        retry={() => void read()}
      />
    )
  const agents = shownStepAgents(state)
  const picked = pickedSteps(agents)
  const resting = restingSteps(agents)
  const names = suggestedProviders(agents).map((provider) => {
    const agent = agentForProvider(provider)
    return (agent && agentChoice(agent)?.name) ?? provider
  })
  const note =
    picked.length > 0
      ? "Your picks"
      : names.length > 0
        ? `Suggested for ${list.format(names)}`
        : "No agent is ready to start"
  return (
    <div data-step-agents={channelId} data-picked={picked.length}>
      <div className="project-steps-note">
        <span>{note}</span>
        {picked.length > 0 ? (
          <RowAction
            onClick={() => save({ steps: picked })}
            data-step-agents-suggested=""
          >
            Use suggested
          </RowAction>
        ) : null}
      </div>
      <Group>
        {agents.map(({ step: id, used, picked: own }) => {
          const shown = own ?? used
          return (
            <ItemRow
              key={id}
              data-step-agent={id}
              label={words[id].label}
              detail={
                resting.includes(id)
                  ? "Can’t start right now, so the suggestion does it"
                  : words[id].detail
              }
              control={
                <CatalogueModelPicker
                  models={models}
                  value={shown?.model}
                  level={shown?.level ?? null}
                  onChange={(model, level) =>
                    save({
                      steps: [id],
                      pick: { model, ...(level === undefined ? {} : { level }) },
                    })
                  }
                  className="choice-menu-model"
                />
              }
            />
          )
        })}
      </Group>
      {state.failure ? (
        <p role="alert" className="channel-settings-failure">
          {failureText[state.failure]}
        </p>
      ) : null}
    </div>
  )
}
