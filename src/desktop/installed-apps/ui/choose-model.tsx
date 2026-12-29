import { useMemo, useRef, useState } from "react"
import { agentForProvider } from "../../model/composer-options"
import { CatalogueModelPicker } from "../../ui/catalogue-model-picker"
import { gatewayModels } from "../../workspace/application/workspace-state"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { sameModel } from "../../workspace/model/workspace-index"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import type { AskedModel, PickedModel } from "../model/app-pick"

export default function ChooseModel({
  value,
  onDone,
}: {
  value?: AskedModel
  onDone: (picked: PickedModel | null) => void
}) {
  const all = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, LOCAL_GATEWAY_ID),
  )
  const models = useMemo(
    () => all.filter(({ provider }) => agentForProvider(provider) !== undefined),
    [all],
  )
  const [shown, setShown] = useState<AskedModel | undefined>(value)
  const picked = useRef<PickedModel | null>(null)
  return (
    <CatalogueModelPicker
      open
      onOpenChange={(open) => {
        if (!open) onDone(picked.current)
      }}
      models={models}
      value={shown}
      level={shown?.level ?? null}
      onChange={(model, level) => {
        const agent = agentForProvider(model.provider)
        const listed = models.find((each) => sameModel(each, model))
        if (!agent || !listed) return
        const { provider, modelId, displayName: name } = listed
        picked.current = {
          provider,
          modelId,
          name,
          agent,
          ...(level === undefined ? {} : { level }),
        }
        setShown(picked.current)
      }}
      className="mounted-app-model-ask"
    />
  )
}
