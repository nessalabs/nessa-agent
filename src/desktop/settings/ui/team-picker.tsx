import {
  WorkspaceMark,
  WorkspaceMenu,
  useActiveWorkspace,
  useActiveWorkspaceController,
  workspaceConnectionLabel,
} from "../../workspace"

export function TeamPicker() {
  const active = useActiveWorkspace()
  const controller = useActiveWorkspaceController()
  const team = active?.activeGateway
  if (!active || !controller || !team || team.isLocal) return null
  const teams = active.workspaces.filter((each) => !each.isLocal)
  const connection = workspaceConnectionLabel(team.status)
  if (teams.length < 2)
    return (
      <div className="settings-team" data-settings-team={team.gatewayId}>
        <WorkspaceMark workspace={team} />
        <span className="gateway-switcher-label">{active.activeLabel}</span>
        {connection === "Connected" ? null : (
          <span className="gateway-switcher-option-status">{connection}</span>
        )}
      </div>
    )
  return (
    <WorkspaceMenu
      active={team}
      name={active.activeLabel}
      label={`Settings for ${active.activeLabel}`}
      workspaces={teams}
      onPick={(gatewayId) => controller.switchWorkspace(gatewayId)}
      data-settings-team={team.gatewayId}
    />
  )
}
