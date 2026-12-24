import type { RpcRequester } from "../application/session-port.js"
import { bounds, ProductMethod } from "../generated/product.js"
import type {
  TerminalOpenParams,
  TerminalReadParams,
  TerminalReadResult,
  TerminalResumeSettings,
  TerminalResumeState,
  TerminalSummary,
  TerminalViewParams,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The person's terminals (`terminal.*`): real shells on the gateway's machine,
 * shown in views. The gateway lays the screen out and sends each view its
 * rows as `terminal.output` events; a view paints them and sends keys back.
 *
 * Several views may show one terminal. The view the person is typing in sets
 * the size (`focus`); the others report their fit (`fit`) and scale.
 */
export type TerminalApi = {
  /** Start a terminal. The same `requestId` again answers the terminal it started. */
  open(params: TerminalOpenParams): Promise<TerminalSummary>
  /** The person's terminals, oldest first; afterwards `terminal.listed` follows each change. */
  list(): Promise<TerminalSummary[]>
  /** Show a terminal in a view: a checkpoint of its screen, then live output. */
  attach(params: TerminalViewParams): Promise<void>
  /** The view took the keyboard: the terminal takes its fit. */
  focus(params: TerminalViewParams): Promise<void>
  /** The view's box changed; it resizes the terminal only while the view owns the size. */
  fit(params: TerminalViewParams): Promise<void>
  /** Stop showing a terminal in a view. It keeps running. */
  detach(terminalId: string, viewId: string): Promise<void>
  /** Bytes for the terminal's program. */
  input(terminalId: string, bytes: Uint8Array): Promise<void>
  /** Retained rows for one view, answered as a `history` message on that view. */
  history(terminalId: string, viewId: string, start: number, count: number): Promise<void>
  read(params: TerminalReadParams): Promise<TerminalReadResult>
  /** End a terminal: hung up, then killed after 5 s, and gone from the list. */
  close(terminalId: string): Promise<void>
  /** Give a terminal the person's own name (1 to 80 characters); every list shows it. */
  rename(terminalId: string, title: string): Promise<void>
  /**
   * Whether programs in terminals come back after the gateway restarts
   * (OSC 7577), which ones, and the programs kept now.
   */
  resumeSettings(): Promise<TerminalResumeState>
  /** Keep resume settings; answers what is kept. Turning it off forgets every kept program. */
  setResumeSettings(settings: TerminalResumeSettings): Promise<TerminalResumeState>
  /** Forget one kept program: it does not come back. Its terminal keeps running. */
  forgetSaved(terminalId: string): Promise<TerminalResumeState>
}

/** The largest input the gateway takes in one call, before base64. */
export const terminalInputLimit = 32 * 1024

export function createTerminalApi(port: RpcRequester): TerminalApi {
  const session = checkedRequests(port)
  const done = async (method: string, params: unknown) => {
    await session.request(method, params)
  }
  return {
    open: async (params) => {
      const answer = await session.request(ProductMethod.TerminalOpen, params)
      if (!isRecord(answer) || !isSummary(answer.terminal))
        throw new Error("Invalid terminal open response")
      return answer.terminal
    },
    list: async () => {
      const answer = await session.request(ProductMethod.TerminalList, {})
      if (
        !isRecord(answer) ||
        !Array.isArray(answer.terminals) ||
        !answer.terminals.every(isSummary)
      )
        throw new Error("Invalid terminal list response")
      return answer.terminals
    },
    attach: (params) => done(ProductMethod.TerminalAttach, params),
    focus: (params) => done(ProductMethod.TerminalFocus, params),
    fit: (params) => done(ProductMethod.TerminalFit, params),
    detach: (terminalId, viewId) =>
      done(ProductMethod.TerminalDetach, { terminalId, viewId }),
    input: async (terminalId, bytes) => {
      // One call per piece, in order: a large paste stays under the gateway's limit.
      for (let at = 0; at < bytes.length || at === 0; at += terminalInputLimit) {
        await done(ProductMethod.TerminalInput, {
          terminalId,
          data: base64(bytes.subarray(at, at + terminalInputLimit)),
        })
        if (bytes.length === 0) break
      }
    },
    history: (terminalId, viewId, start, count) =>
      done(ProductMethod.TerminalHistory, { terminalId, viewId, start, count }),
    read: async (params) =>
      (await session.request(ProductMethod.TerminalRead, params)) as TerminalReadResult,
    close: (terminalId) => done(ProductMethod.TerminalClose, { terminalId }),
    rename: (terminalId, title) =>
      done(ProductMethod.TerminalRename, { terminalId, title }),
    resumeSettings: async () =>
      resumeState(await session.request(ProductMethod.TerminalResumeSettings, {})),
    setResumeSettings: async (settings) =>
      resumeState(
        await session.request(ProductMethod.TerminalSetResumeSettings, settings),
      ),
    forgetSaved: async (terminalId) =>
      resumeState(
        await session.request(ProductMethod.TerminalForgetSaved, { terminalId }),
      ),
  }
}

function resumeState(answer: unknown): TerminalResumeState {
  if (
    !isRecord(answer) ||
    !isRecord(answer.settings) ||
    typeof answer.settings.enabled !== "boolean" ||
    !Array.isArray(answer.settings.rules) ||
    !answer.settings.rules.every(isRule) ||
    !Array.isArray(answer.saved) ||
    !answer.saved.every(isSavedProgram)
  )
    throw new Error("Invalid terminal resume settings response")
  if (answer.more && answer.saved.length !== bounds.maxSavedTerminalPrograms)
    throw new Error(
      "Invalid terminal resume settings response: short page marked as truncated",
    )
  return answer as unknown as TerminalResumeState
}

function isRule(value: unknown): boolean {
  return (
    isRecord(value) &&
    typeof value.program === "string" &&
    (value.action === "allow" || value.action === "never") &&
    (value.folder === undefined || typeof value.folder === "string") &&
    (value.args === undefined ||
      (Array.isArray(value.args) && value.args.every((arg) => typeof arg === "string")))
  )
}

function isSavedProgram(value: unknown): boolean {
  return (
    isRecord(value) &&
    typeof value.terminalId === "string" &&
    typeof value.title === "string" &&
    typeof value.command === "string" &&
    (value.folder === undefined || typeof value.folder === "string") &&
    typeof value.savedAtMs === "number" &&
    typeof value.comesBack === "boolean" &&
    typeof value.open === "boolean"
  )
}

function base64(bytes: Uint8Array): string {
  let binary = ""
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value)
}

const programStates = new Set(["idle", "working", "done", "blocked", "error"])
const blockedKinds = new Set(["permission", "question", "auth"])

function isProgramStatus(value: unknown): boolean {
  if (
    !isRecord(value) ||
    typeof value.state !== "string" ||
    !programStates.has(value.state) ||
    typeof value.updatedAtMs !== "number" ||
    !Number.isSafeInteger(value.updatedAtMs) ||
    value.updatedAtMs < 0
  ) {
    return false
  }
  if (value.kind !== undefined) {
    if (
      value.state !== "blocked" ||
      typeof value.kind !== "string" ||
      !blockedKinds.has(value.kind)
    ) {
      return false
    }
  }
  if (value.progress !== undefined) {
    if (
      (value.state !== "working" && value.state !== "blocked") ||
      typeof value.progress !== "number" ||
      !Number.isInteger(value.progress) ||
      value.progress < 0 ||
      value.progress > 100
    ) {
      return false
    }
  }
  if (
    value.app !== undefined &&
    (typeof value.app !== "string" || value.app.length < 1 || value.app.length > 32)
  ) {
    return false
  }
  if (
    value.title !== undefined &&
    (typeof value.title !== "string" || value.title.length < 1)
  ) {
    return false
  }
  if (
    value.msg !== undefined &&
    (typeof value.msg !== "string" || value.msg.length < 1)
  ) {
    return false
  }
  return true
}

/** A summary the window can rely on: the fields it reads are there and typed. */
export function isSummary(value: unknown): value is TerminalSummary {
  return (
    isRecord(value) &&
    typeof value.terminalId === "string" &&
    typeof value.title === "string" &&
    (value.kind === "shell" || value.kind === "run") &&
    typeof value.requestId === "string" &&
    typeof value.folder === "string" &&
    typeof value.shell === "string" &&
    typeof value.runsOn === "string" &&
    value.runsOn.length > 0 &&
    typeof value.startedAtMs === "number" &&
    (value.state === "running" || value.state === "exited") &&
    (value.channelId === undefined || typeof value.channelId === "string") &&
    (value.conversationId === undefined || typeof value.conversationId === "string") &&
    (value.exitStatus === undefined || typeof value.exitStatus === "number") &&
    (value.endedAtMs === undefined || typeof value.endedAtMs === "number") &&
    (value.programStatus === undefined || isProgramStatus(value.programStatus)) &&
    (value.resumeCommand === undefined || typeof value.resumeCommand === "string") &&
    (value.resumedAtMs === undefined || typeof value.resumedAtMs === "number")
  )
}
