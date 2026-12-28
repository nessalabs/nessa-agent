import { useCallback } from "react"
import type { OpenPlace } from "../../widgets/model/widget-state"
import type { WidgetHost } from "../../widgets/ui/plugin"
import { useSubagentSelection } from "../adapters/react/source-context"
import { joinedSubagentId, subagentsPluginId } from "../application/ports"

export function useOpenSubagent(host: WidgetHost, place: OpenPlace) {
  const selection = useSubagentSelection()
  return useCallback(
    (target: { sessionId: string; sourceKey: string; sourceId: string }) => {
      selection.choose(
        target.sessionId,
        joinedSubagentId(target.sourceKey, target.sourceId),
      )
      host.openWidget({ plugin: subagentsPluginId, id: target.sessionId }, place)
    },
    [host, place, selection],
  )
}
