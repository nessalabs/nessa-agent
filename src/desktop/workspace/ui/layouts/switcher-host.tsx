import { Suspense, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import type { SwitcherRow } from "../../model/session-search"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectFocusedChannel } from "../../adapters/store/selectors"
import { useShownChannel } from "../../../issues"
import type { QuickSwitcher, SwitcherMode } from "../quick-switcher/quick-switcher"

export const quickSwitcherSurface = lazySurface<ComponentProps<typeof QuickSwitcher>>(
  "Search",
  () =>
    import("../quick-switcher/quick-switcher").then((module) => ({
      default: module.QuickSwitcher,
    })),
)

/** The switcher, starting new sessions in the focused pane's channel. */
export function SwitcherHost({
  mode,
  onClose,
  onPick,
}: {
  mode: SwitcherMode
  onClose: () => void
  onPick: (row: SwitcherRow, beside: boolean) => void
}) {
  const focused = useWorkspaceSelector(selectFocusedChannel) ?? ""
  const channel = useShownChannel()
  return (
    <SurfaceBoundary place="overlay" onClose={onClose}>
      <Suspense fallback={null}>
        <quickSwitcherSurface.Surface
          mode={mode}
          channelId={channel ?? focused}
          only={channel ?? undefined}
          onClose={onClose}
          onPick={onPick}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}
