import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectWaitingDecisions } from "../../adapters/store/selectors"
import { openDecisions } from "../decisions/decisions-opening"
import { SidebarRow } from "./sidebar-row"

export function DecisionsRow() {
  const waiting = useWorkspaceSelector((state) => selectWaitingDecisions(state).length)
  return (
    <SidebarRow
      className="decisions-entry"
      icon="needsYou"
      label="Decisions"
      title="What agents are waiting on you to decide"
      badge={waiting}
      badgeTone="needs"
      badgeLabel={`${waiting} waiting on you`}
      active={false}
      current={false}
      onClick={() => openDecisions()}
    />
  )
}
