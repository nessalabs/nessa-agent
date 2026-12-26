import { useReducer } from "react"
import { ItemRow } from "../../../settings/ui/settings-controls"
import { CatalogueModelPicker } from "../../../ui/catalogue-model-picker"
import { channelFailure } from "../../application/ports"
import { gatewayModels } from "../../application/workspace-state"
import { setChannelDefaults } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import {
  defaultsReducer,
  idleDefaults,
  shownModel,
  type DefaultsFailure,
} from "../../model/project-defaults"
import type { ModelRef } from "../../model/workspace-index"

const defaultsFailureText: Record<DefaultsFailure, string> = {
  invalid: "That model can’t start chats here. Pick another.",
  not_allowed: "You can’t change this project.",
  unavailable: "Couldn’t save that. Try again in a moment.",
}

export function ChannelModelControl({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const channel = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const models = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, channel?.gatewayId ?? LOCAL_GATEWAY_ID),
  )
  const [state, step] = useReducer(defaultsReducer, idleDefaults)
  if (!channel?.defaults) return null
  const pick = (model: ModelRef) => {
    const seq = state.seq + 1
    step({ type: "pick", model })
    void dispatch(setChannelDefaults({ channelId, model }))
      .then((changed) =>
        step(
          changed
            ? { type: "saved", seq }
            : { type: "refused", seq, failure: "not_allowed" },
        ),
      )
      .catch((error: unknown) => {
        const failure = channelFailure(error)
        step({
          type: "refused",
          seq,
          failure:
            failure === "invalid" || failure === "not_allowed" ? failure : "unavailable",
        })
      })
  }
  return (
    <div
      role="group"
      aria-label="Model"
      aria-busy={state.kind === "saving" || undefined}
      data-channel-model={channelId}
    >
      <ItemRow
        label="Model"
        detail="For new chats. Existing chats keep theirs."
        control={
          <CatalogueModelPicker
            models={models}
            value={shownModel(state, channel.defaults.model)}
            onChange={pick}
            className="choice-menu-model"
          />
        }
      />
      {state.kind === "failed" ? (
        <p role="alert" className="channel-settings-failure">
          {defaultsFailureText[state.failure]}
        </p>
      ) : null}
    </div>
  )
}
