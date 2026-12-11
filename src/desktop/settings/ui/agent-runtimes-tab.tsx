import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { StatusLabel, type StatusLabelTone } from "@nessa-ui/react/status-label"
import type { AgentRuntimeInvalidReason, AgentRuntimeStatus } from "@nessa/client"
import type { RuntimeCommandProblem } from "../adapters/agent-runtimes-gateway"
import { MARKS } from "../../../agents/vendors/marks"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import { SkeletonBar } from "../../ui/skeleton"
import "./agent-runtimes.css"

export interface AgentRuntimesHost {
  readonly kind: "local" | "remote"
  readonly name: string
}

export interface CatalogAgentLaunch {
  readonly agent: string
  readonly program: string
  readonly arguments: readonly string[]
  readonly launchDigest: string
  readonly enabled: boolean
}

export interface AgentRuntimesSource {
  readonly host: AgentRuntimesHost
  readonly names: Readonly<Record<string, string>>
  readonly listed: boolean
  readonly agents: readonly AgentRuntimeStatus[]
  isChecking(agent: string): boolean
  recheck(agent?: string): Promise<RuntimeCommandProblem | undefined>
  choosePath(
    agent: string,
    path: string | null,
  ): Promise<RuntimeCommandProblem | undefined>
  readonly pickFile?: () => Promise<string | null>
  readonly catalog?: readonly CatalogAgentLaunch[]
  readonly canManage?: boolean
  setEnabled?(
    agent: string,
    enabled: boolean,
    launchDigest: string,
  ): Promise<RuntimeCommandProblem | undefined>
}

export const AgentRuntimesContext = createContext<AgentRuntimesSource | undefined>(
  undefined,
)

const home = /^\/(?:Users|home)\/[^/]+/

function shortPath(path: string | undefined): string {
  return path ? path.replace(home, "~") : ""
}

function nameOf(source: AgentRuntimesSource, agent: string): string {
  return Object.hasOwn(source.names, agent) ? (source.names[agent] ?? agent) : agent
}

function joined(...parts: (string | undefined)[]): string {
  return parts.filter(Boolean).join("  ·  ")
}

type Shown = {
  readonly tone: StatusLabelTone
  readonly word: string
  readonly line: (status: AgentRuntimeStatus, where: string) => string
}

const invalidReasons: Record<AgentRuntimeInvalidReason, string> = {
  pinned_missing: "The file you chose is no longer there.",
  not_regular_file: "That path is not a program file.",
  not_executable: "That file is not allowed to run.",
  unsafe_folder: "That file sits in a folder other people can change.",
  temporary_folder: "That file sits in a temporary folder that gets cleared.",
  unsupported_shim:
    "That file starts another program, so Nessa can't tell which version runs.",
  version_unreadable: "That file did not say which version it is.",
  path_unstorable: "Nessa can't keep that path. Move the program to a plainer folder.",
}

function seconds(ms: number): string {
  const whole = Math.max(1, Math.ceil(ms / 1000))
  return whole === 1 ? "1 second" : `${whole} seconds`
}

export function problemText(problem: RuntimeCommandProblem, where: string): string {
  switch (problem.kind) {
    case "rate-limited":
      return `Checked a lot just now. Try again in ${seconds(problem.retryAfterMs)}.`
    case "invalid":
      return invalidReasons[problem.reason]
    case "managed":
      return `Agents ${where} come with this workspace and can't be changed.`
    case "forbidden":
      return "Only an admin of this gateway can change its agents."
    case "not-saved":
      return "Nessa couldn't save that choice. Check the status, then try again."
    case "in-progress":
      return "Wait for the check that is running, then try again."
    case "busy":
      return `Nessa couldn't look ${where} just now. Try again.`
    case "not-a-path":
      return "Type the full path to the program, starting with /."
    case "no-agents":
      return "This gateway doesn't run agents."
    case "refused":
      return "The gateway refused that. Check the status, then try again."
    case "unanswered":
      return "Nessa couldn't reach the gateway. Try again."
    case "launch-changed":
      return "The catalog changed how this agent starts. Check the new command, then enable it."
  }
}

const shown: Record<AgentRuntimeStatus["state"], Shown> = {
  resolving: { tone: "active", word: "Looking", line: (_, where) => `Looking ${where}…` },
  ready: {
    tone: "good",
    word: "Ready",
    line: (s) => joined(s.version, shortPath(s.path)),
  },
  missing: {
    tone: "neutral",
    word: "Not installed",
    line: (_, where) => `Not installed ${where}`,
  },
  unresolved: {
    tone: "bad",
    word: "Can't check",
    line: () => "Couldn't read your shell settings",
  },
  outdated: {
    tone: "warning",
    word: "Needs update",
    line: (s) => joined(s.version, `needs ${s.required ?? "a newer version"} or newer`),
  },
  blocked: {
    tone: "bad",
    word: "Not supported",
    line: (s) => joined(s.version, "known not to work with Nessa"),
  },
  shadowed: {
    tone: "warning",
    word: "Older copy",
    line: (s) => joined(s.version, "a newer copy is installed too"),
  },
  invalid: {
    tone: "bad",
    word: "Can't use",
    line: () => "The program you chose can't be used",
  },
  managed: {
    tone: "neutral",
    word: "Provided",
    line: (s) => joined(s.version, "provided by this workspace"),
  },
}

function whereOf(host: AgentRuntimesHost): string {
  return `on ${host.name}`
}

function Mark({ agent, name }: { agent: string; name: string }) {
  const mark = Object.hasOwn(MARKS, agent) ? MARKS[agent] : undefined
  return (
    <span className="agent-runtime-mark" aria-hidden="true">
      {mark ? (
        <svg viewBox="0 0 24 24" width="1em" height="1em" fillRule="evenodd">
          {mark.colour ? (
            mark.colour.map((part, index) => (
              <path key={index} d={part.d} fill={part.fill} />
            ))
          ) : (
            <path d={mark.path} fill={mark.fill} />
          )}
        </svg>
      ) : (
        name.slice(0, 1)
      )}
    </span>
  )
}

function statusOf(status: AgentRuntimeStatus, checking: boolean) {
  if (checking) return { tone: "active" as const, word: "Checking" }
  if (status.state === "ready" && status.provisional)
    return { tone: "active" as const, word: "Almost ready" }
  return shown[status.state]
}

export function AgentRuntimesTab() {
  const source = useContext(AgentRuntimesContext)
  const [open, setOpen] = useState<string | undefined>(undefined)
  const [refused, setRefused] = useState<RuntimeCommandProblem | undefined>(undefined)
  useFadingProblem(refused, setRefused)
  const current = source?.agents.find(
    (each) => each.agent === open && !waiting(source, each.agent),
  )
  const offered = source?.catalog?.find((each) => each.agent === open && !each.enabled)
  useEffect(() => {
    if (open !== undefined && source?.listed && !current && !offered) setOpen(undefined)
  }, [open, source, current, offered])
  if (!source)
    return (
      <div className="settings-empty">
        <DesktopIcon name="terminal" />
        <p>No gateway is connected, so there are no agents to check.</p>
      </div>
    )
  const where = whereOf(source.host)
  const all = source.agents.some((each) => source.isChecking(each.agent))
  return (
    <div className="agent-runtimes">
      <header className="agent-runtimes-head">
        <p>
          Nessa runs the agents installed {where}. It never installs or updates them for
          you.
        </p>
        <IconButton
          icon="refresh"
          label="Check all again"
          size="sm"
          tone="faint"
          data-spinning={all || undefined}
          disabled={all || !source.listed}
          onClick={() => {
            setRefused(undefined)
            void source.recheck().then(setRefused)
          }}
        />
      </header>
      {refused ? <Problem text={problemText(refused, where)} /> : null}
      {source.listed ? null : (
        <div aria-label={`Looking for agents ${where}`} role="status">
          <div className="settings-skeleton" data-agent-runtimes-skeleton>
            <SkeletonBar />
          </div>
          <div className="settings-skeleton" data-agent-runtimes-skeleton>
            <SkeletonBar />
          </div>
        </div>
      )}
      <ul className="agent-runtimes-list">
        {source.agents
          .filter((status) => !waiting(source, status.agent))
          .map((status) => {
            const name = nameOf(source, status.agent)
            const checking = source.isChecking(status.agent)
            const label = statusOf(status, checking)
            return (
              <li key={status.agent}>
                <button
                  type="button"
                  className="agent-runtime-row"
                  data-state={status.state}
                  data-agent-runtime={status.agent}
                  data-generation={status.generation}
                  data-checking={checking || undefined}
                  onClick={() => setOpen(status.agent)}
                >
                  <Mark agent={status.agent} name={name} />
                  <span className="agent-runtime-words">
                    <span className="agent-runtime-name">{name}</span>
                    <span className="agent-runtime-detail">
                      {joined(
                        status.pinned && status.state === "ready"
                          ? joined(status.version, "the copy you chose")
                          : shown[status.state].line(status, where),
                        source.catalog?.some((each) => each.agent === status.agent)
                          ? "from the catalog"
                          : undefined,
                      )}
                    </span>
                  </span>
                  <StatusLabel tone={label.tone}>{label.word}</StatusLabel>
                </button>
              </li>
            )
          })}
        {(source.catalog ?? [])
          .filter((launch) => !launch.enabled)
          .map((launch) => {
            const name = nameOf(source, launch.agent)
            return (
              <li key={launch.agent}>
                <button
                  type="button"
                  className="agent-runtime-row"
                  data-state="not-enabled"
                  data-agent-runtime={launch.agent}
                  onClick={() => setOpen(launch.agent)}
                >
                  <Mark agent={launch.agent} name={name} />
                  <span className="agent-runtime-words">
                    <span className="agent-runtime-name">{name}</span>
                    <span className="agent-runtime-detail">
                      From this gateway's catalog
                    </span>
                  </span>
                  <StatusLabel tone="neutral">Not enabled</StatusLabel>
                </button>
              </li>
            )
          })}
      </ul>
      {offered ? (
        <EnableDialog
          launch={offered}
          source={source}
          onOpenChange={(next) => {
            if (!next) setOpen(undefined)
          }}
        />
      ) : null}
      {current ? (
        <AgentRuntimeDialog
          status={current}
          source={source}
          onOpenChange={(next) => {
            if (!next) setOpen(undefined)
          }}
        />
      ) : null}
    </div>
  )
}

function waiting(source: AgentRuntimesSource, agent: string): boolean {
  return (source.catalog ?? []).some((each) => each.agent === agent && !each.enabled)
}

function launchText(launch: CatalogAgentLaunch): string {
  return [launch.program, ...launch.arguments].join(" ")
}

function EnableDialog({
  launch,
  source,
  onOpenChange,
}: {
  launch: CatalogAgentLaunch
  source: AgentRuntimesSource
  onOpenChange: (open: boolean) => void
}) {
  const name = nameOf(source, launch.agent)
  const where = whereOf(source.host)
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<RuntimeCommandProblem | undefined>(undefined)
  const status = source.agents.find((each) => each.agent === launch.agent)
  const admin = source.canManage === true && source.setEnabled !== undefined
  const enable = async () => {
    if (!source.setEnabled) return
    setBusy(true)
    setRefused(undefined)
    const answer = await source.setEnabled(launch.agent, true, launch.launchDigest)
    setBusy(false)
    setRefused(answer)
    if (!answer) onOpenChange(false)
  }
  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      size="md"
      className="agent-runtime-dialog"
      title={
        <span className="agent-runtime-title">
          <Mark agent={launch.agent} name={name} />
          {name}
        </span>
      }
      description={`${name} comes from this gateway's catalog. Nessa starts it ${where} only after an admin enables the command below.`}
      footer={
        <>
          <DialogClose asChild>
            <Button variant={admin ? "plain" : "tinted"} size="28">
              {admin ? "Not now" : "Done"}
            </Button>
          </DialogClose>
          {admin ? (
            <Button
              variant="tinted"
              size="28"
              data-enable-agent={launch.agent}
              disabled={busy}
              onClick={() => void enable()}
            >
              {busy ? "Enabling…" : "Enable"}
            </Button>
          ) : null}
        </>
      }
    >
      <div className="agent-runtime-body">
        <Command caption="Starts with" text={launchText(launch)} />
        {status?.path ? (
          <div className="agent-runtime-facts">
            {status.version ? (
              <Fact label="Version">
                <span>{status.version}</span>
              </Fact>
            ) : null}
            <Fact label="Location">
              <code className="agent-runtime-path">{shortPath(status.path)}</code>
              <span className="agent-runtime-fact-actions">
                <Copyable text={status.path} label="Copy path" />
              </span>
            </Fact>
          </div>
        ) : (
          <p className="agent-runtime-note">Not installed {where} yet.</p>
        )}
        <p className="agent-runtime-note">
          It asks before every tool it uses. If the catalog later changes this command,{" "}
          {name} stops until it is enabled again.
        </p>
        {admin ? null : (
          <p className="agent-runtime-note">
            Only an admin of this gateway can enable it.
          </p>
        )}
        {refused ? <Problem text={problemText(refused, where)} /> : null}
      </div>
    </Dialog>
  )
}

function useFadingProblem(
  problem: RuntimeCommandProblem | undefined,
  clear: (problem: undefined) => void,
) {
  useEffect(() => {
    if (problem?.kind !== "rate-limited") return
    const timer = setTimeout(() => clear(undefined), problem.retryAfterMs)
    return () => clearTimeout(timer)
  }, [problem, clear])
}

function Copyable({
  text,
  label,
  mono,
}: {
  text: string
  label: string
  mono?: boolean
}) {
  const [copied, setCopied] = useState(false)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  return (
    <IconButton
      icon={copied ? "check" : "copy"}
      label={copied ? "Copied" : label}
      size="sm"
      tone="faint"
      data-mono={mono || undefined}
      onClick={() => {
        void Promise.resolve(navigator.clipboard?.writeText(text)).then(
          () => {
            if (!navigator.clipboard) return
            setCopied(true)
            clearTimeout(timer.current)
            timer.current = setTimeout(() => setCopied(false), 1400)
          },
          () => undefined,
        )
      }}
    />
  )
}

function Command({ caption, text }: { caption: string; text: string }) {
  return (
    <div className="agent-runtime-command">
      <span className="agent-runtime-caption">{caption}</span>
      <div className="agent-runtime-code">
        <code>{text}</code>
        <Copyable text={text} label="Copy command" />
      </div>
    </div>
  )
}

function Problem({ text }: { text: string }) {
  return (
    <div className="agent-runtime-problem" role="status">
      <DesktopIcon name="details" />
      <span>{text}</span>
    </div>
  )
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="agent-runtime-fact">
      <span className="agent-runtime-caption">{label}</span>
      <div className="agent-runtime-fact-value">{children}</div>
    </div>
  )
}

function PathEntry({
  host,
  checking,
  onSave,
  onCancel,
}: {
  host: AgentRuntimesHost
  checking: boolean
  onSave: (path: string) => Promise<RuntimeCommandProblem | undefined>
  onCancel: () => void
}) {
  const [value, setValue] = useState("")
  const [problem, setProblem] = useState<RuntimeCommandProblem | undefined>(undefined)
  const [busy, setBusy] = useState(false)
  const save = async () => {
    setBusy(true)
    const refused = await onSave(value.trim())
    setBusy(false)
    setProblem(refused)
  }
  return (
    <form
      className="agent-runtime-path-entry"
      onSubmit={(event) => {
        event.preventDefault()
        void save()
      }}
    >
      <span className="agent-runtime-caption">Path on {host.name}</span>
      <div className="agent-runtime-path-field">
        <input
          autoFocus
          spellCheck={false}
          value={value}
          placeholder="/usr/local/bin/…"
          aria-invalid={problem ? true : undefined}
          onChange={(event) => {
            setValue(event.target.value)
            setProblem(undefined)
          }}
        />
        <Button type="button" variant="plain" size="28" onClick={onCancel}>
          Cancel
        </Button>
        <Button
          type="submit"
          variant="tinted"
          size="28"
          disabled={busy || checking || value.trim() === ""}
        >
          {busy ? "Checking…" : "Use"}
        </Button>
      </div>
      {problem ? <Problem text={problemText(problem, whereOf(host))} /> : null}
    </form>
  )
}

function AgentRuntimeDialog({
  status,
  source,
  onOpenChange,
}: {
  status: AgentRuntimeStatus
  source: AgentRuntimesSource
  onOpenChange: (open: boolean) => void
}) {
  const name = nameOf(source, status.agent)
  const where = whereOf(source.host)
  const checking = source.isChecking(status.agent)
  const [typing, setTyping] = useState(false)
  const [refused, setRefused] = useState<RuntimeCommandProblem | undefined>(undefined)
  useFadingProblem(refused, setRefused)
  const typed = source.pickFile === undefined
  const enabledLaunch = source.catalog?.find(
    (each) => each.agent === status.agent && each.enabled,
  )
  const managed = status.state === "managed"
  const resolving = status.state === "resolving"
  const choose = async () => {
    setRefused(undefined)
    if (!source.pickFile) {
      setTyping(true)
      return
    }
    const path = await source.pickFile().then(
      (chosen) => chosen ?? undefined,
      () => null,
    )
    if (path === null) {
      setTyping(true)
      return
    }
    if (path === undefined) return
    setRefused(await source.choosePath(status.agent, path))
  }
  const headline = (() => {
    if (checking) return `Checking ${name} ${where}…`
    switch (status.state) {
      case "resolving":
        return `Looking for ${name} ${where}…`
      case "ready":
        return status.provisional
          ? `Found ${name}. Still reading your shell settings, so a chat waits a moment before it starts.`
          : `${name} is ready ${where}.`
      case "missing":
        return `${name} isn't installed ${where}. Install it, then check again.`
      case "unresolved":
        return `Nessa couldn't check for ${name} ${where}.`
      case "outdated":
        return `This version of ${name} is too old for Nessa. Update it, then check again.`
      case "blocked":
        return `This version of ${name} is known not to work with Nessa. Update it, then check again.`
      case "shadowed":
        return `${name} runs an older copy ${where}. A newer one is installed too.`
      case "invalid":
        return `Nessa can't run the copy of ${name} you chose.`
      case "managed":
        return `${name} is provided by this workspace.`
    }
  })()
  const command =
    status.state === "missing"
      ? status.installCommand
      : status.state === "outdated" || status.state === "blocked"
        ? status.updateCommand
        : undefined
  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      size="md"
      className="agent-runtime-dialog"
      title={
        <span className="agent-runtime-title">
          <Mark agent={status.agent} name={name} />
          {name}
        </span>
      }
      description={headline}
      footer={
        <>
          {managed ? null : (
            <Button
              variant="plain"
              size="28"
              className="agent-runtime-recheck"
              data-spinning={checking || resolving || undefined}
              disabled={checking || resolving}
              onClick={() => {
                setRefused(undefined)
                void source.recheck(status.agent).then(setRefused)
              }}
            >
              <DesktopIcon name="refresh" />
              {checking ? "Checking…" : "Check again"}
            </Button>
          )}
          <DialogClose asChild>
            <Button variant="tinted" size="28">
              Done
            </Button>
          </DialogClose>
        </>
      }
    >
      <div className="agent-runtime-body" data-checking={checking || undefined}>
        {resolving ? null : (
          <>
            {status.version || status.path ? (
              <div className="agent-runtime-facts">
                {status.version ? (
                  <Fact label="Version">
                    <span>{status.version}</span>
                    {status.required && status.state !== "ready" ? (
                      <span className="agent-runtime-muted">
                        needs {status.required} or newer
                      </span>
                    ) : null}
                  </Fact>
                ) : null}
                {status.path ? (
                  <Fact label={status.pinned ? "Chosen by you" : "Location"}>
                    <code className="agent-runtime-path">{shortPath(status.path)}</code>
                    <span className="agent-runtime-fact-actions">
                      <Copyable text={status.path} label="Copy path" />
                      {managed ? null : (
                        <IconButton
                          icon="folder"
                          label={typed ? "Type another path" : "Choose another copy…"}
                          size="sm"
                          tone="faint"
                          disabled={checking}
                          onClick={() => void choose()}
                        />
                      )}
                    </span>
                  </Fact>
                ) : null}
              </div>
            ) : null}
            {status.state === "shadowed" && status.newerPath ? (
              <div className="agent-runtime-newer">
                <div>
                  <span className="agent-runtime-caption">Newer copy</span>
                  <code className="agent-runtime-path">
                    {shortPath(status.newerPath)}
                  </code>
                </div>
                <Button
                  variant="inverse"
                  size="28"
                  disabled={checking}
                  onClick={() => {
                    setRefused(undefined)
                    void source
                      .choosePath(status.agent, status.newerPath ?? null)
                      .then(setRefused)
                  }}
                >
                  Use newer copy
                </Button>
              </div>
            ) : null}
            {status.state === "unresolved" ? (
              <Problem text="Couldn't read your shell settings." />
            ) : null}
            {status.state === "invalid" ? (
              <Problem
                text={
                  status.invalidReason
                    ? invalidReasons[status.invalidReason]
                    : "That file can't be used."
                }
              />
            ) : null}
            {refused ? <Problem text={problemText(refused, where)} /> : null}
            {command ? (
              <Command
                caption={
                  status.state === "missing"
                    ? "Install in a terminal"
                    : "Update in a terminal"
                }
                text={command}
              />
            ) : null}
            {status.state === "missing" && !typing ? (
              <button
                type="button"
                className="agent-runtime-link"
                disabled={checking}
                onClick={() => void choose()}
              >
                {typed
                  ? "Installed somewhere else? Type its path"
                  : "Installed somewhere else? Choose the file"}
              </button>
            ) : null}
            {status.pinned ? (
              <button
                type="button"
                className="agent-runtime-link"
                disabled={checking}
                onClick={() => {
                  setRefused(undefined)
                  void source.choosePath(status.agent, null).then(setRefused)
                }}
              >
                Find it automatically instead
              </button>
            ) : null}
            {enabledLaunch && source.canManage && source.setEnabled ? (
              <button
                type="button"
                className="agent-runtime-link"
                disabled={checking}
                onClick={() => {
                  setRefused(undefined)
                  void source
                    .setEnabled?.(status.agent, false, enabledLaunch.launchDigest)
                    .then(setRefused)
                }}
              >
                Turn off {name} {where}
              </button>
            ) : null}
            {typing ? (
              <PathEntry
                host={source.host}
                checking={checking}
                onCancel={() => setTyping(false)}
                onSave={async (path) => {
                  const answer = await source.choosePath(status.agent, path)
                  if (!answer) setTyping(false)
                  return answer
                }}
              />
            ) : null}
          </>
        )}
      </div>
    </Dialog>
  )
}
