import { Button } from "@nessa-ui/react/button"
import { DeviceFigure } from "@nessa-ui/react/device-figure"
import { PageHeader } from "@nessa-ui/react/page-header"
import { useEffect, useRef, useState } from "react"
import type { SshHostButton, SshHostRow } from "../../workspace"
import { CommandTerminal } from "../../workspace/ui/terminals/command-terminal"
import { DesktopIcon } from "../../ui/icons"
import { Working } from "../../ui/working"
import { Group, ItemRow, settingsHeadingId } from "../../settings/ui/settings-controls"
import { useSshHosts } from "../../settings/ui/settings-wiring"
import { MachineGlyph } from "./machine-glyph"
import type { DeviceStatus } from "../model/devices"
import { BackButton } from "./back-button"
import { Dot } from "./device-tile"

export { useSshHosts }

export function sshHostStatus(row: SshHostRow): DeviceStatus {
  return row.state === "connected" ? "online" : "offline"
}

const actionNames: Record<SshHostButton, (row: SshHostRow) => string> = {
  add: () => "Add",
  addAgain: () => "Add again",
  update: (row) => `Update to ${row.updateTo ?? "the latest"}`,
  open: () => "Open",
  retry: () => "Retry",
  remove: () => "Remove",
}

export function SshHostPage({ alias, onBack }: { alias: string; onBack: () => void }) {
  const { hosts, view } = useSshHosts()
  const row = view?.rows.find((each) => each.alias === alias)
  const removed = useRef(false)
  useEffect(() => {
    if (removed.current && (!row || (!row.added && row.state !== "busy"))) onBack()
  }, [row, onBack])
  if (!hosts || !row)
    return (
      <div className="devices-page" data-devices-page="ssh-host">
        <BackButton onBack={onBack} />
        <PageHeader title={alias} titleProps={{ id: settingsHeadingId }} />
        <p className="devices-muted">
          {view ? `${alias} is not in your SSH hosts.` : null}
        </p>
      </div>
    )
  const press = (button: SshHostButton) => {
    if (button === "remove") removed.current = true
    void hosts.press(button, alias)
  }
  const lead = row.buttons.find((button) => button !== "remove" && button !== "update")
  return (
    <div
      className="devices-page"
      data-devices-page="ssh-host"
      data-ssh-host-page={alias}
      data-ssh-host-state={row.state}
    >
      <BackButton onBack={onBack} />
      <header className="devices-detail-head">
        <DeviceFigure
          kind="server"
          dimmed={row.state !== "connected"}
          className="devices-detail-figure"
        />
        <div className="devices-heading">
          <PageHeader title={alias} titleProps={{ id: settingsHeadingId }} />
          <p
            className="devices-status devices-detail-status"
            data-ssh-host-word={row.said}
          >
            <Dot status={sshHostStatus(row)} />
            <span>
              {row.said}
              <span className="devices-muted">{" · "}Over SSH</span>
            </span>
          </p>
        </div>
        <div className="devices-detail-action devices-detail-actions">
          {row.buttons.includes("remove") ? (
            <Button
              variant="danger"
              size="30"
              onClick={() => press("remove")}
              data-ssh-host-action="remove"
            >
              <DesktopIcon name="delete" size={14} />
              Remove
            </Button>
          ) : null}
          {row.state === "busy" ? (
            <span>
              <Working label={row.said} />
            </span>
          ) : lead ? (
            <Button
              className="devices-primary"
              variant="inverse"
              size="30"
              onClick={() => press(lead)}
              data-ssh-host-action={lead}
            >
              {lead === "open" ? (
                <DesktopIcon name="openInBrowser" size={14} />
              ) : lead === "retry" ? (
                <DesktopIcon name="refresh" size={14} />
              ) : null}
              {actionNames[lead](row)}
            </Button>
          ) : null}
        </div>
      </header>
      {row.why ? (
        <p className="devices-muted" data-ssh-host-why>
          {row.why}
        </p>
      ) : null}
      <dl className="devices-facts">
        {row.resolves ? (
          <div>
            <dt>Address</dt>
            <dd>{row.resolves}</dd>
          </div>
        ) : null}
        {row.version ? (
          <div>
            <dt>Nessa</dt>
            <dd className="devices-facts-inline">
              {row.version}
              {row.updateTo && row.buttons.includes("update") ? (
                <Button
                  variant="tinted"
                  size="24"
                  onClick={() => press("update")}
                  data-ssh-host-action="update"
                >
                  <DesktopIcon name="update" size={12} />
                  {actionNames.update(row)}
                </Button>
              ) : null}
            </dd>
          </div>
        ) : null}
        {row.state === "needsAuth" && row.command ? (
          <div>
            <dt>Sign in</dt>
            <dd>
              <CommandTerminal
                command={row.command}
                label="Sign in in a terminal"
                onClosed={() => press(row.afterSignIn ?? "retry")}
                data-ssh-host-sign-in={alias}
              />
            </dd>
          </div>
        ) : null}
      </dl>
    </div>
  )
}

function SshHostNotes({
  row,
  onSignedIn,
}: {
  row: SshHostRow
  onSignedIn: (next: SshHostButton) => void
}) {
  if (!row.command) return null
  return (
    <span className="settings-row-notes">
      <CommandTerminal
        command={row.command}
        label="Sign in"
        onClosed={() => onSignedIn(row.afterSignIn ?? "retry")}
        data-ssh-host-sign-in={row.alias}
      />
    </span>
  )
}

export function AddSshHost({
  onBack,
  onAdded,
}: {
  onBack: () => void
  onAdded: (alias: string) => void
}) {
  const { hosts, view } = useSshHosts()
  const [adding, setAdding] = useState<string>()
  const added = adding ? view?.rows.find((row) => row.alias === adding) : undefined
  useEffect(() => {
    if (adding && added?.added && added.state !== "busy") onAdded(adding)
  }, [adding, added, onAdded])
  const rows = view?.rows.filter((row) => !row.added || row.alias === adding) ?? []
  return (
    <div className="devices-page devices-add-page" data-devices-page="add-ssh-host">
      <BackButton to="Add device" onBack={onBack} />
      <div className="devices-heading">
        <PageHeader
          title="Add a computer over SSH"
          titleProps={{ id: settingsHeadingId }}
        />
        <p className="devices-muted">
          These are the machines in your SSH settings. Nessa installs itself on the one
          you add.
        </p>
      </div>
      {view?.listed && rows.length === 0 ? (
        <p className="devices-muted" data-ssh-hosts-empty>
          No hosts left in ~/.ssh/config.
        </p>
      ) : (
        <div className="devices-settings settings-surface">
          <Group>
            {rows.map((row) => (
              <ItemRow
                key={row.alias}
                data-ssh-host={row.alias}
                leading={<MachineGlyph icon="server" quiet />}
                label={row.alias}
                detail={row.resolves}
                control={
                  row.state === "busy" ? (
                    <Working label={row.said} />
                  ) : (
                    <Button
                      variant="tinted"
                      size="28"
                      disabled={!hosts}
                      onClick={() => {
                        setAdding(row.alias)
                        void hosts?.press("add", row.alias)
                      }}
                      data-ssh-host-action="add"
                    >
                      Add
                    </Button>
                  )
                }
              >
                <SshHostNotes
                  row={row}
                  onSignedIn={(next) => {
                    if (next === "add") setAdding(row.alias)
                    void hosts?.press(next, row.alias)
                  }}
                />
              </ItemRow>
            ))}
          </Group>
        </div>
      )}
    </div>
  )
}
