import type { RpcRequester } from "../ports/session-port.js"
import { ProductMethod } from "../generated/product.js"
import type {
  TerminalListResult,
  TerminalOpenParams,
  TerminalOpenResult,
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
    open: async (params) =>
      ((await session.request(ProductMethod.TerminalOpen, params)) as TerminalOpenResult)
        .terminal,
    list: async () =>
      ((await session.request(ProductMethod.TerminalList, {})) as TerminalListResult)
        .terminals,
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
      (await session.request(
        ProductMethod.TerminalResumeSettings,
        {},
      )) as TerminalResumeState,
    setResumeSettings: async (settings) =>
      (await session.request(
        ProductMethod.TerminalSetResumeSettings,
        settings,
      )) as TerminalResumeState,
    forgetSaved: async (terminalId) =>
      (await session.request(ProductMethod.TerminalForgetSaved, {
        terminalId,
      })) as TerminalResumeState,
  }
}

function base64(bytes: Uint8Array): string {
  let binary = ""
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}
