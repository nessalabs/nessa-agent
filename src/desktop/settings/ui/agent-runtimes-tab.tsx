import { useContext, useEffect, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { StatusLabel, type StatusLabelTone } from "@nessa-ui/react/status-label"
import { Power } from "lucide-react"
import type {
  AgentRuntimeInvalidReason,
  AgentRuntimeNote,
  AgentRuntimeStatus,
  AgentRuntimeUpdate,
} from "@nessa/client/internal"
import type { RuntimeCommandProblem } from "../adapters/agent-runtimes-gateway"
import type { CatalogLaunch } from "../model/catalog-enable"
import {
  AgentRuntimesContext,
  canUpdate,
  type AgentRuntimesHost,
  type AgentRuntimesSource,
} from "./agent-runtimes-context"
import { MARKS } from "../../../agents/vendors/marks"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import { SkeletonBar } from "../../ui/skeleton"
import "./agent-runtimes.css"
import { MarkTile } from "../../ui/mark-tile"
import { SettingsHeaderAction } from "./settings-controls"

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
}

const invalidReasons: Record<AgentRuntimeInvalidReason, string> = {
  pinned_missing: "That file is gone.",
  not_regular_file: "Not a program file.",
  not_executable: "Not allowed to run.",
  unsafe_folder: "Others can change its folder.",
  temporary_folder: "It's in a temporary folder.",
  unsupported_shim: "It starts another program.",
  version_unreadable: "Its version can't be read.",
}

function listed(names: readonly string[]): string {
  if (names.length <= 1) return names.join("")
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`
}

export function noteText(note: AgentRuntimeNote): string {
  switch (note.kind) {
    case "anthropic_model_in_settings":
      return `${listed(note.names)} in settings is ignored. Use modelOverrides.`
    case "provider_credentials_in_shell":
      return `${listed(note.names)} set only in your shell ${note.names.length === 1 ? "isn't" : "aren't"} passed on.`
  }
}

function seconds(ms: number): string {
  const whole = Math.max(1, Math.ceil(ms / 1000))
  return whole === 1 ? "1 second" : `${whole} seconds`
}

export function problemText(problem: RuntimeCommandProblem): string {
  switch (problem.kind) {
    case "rate-limited":
      return `Try again in ${seconds(problem.retryAfterMs)}.`
    case "invalid":
      return invalidReasons[problem.reason]
    case "managed":
      return "Provided by this workspace."
    case "not_allowed":
      return "Only an admin can change this."
    case "not-saved":
      return "Couldn't save. Try again."
    case "in-progress":
      return "Still checking. Try again soon."
    case "busy":
      return "Couldn't check. Try again."
    case "not-updated":
      return "Couldn't update. Try again."
    case "not-a-path":
      return "Use a full path starting with /."
    case "no-agents":
      return "This gateway doesn't run agents."
    case "refused":
      return "The gateway refused that."
    case "unanswered":
      return "Couldn't reach the gateway."
    case "launch-changed":
      return "Its command changed. Enable it again."
  }
}

const updateTroubles: Record<
  Exclude<AgentRuntimeUpdate, "possible" | "running">,
  string
> = {
  failed: "The update failed.",
  timed_out: "The update took too long.",
  not_enough: "Still not ready after updating.",
  not_recorded: "Nessa couldn't record the update.",
}

function troubleOf(status: AgentRuntimeStatus): string | undefined {
  const { update } = status
  return update === undefined || update === "possible" || update === "running"
    ? undefined
    : updateTroubles[update]
}

const shown: Record<AgentRuntimeStatus["state"], Shown> = {
  resolving: { tone: "active", word: "Looking" },
  ready: {
    tone: "good",
    word: "Ready",
  },
  missing: {
    tone: "neutral",
    word: "Not installed",
  },
  unresolved: {
    tone: "bad",
    word: "Can't check",
  },
  outdated: {
    tone: "warning",
    word: "Needs update",
  },
  blocked: {
    tone: "bad",
    word: "Not supported",
  },
  shadowed: {
    tone: "warning",
    word: "Older copy",
  },
  invalid: {
    tone: "bad",
    word: "Can't use",
  },
  managed: {
    tone: "neutral",
    word: "Provided",
  },
}

function rowDetail(
  label: { tone: StatusLabelTone; word: string },
  fromCatalog: boolean | undefined,
): string {
  const problem =
    label.tone === "bad" || label.tone === "warning" ? label.word : undefined
  if (!fromCatalog) return problem ?? ""
  return problem ? joined(problem, "from the catalog") : "From the catalog"
}

function StatusMark({
  tone,
  word,
  icon,
  spoken = true,
}: {
  tone: StatusLabelTone
  word: string
  icon?: ReactNode
  spoken?: boolean
}) {
  return (
    <StatusLabel
      tone={tone}
      icon={icon}
      title={word}
      className="agent-runtime-status"
      aria-hidden={spoken ? undefined : true}
    >
      <span className="sr-only">{word}</span>
    </StatusLabel>
  )
}

function whereOf(host: AgentRuntimesHost): string {
  return `on ${host.name}`
}

function Mark({ agent, name }: { agent: string; name: string }) {
  const mark = Object.hasOwn(MARKS, agent) ? MARKS[agent] : undefined
  return (
    <MarkTile>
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
    </MarkTile>
  )
}

function statusOf(
  source: AgentRuntimesSource,
  status: AgentRuntimeStatus,
): { tone: StatusLabelTone; word: string } {
  if (source.isUpdating(status.agent)) return { tone: "active", word: "Updating" }
  const checking = source.isChecking(status.agent)
  if (checking) return { tone: "active", word: "Checking" }
  if (status.state === "ready" && status.provisional)
    return { tone: "active", word: "Almost ready" }
  if (troubleOf(status)) return { tone: "warning", word: "Update failed" }
  return shown[status.state]
}

export function AgentRuntimesTab() {
  const source = useContext(AgentRuntimesContext)
  const [open, setOpen] = useState<OpenDialog | undefined>(undefined)
  const opened = useRef(open)
  opened.current = open
  const [refused, setRefused] = useState<RuntimeCommandProblem | undefined>(undefined)
  useFadingProblem(refused, setRefused)
  const current =
    open?.kind === "runtime"
      ? source?.agents.find(
          (each) => each.agent === open.agent && !waiting(source, each.agent),
        )
      : undefined
  const offered =
    open?.kind === "enable"
      ? source?.catalog?.find((each) => each.agent === open.agent && !each.enabled)
      : undefined
  useEffect(() => {
    if (open === undefined || current || offered) return
    if (open.kind === "enable" || source?.listed) setOpen(undefined)
  }, [open, source, current, offered])
  if (!source)
    return (
      <div className="settings-empty">
        <DesktopIcon name="terminal" />
        <p>Connect a gateway to view agents.</p>
      </div>
    )
  const where = whereOf(source.host)
  const updating = source.agents.some((each) => source.isUpdating(each.agent))
  const asking = source.agents.some((each) => source.isChecking(each.agent))
  const checking = source.agents.some(
    (each) => source.isChecking(each.agent) && !source.isUpdating(each.agent),
  )
  const run = (command: () => Promise<RuntimeCommandProblem | undefined>) => {
    setRefused(undefined)
    void command().then(setRefused)
  }
  const refusedAfterClose =
    (shown: OpenDialog | undefined) => (problem: RuntimeCommandProblem) => {
      if (opened.current !== shown) setRefused(problem)
    }
  const listedAgents = source.agents.filter((status) => !waiting(source, status.agent))
  const unenabledCatalog = (source.catalog ?? []).filter((launch) => !launch.enabled)
  return (
    <div className="agent-runtimes">
      <SettingsHeaderAction>
        <IconButton
          icon="refresh"
          label="Refresh"
          data-spinning={checking || undefined}
          disabled={asking || !source.listed}
          onClick={() => run(() => source.recheck())}
        />
        <Button
          variant="tinted"
          size="28"
          data-update-agents=""
          disabled={asking || updating || !source.agents.some(canUpdate)}
          onClick={() => run(() => source.update())}
        >
          {updating ? "Updating…" : "Update"}
        </Button>
      </SettingsHeaderAction>
      {refused ? <Problem text={problemText(refused)} /> : null}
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
      {listedAgents.length > 0 || unenabledCatalog.length > 0 ? (
        <ul className="agent-runtimes-list">
          {listedAgents.map((status) => {
            const name = nameOf(source, status.agent)
            const label = statusOf(source, status)
            return (
              <li key={status.agent}>
                <button
                  type="button"
                  className="agent-runtime-row"
                  data-state={status.state}
                  data-agent-runtime={status.agent}
                  data-generation={status.generation}
                  data-checking={source.isChecking(status.agent) || undefined}
                  data-updating={source.isUpdating(status.agent) || undefined}
                  onClick={() => setOpen({ kind: "runtime", agent: status.agent })}
                >
                  <Mark agent={status.agent} name={name} />
                  <span className="agent-runtime-words">
                    <span className="agent-runtime-name">{name}</span>
                    <span className="agent-runtime-detail">
                      {rowDetail(
                        label,
                        source.catalog?.some((each) => each.agent === status.agent),
                      )}
                    </span>
                  </span>
                  {status.notes && status.notes.length > 0 ? (
                    <span
                      className="agent-runtime-has-notes"
                      role="img"
                      aria-label="Has notes"
                      title="Has notes"
                    >
                      <DesktopIcon name="details" />
                    </span>
                  ) : null}
                  <StatusMark
                    tone={label.tone}
                    word={label.word}
                    spoken={label.tone !== "bad" && label.tone !== "warning"}
                  />
                </button>
              </li>
            )
          })}
          {unenabledCatalog.map((launch) => {
            const name = nameOf(source, launch.agent)
            return (
              <li key={launch.agent}>
                <button
                  type="button"
                  className="agent-runtime-row"
                  data-state="not-enabled"
                  data-agent-runtime={launch.agent}
                  onClick={() => setOpen({ kind: "enable", agent: launch.agent })}
                >
                  <Mark agent={launch.agent} name={name} />
                  <span className="agent-runtime-words">
                    <span className="agent-runtime-name">{name}</span>
                    <span className="agent-runtime-detail">From the catalog</span>
                  </span>
                  <StatusMark tone="neutral" word="Not enabled" icon={<Power />} />
                </button>
              </li>
            )
          })}
        </ul>
      ) : null}
      {offered ? (
        <EnableDialog
          launch={offered}
          source={source}
          onOpenChange={(next) => {
            if (!next) setOpen(undefined)
          }}
          onRefusedAfterClose={refusedAfterClose(open)}
        />
      ) : null}
      {current ? (
        <AgentRuntimeDialog
          status={current}
          source={source}
          onOpenChange={(next) => {
            if (!next) setOpen(undefined)
          }}
          onRefusedAfterClose={refusedAfterClose(open)}
        />
      ) : null}
    </div>
  )
}

type OpenDialog = { readonly kind: "enable" | "runtime"; readonly agent: string }

function waiting(source: AgentRuntimesSource, agent: string): boolean {
  return (source.catalog ?? []).some((each) => each.agent === agent && !each.enabled)
}

function launchText(launch: CatalogLaunch): string {
  return [launch.program, ...launch.arguments].join(" ")
}

function EnableDialog({
  launch,
  source,
  onOpenChange,
  onRefusedAfterClose,
}: {
  launch: CatalogLaunch
  source: AgentRuntimesSource
  onOpenChange: (open: boolean) => void
  onRefusedAfterClose: (problem: RuntimeCommandProblem) => void
}) {
  const name = nameOf(source, launch.agent)
  const where = whereOf(source.host)
  const [asking, setBusy] = useState(false)
  const [refused, setRefused] = useState<RuntimeCommandProblem | undefined>(undefined)
  const status = source.agents.find((each) => each.agent === launch.agent)
  const busy = asking || source.isEnabling?.(launch.agent) === true
  const admin = source.setEnabled !== undefined && refused?.kind !== "not_allowed"
  const enable = async () => {
    if (!source.setEnabled) return
    setBusy(true)
    setRefused(undefined)
    const answer = await source.setEnabled(launch.agent, true, launch.launchDigest)
    setBusy(false)
    setRefused(answer)
    if (answer) onRefusedAfterClose(answer)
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
      description="Not enabled yet."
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
        {status?.path ? null : (
          <p className="agent-runtime-note">Not installed {where} yet.</p>
        )}
        {admin ? null : (
          <p className="agent-runtime-note">Only an admin can enable it.</p>
        )}
        {refused && refused.kind !== "not_allowed" ? (
          <Problem text={problemText(refused)} />
        ) : null}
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

function Notes({ notes }: { notes: readonly AgentRuntimeNote[] }) {
  return (
    <ul className="agent-runtime-notes" aria-label="Notes">
      {notes.map((note) => (
        <li key={note.kind} className="agent-runtime-note" data-note={note.kind}>
          <DesktopIcon name="details" />
          <span>{noteText(note)}</span>
        </li>
      ))}
    </ul>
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
      {problem ? <Problem text={problemText(problem)} /> : null}
    </form>
  )
}

function AgentRuntimeDialog({
  status,
  source,
  onOpenChange,
  onRefusedAfterClose,
}: {
  status: AgentRuntimeStatus
  source: AgentRuntimesSource
  onOpenChange: (open: boolean) => void
  onRefusedAfterClose: (problem: RuntimeCommandProblem) => void
}) {
  const name = nameOf(source, status.agent)
  const where = whereOf(source.host)
  const updating = source.isUpdating(status.agent)
  const checking = updating || source.isChecking(status.agent)
  const [typing, setTyping] = useState(false)
  const [refused, setRefused] = useState<RuntimeCommandProblem | undefined>(undefined)
  useFadingProblem(refused, setRefused)
  const typed = source.pickFile === undefined
  const enabledLaunch = source.catalog?.find(
    (each) => each.agent === status.agent && each.enabled,
  )
  const turningOff = source.isEnabling?.(status.agent) === true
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
    if (updating) return "Updating…"
    if (checking) return "Checking…"
    switch (status.state) {
      case "resolving":
        return "Looking…"
      case "ready":
        return status.provisional ? "Reading shell settings…" : undefined
      case "missing":
        return `Not installed ${where}.`
      case "unresolved":
        return undefined
      case "outdated":
        return "Too old. Update it."
      case "blocked":
        return status.updateCommand
          ? "This version doesn't work. Update it."
          : "Nessa doesn't support this version yet."
      case "shadowed":
        return "A newer copy is installed."
      case "invalid":
        return undefined
      case "managed":
        return "Provided by this workspace."
    }
  })()
  const trouble = troubleOf(status)
  const needsUpdate =
    status.state === "outdated" || status.state === "blocked" || trouble !== undefined
  const updates = updating || canUpdate(status)
  const command =
    status.state === "missing"
      ? status.installCommand
      : needsUpdate && (trouble || !updates)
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
              data-spinning={(checking && !updating) || resolving || undefined}
              disabled={checking || resolving}
              onClick={() => {
                setRefused(undefined)
                void source.recheck(status.agent).then(setRefused)
              }}
            >
              <DesktopIcon name="refresh" />
              {checking && !updating ? "Checking…" : "Check again"}
            </Button>
          )}
          <DialogClose asChild>
            <Button variant={updates && needsUpdate ? "plain" : "tinted"} size="28">
              Done
            </Button>
          </DialogClose>
          {updates ? (
            <Button
              variant={needsUpdate ? "tinted" : "plain"}
              size="28"
              data-update-agent={status.agent}
              disabled={checking}
              onClick={() => {
                setRefused(undefined)
                void source.update(status.agent).then(setRefused)
              }}
            >
              {updating ? "Updating…" : "Update"}
            </Button>
          ) : null}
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
                    {status.required &&
                    status.state !== "ready" &&
                    status.state !== "blocked" ? (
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
            {status.notes && status.notes.length > 0 ? (
              <Notes notes={status.notes} />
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
              <Problem text="Couldn't read shell settings." />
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
            {trouble && !updating ? <Problem text={trouble} /> : null}
            {refused ? <Problem text={problemText(refused)} /> : null}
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
                  ? "Installed elsewhere? Type its path"
                  : "Installed elsewhere? Choose the file"}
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
            {enabledLaunch && source.setEnabled ? (
              <button
                type="button"
                className="agent-runtime-link"
                disabled={checking || turningOff}
                onClick={() => {
                  setRefused(undefined)
                  void source
                    .setEnabled?.(status.agent, false, enabledLaunch.launchDigest)
                    .then((answer) => {
                      setRefused(answer)
                      if (answer) onRefusedAfterClose(answer)
                    })
                }}
              >
                {turningOff ? "Turning off…" : `Turn off ${name} ${where}`}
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
