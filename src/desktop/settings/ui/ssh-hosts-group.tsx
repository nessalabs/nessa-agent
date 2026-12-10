import {
  CommandTerminal,
  type SshHostButton,
  type SshHostRow,
  type SshHostsController,
} from "../../workspace"
import { ErrorNote } from "../../ui/error-note"
import { Working } from "../../ui/working"
import type { DesktopIconRole } from "../../ui/icons"
import { DesktopIcon } from "../../ui/icons"
import { useFeature } from "../../app-mode"
import { Group, ItemRow, RowAction } from "./settings-controls"
import { useSshHosts } from "./settings-wiring"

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

function Detail({ row, hosts }: { row: SshHostRow; hosts: SshHostsController }) {
  return (
    <>
      {row.failed && row.failedWord ? (
        <ErrorNote said={row.failedWord} details={row.failed} />
      ) : (
        row.detail
      )}
      {row.command ? (
        <>
          {" "}
          <CommandTerminal
            command={row.command}
            label="Sign in"
            onClosed={() => void hosts.press("retry", row.alias)}
            data-ssh-host-sign-in={row.alias}
          />
        </>
      ) : null}
    </>
  )
}

function HostRow({ row, hosts }: { row: SshHostRow; hosts: SshHostsController }) {
  return (
    <ItemRow
      data-ssh-host={row.alias}
      data-ssh-host-added={row.added ? "" : undefined}
      data-ssh-host-busy={row.busy}
      data-gateway-row={row.gatewayId}
      leading={<MachineGlyph icon="server" quiet={!row.added} />}
      label={row.alias}
      detail={<Detail row={row} hosts={hosts} />}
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
    />
  )
}

export function SshHostsGroup() {
  const shown = useFeature("ssh-hosts")
  const { hosts, view } = useSshHosts(shown)

  if (!hosts || !shown || !view) return null
  return (
    <Group
      title="SSH hosts"
      leading
      note={
        view.listed && view.rows.length === 0
          ? "No hosts in your ~/.ssh/config. Add a Host entry there, and it shows up here."
          : undefined
      }
    >
      {view.rows.map((row) => (
        <HostRow key={row.alias} row={row} hosts={hosts} />
      ))}
    </Group>
  )
}
