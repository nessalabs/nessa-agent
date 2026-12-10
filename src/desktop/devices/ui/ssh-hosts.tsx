import { Button } from "@nessa-ui/react/button"
import { DeviceFigure } from "@nessa-ui/react/device-figure"
import { PageHeader } from "@nessa-ui/react/page-header"
import { useEffect, useRef, useState } from "react"
import { CommandTerminal, type SshHostButton, type SshHostRow } from "../../workspace"
import { ErrorNote } from "../../ui/error-note"
import { DesktopIcon } from "../../ui/icons"
import { Working } from "../../ui/working"
import { Group, ItemRow } from "../../settings/ui/settings-controls"
import { useSshHosts } from "../../settings/ui/settings-wiring"
import { MachineGlyph } from "../../settings/ui/ssh-hosts-group"
import type { DeviceStatus } from "../model/devices"
import { BackButton } from "./back-button"

export { useSshHosts }

export function sshHostStatus(row: SshHostRow): DeviceStatus {
  return row.state === "connected" ? "online" : "offline"
}

function Dot({ status }: { status: DeviceStatus }) {
  return <i className="devices-dot" data-status={status} aria-hidden="true" />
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
          <PageHeader title={alias} />
          <p
            className="devices-status devices-detail-status"
            data-ssh-host-word={row.said}
          >
            <Dot status={sshHostStatus(row)} />
            {row.said}
            <span className="devices-muted">{" · "}SSH host</span>
          </p>
        </div>
        {row.state === "busy" ? (
          <span className="devices-detail-action">
            <Working label={row.said} />
          </span>
        ) : lead ? (
          <Button
            className="devices-detail-action devices-primary"
            variant="inverse"
            size="30"
            shape="pill"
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
      </header>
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
                  shape="pill"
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
                onClosed={() => press("retry")}
                data-ssh-host-sign-in={alias}
              />
            </dd>
          </div>
        ) : null}
        {row.failed && row.failedWord ? (
          <div>
            <dt>Last try</dt>
            <dd>
              <ErrorNote
                said={row.failedWord}
                details={row.failed}
                data-ssh-host-failed={alias}
              />
            </dd>
          </div>
        ) : null}
      </dl>
      {row.buttons.includes("remove") ? (
        <Button
          className="devices-ssh-remove"
          variant="danger"
          size="28"
          shape="pill"
          onClick={() => press("remove")}
          data-ssh-host-action="remove"
        >
          <DesktopIcon name="delete" size={14} />
          Remove from Nessa
        </Button>
      ) : null}
    </div>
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
      <BackButton onBack={onBack} />
      <div className="devices-heading">
        <PageHeader title="Add an SSH host" />
        <p className="devices-muted">
          Nessa installs itself on a Linux machine you reach with ssh.
        </p>
      </div>
      {view?.listed && rows.length === 0 ? (
        <p className="devices-muted" data-ssh-hosts-empty>
          No hosts left in your ~/.ssh/config. Add a Host entry there, and it shows up
          here.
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
                detail={
                  <>
                    {row.failed && row.failedWord ? (
                      <ErrorNote
                        said={row.failedWord}
                        details={row.failed}
                        data-ssh-host-failed={row.alias}
                      />
                    ) : (
                      row.resolves
                    )}
                    {row.command ? (
                      <CommandTerminal
                        command={row.command}
                        label="Sign in"
                        onClosed={() => {
                          setAdding(row.alias)
                          void hosts?.press("add", row.alias)
                        }}
                        data-ssh-host-sign-in={row.alias}
                      />
                    ) : null}
                  </>
                }
                control={
                  row.state === "busy" ? (
                    <Working label={row.said} />
                  ) : (
                    <Button
                      variant="tinted"
                      size="28"
                      shape="pill"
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
              />
            ))}
          </Group>
        </div>
      )}
    </div>
  )
}
