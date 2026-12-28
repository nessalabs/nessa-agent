import { Suspense, useMemo, useSyncExternalStore, type ComponentProps } from "react"
import { useSubagentsPreview } from "../../adapters/window-preferences"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import type { WidgetState } from "../../widgets/model/widget-state"
import type { NativeWidgetPlugin, WidgetViewProps } from "../../widgets/ui/plugin"
import { selectSessionListing, useWorkspaceSelector } from "../../workspace"
import { useSubagentSource } from "../adapters/react/source-context"
import { subagentsPluginId } from "../application/ports"
import { subagentsWidgetState } from "../application/widget-state"
import { SubagentStackAccessory } from "./subagent-stack"
import type { SubagentsPanel } from "./subagents-panel"

const subagentsPanelSurface = lazySurface<ComponentProps<typeof SubagentsPanel>>(
  "Subagents",
  () =>
    import("./subagents-panel").then((module) => ({ default: module.SubagentsPanel })),
)

function SubagentsPane({ id, host }: WidgetViewProps) {
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <subagentsPanelSurface.Surface sessionId={id} host={host} />
      </Suspense>
    </SurfaceBoundary>
  )
}

export function subagentsPlugin(): NativeWidgetPlugin {
  return {
    kind: "native",
    id: subagentsPluginId,
    name: "Subagents",
    useWidget: function useSubagentsWidget(id: string): WidgetState {
      const [preview] = useSubagentsPreview()
      const listing = useWorkspaceSelector((state) => selectSessionListing(state, id))
      const source = useSubagentSource()
      const read = useSyncExternalStore(
        (listener) => source.subscribe(listener),
        () => source.forSession(id),
      )
      return useMemo(
        () => subagentsWidgetState({ sessionId: id, preview, listing, read }),
        [id, preview, listing, read],
      )
    },
    views: { panel: SubagentsPane, window: SubagentsPane },
    SessionAccessory: SubagentStackAccessory,
  }
}
