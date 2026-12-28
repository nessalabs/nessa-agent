import {
  agentChoice,
  agentChoices,
  type AgentId,
} from "../../../onboarding/model/onboarding"
export type TerminalProgramState = "idle" | "working" | "done" | "blocked" | "error"

export type TerminalBlockedKind = "permission" | "question" | "auth"

export interface TerminalProgramStatus {
  readonly state: TerminalProgramState
  readonly kind?: TerminalBlockedKind
  readonly progress?: number
  readonly app?: string
  readonly title?: string
  readonly msg?: string
  readonly updatedAtMs: number
}

export type TerminalAgent = AgentId

export interface TerminalEntry {
  readonly id: string
  readonly title: string
  readonly kind: "shell" | "run"
  readonly channelId: string
  readonly conversationId?: string
  readonly requestId: string
  readonly folder: string
  readonly shell: string
  readonly runsOn: string
  readonly startedAtMs: number
  readonly state: "running" | "exited"
  readonly exitStatus?: number
  readonly endedAtMs?: number
  readonly programStatus?: TerminalProgramStatus
  readonly gatewayId?: string
  readonly gatewayLabel?: string
}

const runsOnLabels: Readonly<Record<string, string>> = {
  here: "This Mac",
  boat: "Boat VM",
  agent37: "Agent37 VM",
}

export function terminalRunsOnLabel(runsOn: string): string {
  return Object.hasOwn(runsOnLabels, runsOn) ? runsOnLabels[runsOn] : runsOn
}

export function terminalAgentOf(
  terminal: Pick<TerminalEntry, "programStatus"> | undefined,
): TerminalAgent | null {
  const app = terminal?.programStatus?.app?.toLowerCase()
  if (!app) return null
  return (
    agentChoices().find((choice) => choice.description.terminalApps.includes(app))?.id ??
    null
  )
}

export function terminalAgentName(agent: TerminalAgent): string {
  return agentChoice(agent)?.name ?? agent
}

const blockedKindCopy: Readonly<Record<TerminalBlockedKind, string>> = {
  permission: "Needs permission",
  question: "Has a question",
  auth: "Needs sign-in",
}

export function terminalStatusLine(status: TerminalProgramStatus): string {
  if (status.msg) return status.msg
  switch (status.state) {
    case "blocked":
      return status.kind ? blockedKindCopy[status.kind] : "Waiting on you"
    case "working":
      return status.progress !== undefined ? `Working · ${status.progress}%` : "Working"
    case "done":
      return "Finished"
    case "error":
      return "Failed"
    case "idle":
      return "Idle"
  }
}

export function effectiveTerminalStatus(
  terminal: Pick<TerminalEntry, "state" | "programStatus"> | undefined,
): TerminalProgramStatus | undefined {
  const status = terminal?.programStatus
  if (!status) return undefined
  if (
    terminal.state === "exited" &&
    (status.state === "working" || status.state === "blocked")
  ) {
    return undefined
  }
  return status
}

export function isOverviewTerminalAgent(terminal: TerminalEntry): boolean {
  if (terminalAgentOf(terminal) === null) return false
  if (terminal.state === "running") return true
  const state = effectiveTerminalStatus(terminal)?.state
  return state === "done" || state === "error"
}

export function terminalOverviewGroup(
  terminal: Pick<TerminalEntry, "programStatus">,
): "needsYou" | "working" | "finished" | "earlier" {
  switch (terminal.programStatus?.state) {
    case "blocked":
      return "needsYou"
    case "working":
      return "working"
    case "done":
    case "error":
      return "finished"
    default:
      return "earlier"
  }
}

export function terminalsById(
  list: readonly TerminalEntry[],
): Readonly<Record<string, TerminalEntry>> {
  return Object.fromEntries(list.map((terminal) => [terminal.id, terminal]))
}

export function channelShells(
  terminals: Readonly<Record<string, TerminalEntry>>,
  channelId: string,
): TerminalEntry[] {
  return Object.values(terminals)
    .filter((terminal) => terminal.kind === "shell" && terminal.channelId === channelId)
    .sort((a, b) => b.startedAtMs - a.startedAtMs)
}

export function firstShellChannel(
  terminals: Readonly<Record<string, TerminalEntry>>,
  preferredChannelId?: string,
  liveChannels?: ReadonlySet<string>,
): string | undefined {
  const live = (channelId: string) =>
    liveChannels === undefined || liveChannels.has(channelId)
  if (
    preferredChannelId &&
    live(preferredChannelId) &&
    channelShells(terminals, preferredChannelId).length > 0
  )
    return preferredChannelId
  return Object.values(terminals)
    .filter((terminal) => terminal.kind === "shell" && live(terminal.channelId))
    .sort((a, b) => b.startedAtMs - a.startedAtMs)[0]?.channelId
}

export type TerminalOpenFailure =
  | "unavailable"
  | "limit"
  | "folder-missing"
  | "not-found"
  | "start-failed"
  | "start-unsure"

export class TerminalOpenError extends Error {
  readonly reason: TerminalOpenFailure

  constructor(reason: TerminalOpenFailure) {
    super(`The terminal did not open: ${reason}`)
    this.reason = reason
    this.name = "TerminalOpenError"
  }
}

export const TERMINAL_OPEN_FAILED_TITLE = "Couldn’t open a terminal"

export const terminalOpenFailureWords: Readonly<Record<TerminalOpenFailure, string>> = {
  unavailable: "Terminals aren't available on this computer.",
  limit: "Too many terminals are open. Close one and try again.",
  "folder-missing": "The chat's folder is gone.",
  "not-found": "This chat is gone.",
  "start-failed": "The shell didn't start.",
  "start-unsure":
    "The shell may have started. Check your terminals before you try again.",
}

export const terminalOpenFailures = Object.keys(
  terminalOpenFailureWords,
) as readonly TerminalOpenFailure[]

export type TerminalOpenNextStep = "channel-settings" | "terminal-list" | "retry"

export const terminalOpenFailureNextStep: Readonly<
  Record<TerminalOpenFailure, TerminalOpenNextStep | null>
> = {
  unavailable: null,
  limit: "terminal-list",
  "folder-missing": "channel-settings",
  "not-found": null,
  "start-failed": "retry",
  "start-unsure": "terminal-list",
}

export function terminalOpenFailureReason(error: unknown): TerminalOpenFailure {
  return error instanceof TerminalOpenError ? error.reason : "unavailable"
}

export function terminalOpenFailureKey(reason: TerminalOpenFailure): string {
  return `terminal-open:${reason}`
}

export function terminalOpenFailureNote(
  error: unknown,
  options: { readonly key?: string } = {},
): {
  readonly reason: TerminalOpenFailure
  readonly key: string
  readonly title: string
  readonly body: string
} {
  const reason = terminalOpenFailureReason(error)
  return {
    reason,
    key: options.key ?? terminalOpenFailureKey(reason),
    title: TERMINAL_OPEN_FAILED_TITLE,
    body: terminalOpenFailureWords[reason],
  }
}
