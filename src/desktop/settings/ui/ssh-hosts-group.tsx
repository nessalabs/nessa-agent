import { createContext, useContext, useEffect, useState, type ReactNode } from "react"
import type {
  SshHostButton,
  SshHostRow,
  SshHostsController,
  SshHostsView,
} from "../../workspace"
import type { DesktopIconRole } from "../../ui/icons"
import { DesktopIcon } from "../../ui/icons"
import { useFeature } from "../../app-mode"
import { Group, ItemRow, RowAction } from "./settings-controls"

const SshHostsContext = createContext<SshHostsController | undefined>(undefined)

export function SshHostsProvider({
  hosts,
  children,
}: {
  hosts: SshHostsController | undefined
  children: ReactNode
}) {
  return <SshHostsContext.Provider value={hosts}>{children}</SshHostsContext.Provider>
}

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

function Detail({ row }: { row: SshHostRow }) {
  if (!row.command) return <>{row.detail}</>
  return (
    <>
      {row.detail} <code className="settings-row-detail-code">{row.command}</code> once in
      a terminal, then Retry
    </>
  )
}

function Working() {
  return (
    <span className="settings-row-working" role="status" aria-label="Working">
      <svg viewBox="0 0 20 20" width="16" height="16" fill="none" aria-hidden="true">
        <g stroke="currentColor" strokeWidth="1.4" strokeLinecap="round">
          <circle cx="10" cy="10" r="6.25" opacity="0.25" />
          <path d="M16.25 10A6.25 6.25 0 0 0 10 3.75" />
        </g>
      </svg>
    </span>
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
      detail={<Detail row={row} />}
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
  const hosts = useContext(SshHostsContext)
  const shown = useFeature("ssh-hosts")
  const [view, setView] = useState<SshHostsView | undefined>(() => hosts?.view())

  useEffect(() => {
    if (!hosts || !shown) return
    const stop = hosts.subscribe(setView)
    void hosts.sync()
    void hosts.list()
    return stop
  }, [hosts, shown])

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
