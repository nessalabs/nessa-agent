import type { SwitcherRow } from "../../model/session-search"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectFocusedChannel } from "../../adapters/store/selectors"
import { useShownChannel } from "../../../issues"
import { QuickSwitcher, type SwitcherMode } from "../quick-switcher/quick-switcher"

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
    <QuickSwitcher
      mode={mode}
      channelId={channel ?? focused}
      only={channel ?? undefined}
      onClose={onClose}
      onPick={onPick}
    />
  )
}
