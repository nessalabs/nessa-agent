import { Button } from "@nessa-ui/react/button"
import { DeviceFigure } from "@nessa-ui/react/device-figure"
import { PageHeader } from "@nessa-ui/react/page-header"
import { useContext, useEffect, useRef, useState } from "react"
import type {
  SshHostButton,
  SshHostRow,
  SshHostState,
  SshHostsController,
  SshHostsView,
} from "../../workspace"
import { useClipboardWrite } from "../../../conversation"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import { SshHostsContext } from "../../settings/ui/settings-wiring"
import type { DeviceStatus } from "../model/devices"
import { BackButton } from "./back-button"
import { DevicesTerminalContext } from "./devices-context"

const busyWords = { add: "Installing", update: "Updating", remove: "Removing" } as const

const stateWords: Record<Exclude<SshHostState, "busy">, string> = {
  notAdded: "Not added",
  connecting: "Connecting",
  connected: "Connected",
  needsAuth: "Needs sign-in",
  unreachable: "Unreachable",
  refused: "Reinstalled",
}

export function sshHostWord(row: SshHostRow): string {
  if (row.state === "busy") return `${busyWords[row.busy ?? "add"]}…`
  return stateWords[row.state]
}

export function sshHostStatus(row: SshHostRow): DeviceStatus {
  return row.state === "connected" ? "online" : "offline"
}

export function useSshHosts(): {
  readonly hosts: SshHostsController | undefined
  readonly view: SshHostsView | undefined
} {
  const hosts = useContext(SshHostsContext)
  const [view, setView] = useState<SshHostsView | undefined>(() => hosts?.view())
  useEffect(() => {
    if (!hosts) return
    const stop = hosts.subscribe(setView)
    void hosts.sync()
    void hosts.list()
    return stop
  }, [hosts])
  return { hosts, view }
}

function Dot({ status }: { status: DeviceStatus }) {
  return <i className="devices-dot" data-status={status} aria-hidden="true" />
}

function Working({ label }: { label: string }) {
  return (
    <span className="devices-ssh-working" role="status">
      <svg viewBox="0 0 20 20" width="14" height="14" fill="none" aria-hidden="true">
        <g stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
          <circle cx="10" cy="10" r="6.25" opacity="0.25" />
          <path d="M16.25 10A6.25 6.25 0 0 0 10 3.75" />
        </g>
      </svg>
      {label}
    </span>
  )
}

function Failed({ row }: { row: SshHostRow }) {
  const write = useClipboardWrite()
  const [copied, setCopied] = useState(false)
  if (!row.failed) return null
  return (
    <span className="devices-ssh-failed" data-ssh-host-failed={row.alias}>
      {row.failedWord ?? row.failed}
      {write ? (
        <IconButton
          icon={copied ? "check" : "copy"}
          label={copied ? "Copied" : "Copy details"}
          size="sm"
          tone="faint"
          onClick={() => void write(row.failed ?? "").then(() => setCopied(true))}
          data-ssh-host-copy=""
        />
      ) : null}
    </span>
  )
}

function SignIn({ command }: { command: string }) {
  const run = useContext(DevicesTerminalContext)
  const [failed, setFailed] = useState(false)
  if (!run || failed)
    return (
      <>
        Run <code>{command}</code> once in a terminal, then Retry
      </>
    )
  return (
    <span className="devices-ssh-version">
      <Button
        variant="tinted"
        size="24"
        shape="pill"
        onClick={() => void run(command).catch(() => setFailed(true))}
        data-ssh-host-action="signIn"
      >
        <DesktopIcon name="terminal" size={12} />
        Sign in in a terminal
      </Button>
      <span className="devices-muted">then Retry</span>
    </span>
  )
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
    if (removed.current && row && !row.added && row.state !== "busy") onBack()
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
  const word = sshHostWord(row)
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
          <p className="devices-status devices-detail-status" data-ssh-host-word={word}>
            <Dot status={sshHostStatus(row)} />
            {word}
            <span className="devices-muted">{" · "}SSH host</span>
          </p>
        </div>
        {row.state === "busy" ? (
          <span className="devices-detail-action">
            <Working label={word} />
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
      <dl className="devices-ssh-facts">
        {row.resolves ? (
          <div>
            <dt>Address</dt>
            <dd>{row.resolves}</dd>
          </div>
        ) : null}
        {row.version ? (
          <div>
            <dt>Nessa</dt>
            <dd className="devices-ssh-version">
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
              <SignIn command={row.command} />
            </dd>
          </div>
        ) : null}
        {row.failed ? (
          <div>
            <dt>Last try</dt>
            <dd>
              <Failed row={row} />
            </dd>
          </div>
        ) : null}
      </dl>
      {row.buttons.includes("remove") ? (
        <Button
          className="devices-ssh-remove"
          variant="outline"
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
        <ul className="devices-ssh-list" aria-label="SSH hosts">
          {rows.map((row) => (
            <li key={row.alias} className="devices-ssh-row" data-ssh-host={row.alias}>
              <span className="devices-ssh-glyph">
                <DesktopIcon name="server" size={18} />
              </span>
              <span className="devices-ssh-text">
                <span className="devices-ssh-name">{row.alias}</span>
                {row.failed ? (
                  <Failed row={row} />
                ) : row.resolves ? (
                  <span className="devices-muted">{row.resolves}</span>
                ) : null}
              </span>
              {row.state === "busy" ? (
                <Working label={sshHostWord(row)} />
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
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
