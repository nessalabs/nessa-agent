import type { SwitcherRow } from "../../model/session-search"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectFocusedChannel } from "../../adapters/store/selectors"
import { useShownProject } from "../../../issues"
import { QuickSwitcher, type SwitcherMode } from "../quick-switcher/quick-switcher"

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
  const project = useShownProject()
  return (
    <QuickSwitcher
      mode={mode}
      channelId={project ?? focused}
      only={project ?? undefined}
      onClose={onClose}
      onPick={onPick}
    />
  )
}
