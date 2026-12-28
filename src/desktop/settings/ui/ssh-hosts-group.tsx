import { useId } from "react"
import type { SshHostButton, SshHostRow, SshHostsController } from "../../workspace"
import { CommandTerminal } from "../../workspace/ui/terminals/command-terminal"
import { Working } from "../../ui/working"
import type { DesktopIconRole } from "../../ui/icons"
import { DesktopIcon } from "../../ui/icons"
import { Feature } from "../../app-mode"
import { Group, ItemRow, RowAction } from "./settings-controls"
import { useSshHosts } from "./settings-wiring"
import "./ssh-hosts-group.css"

export function MachineGlyph({
  icon,
  quiet,
}: {
  icon: DesktopIconRole
  quiet?: boolean
}) {
  return (
    <span className="settings-row-glyph" data-quiet={quiet ? "" : undefined}>
      <DesktopIcon name={icon} size={20} />
    </span>
  )
}

const buttons: Record<
  SshHostButton,
  { readonly icon: DesktopIconRole; readonly name: (row: SshHostRow) => string }
> = {
  add: { icon: "add", name: () => "Add" },
  addAgain: { icon: "add", name: () => "Add again" },
  update: { icon: "update", name: (row) => `Update to ${row.updateTo ?? "the latest"}` },
  open: { icon: "openInBrowser", name: () => "Open in browser" },
  retry: { icon: "refresh", name: () => "Retry" },
  remove: { icon: "delete", name: () => "Remove" },
}

export function SshHostNotes({
  row,
  id,
  onSignedIn,
}: {
  row: SshHostRow
  id?: string
  onSignedIn: (next: SshHostButton) => void
}) {
  if (!row.command) return null
  return (
    <span className="settings-row-notes" id={id}>
      <CommandTerminal
        command={row.command}
        label="Sign in"
        onClosed={() => onSignedIn(row.afterSignIn ?? "retry")}
        data-ssh-host-sign-in={row.alias}
      />
    </span>
  )
}

function HostRow({ row, hosts }: { row: SshHostRow; hosts: SshHostsController }) {
  const notes = useId()
  return (
    <ItemRow
      describedBy={row.command ? notes : undefined}
      data-ssh-host={row.alias}
      data-ssh-host-added={row.added ? "" : undefined}
      data-ssh-host-busy={row.busy}
      data-gateway-row={row.gatewayId}
      leading={<MachineGlyph icon="server" quiet={!row.added} />}
      label={row.alias}
      detail={row.detail}
      control={
        row.busy ? (
          <Working />
        ) : row.buttons.length > 0 ? (
          <div className="settings-row-actions">
            {row.buttons.map((button) => (
              <RowAction
                key={button}
                icon={buttons[button].icon}
                data-ssh-host-action={button}
                onClick={() => void hosts.press(button, row.alias)}
              >
                {buttons[button].name(row)}
              </RowAction>
            ))}
          </div>
        ) : undefined
      }
    >
      {row.command ? (
        <SshHostNotes
          row={row}
          id={notes}
          onSignedIn={(next) => void hosts.press(next, row.alias)}
        />
      ) : undefined}
    </ItemRow>
  )
}

export function SshHostsGroup() {
  return (
    <Feature id="ssh-hosts">
      <SshHosts />
    </Feature>
  )
}

function SshHosts() {
  const { hosts, view } = useSshHosts(true)

  if (!hosts || !view) return null
  return (
    <Group
      title="SSH hosts"
      leading
      note={
        view.listed && view.rows.length === 0
          ? "No hosts in your ~/.ssh/config."
          : undefined
      }
    >
      {view.rows.map((row) => (
        <HostRow key={row.alias} row={row} hosts={hosts} />
      ))}
    </Group>
  )
}
