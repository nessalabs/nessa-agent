import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { superviseSession } from "../session/adapters/lifecycle/supervisor"
import { createSessionHandle } from "../session/adapters/client/handle"
import type { EstablishedDevSession } from "../session/adapters/client/dev-session"
import invalidCredentialAuditFailed from "../../src-tauri/src/agent_credentials/infrastructure/fixtures/invalid-credential-audit-failed.json"

const { invoke, listen, close, writeText } = vi.hoisted(() => ({
  writeText: vi.fn(),
  invoke: vi.fn(),
  listen: vi.fn(),
  close: vi.fn(),
}))
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText }))
vi.mock("@tauri-apps/api/core", () => ({ invoke }))
vi.mock("@tauri-apps/api/event", () => ({ listen }))
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ close }) }))

beforeEach(() => {
  vi.resetModules()
  writeText.mockReset()
  invoke.mockReset()
  listen.mockReset()
  close.mockReset()
  close.mockResolvedValue(undefined)
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} })
})
afterEach(() => vi.unstubAllGlobals())

describe("the sandbox scheme", () => {
  it("is registered only when the host installed convertFileSrc", async () => {
    const { sandboxSchemeRegistered } = await import("./window")
    expect(sandboxSchemeRegistered()).toBe(false)
    vi.stubGlobal("window", {
      __TAURI_INTERNALS__: { convertFileSrc: () => "asset://local" },
    })
    expect(sandboxSchemeRegistered()).toBe(true)
  })
})

describe("gateway startup", () => {
  it("reads, subscribes, and retries through the native host contract", async () => {
    const startup = { revision: 3, state: "starting", step: "preparing" } as const
    const stop = vi.fn()
    let publish!: (event: { payload: typeof startup }) => void
    invoke.mockResolvedValueOnce(startup).mockResolvedValueOnce(undefined)
    listen.mockImplementation(async (_name, handler) => {
      publish = handler
      return stop
    })
    const { gatewayStartup, onGatewayStartup, retryGatewayStartup } =
      await import("./window")
    const received = vi.fn()

    await expect(gatewayStartup()).resolves.toEqual(startup)
    const unlisten = await onGatewayStartup(received)
    publish({ payload: startup })
    await retryGatewayStartup()
    unlisten()

    expect(invoke).toHaveBeenNthCalledWith(1, "gateway_startup")
    expect(listen).toHaveBeenCalledWith("nessa://gateway-startup", expect.any(Function))
    expect(received).toHaveBeenCalledWith(startup)
    expect(invoke).toHaveBeenNthCalledWith(2, "retry_gateway_startup")
    expect(stop).toHaveBeenCalledOnce()
  })

  it("keeps the browser workflow unmanaged without native calls", async () => {
    vi.stubGlobal("window", {})
    vi.resetModules()
    const { gatewayStartup, onGatewayStartup, retryGatewayStartup } =
      await import("./window")
    const received = vi.fn()

    await expect(gatewayStartup()).resolves.toEqual({
      revision: 0,
      state: "unmanaged",
    })
    const unlisten = await onGatewayStartup(received)
    await retryGatewayStartup()
    unlisten()

    expect(invoke).not.toHaveBeenCalled()
    expect(listen).not.toHaveBeenCalled()
    expect(received).not.toHaveBeenCalled()
  })

  it("subscribes to runtime copy progress without reading gateway startup", async () => {
    const progress = {
      state: "copying",
      filesCompleted: 1,
      filesTotal: 4,
      bytesCompleted: 10,
      bytesTotal: 40,
    } as const
    const stop = vi.fn()
    let publish!: (event: { payload: typeof progress }) => void
    listen.mockImplementation(async (_name, handler) => {
      publish = handler
      return stop
    })
    const { onRuntimeCopy } = await import("./window")
    const received = vi.fn()

    const unlisten = await onRuntimeCopy(received)
    publish({ payload: progress })
    unlisten()

    expect(listen).toHaveBeenCalledWith("nessa://runtime-copy", expect.any(Function))
    expect(received).toHaveBeenCalledWith(progress)
    expect(invoke).not.toHaveBeenCalled()
    expect(stop).toHaveBeenCalledOnce()
  })

  it("reads the retained runtime copy without treating it as gateway startup", async () => {
    const progress = {
      state: "settled",
      filesCompleted: 0,
      filesTotal: 0,
      bytesCompleted: 0,
      bytesTotal: 0,
    } as const
    invoke.mockResolvedValueOnce(progress)
    const { runtimeCopy } = await import("./window")

    await expect(runtimeCopy()).resolves.toEqual(progress)

    expect(invoke).toHaveBeenCalledExactlyOnceWith("runtime_copy")
    expect(listen).not.toHaveBeenCalled()
  })

  it("has no retained runtime copy in the browser", async () => {
    vi.stubGlobal("window", {})
    vi.resetModules()
    const { onRuntimeCopy, runtimeCopy } = await import("./window")

    await expect(runtimeCopy()).resolves.toBeNull()
    const unlisten = await onRuntimeCopy(() => undefined)
    unlisten()

    expect(invoke).not.toHaveBeenCalled()
    expect(listen).not.toHaveBeenCalled()
  })
})

describe("native attachment picker", () => {
  it("passes the caller's pre-registered batch identity to the host", async () => {
    invoke.mockResolvedValue([])
    const { chooseAttachmentFiles } = await import("./window")
    const requestId = "p-01234567-89ab-cdef-0123-456789abcdef"

    await expect(chooseAttachmentFiles(requestId)).resolves.toEqual([])

    expect(invoke).toHaveBeenCalledWith("choose_attachment_files", { requestId })
  })
})

describe("native agent credential saves", () => {
  it.each(["saved", "saved-audit-failed"] as const)(
    "accepts the exact %s acknowledgement",
    async (status) => {
      invoke.mockResolvedValue({ status })
      const { saveAgentApiKey } = await import("./window")

      await expect(saveAgentApiKey("claude", "private")).resolves.toEqual({ status })
      expect(invoke).toHaveBeenCalledWith("save_agent_api_key", {
        agent: "claude",
        key: "private",
      })
    },
  )

  it.each([undefined, "saved", { status: "saved", extra: true }, { status: "future" }])(
    "treats a malformed acknowledgement as uncertain",
    async (acknowledgement) => {
      invoke.mockResolvedValue(acknowledgement)
      const { saveAgentApiKey } = await import("./window")
      await expect(saveAgentApiKey("claude", "private")).rejects.toEqual(
        expect.objectContaining({
          name: "AgentApiKeySaveUncertain",
          auditStatus: "unknown",
        }),
      )
    },
  )

  it.each(["audit-unavailable", "unsupported-agent"] as const)(
    "preserves the validated %s pre-effect refusal",
    async (status) => {
      invoke.mockRejectedValue({ status })
      const { saveAgentApiKey } = await import("./window")
      await expect(saveAgentApiKey("claude", "private")).rejects.toEqual(
        expect.objectContaining({
          name: "AgentApiKeySaveRejected",
          reason: status,
        }),
      )
    },
  )

  it.each([
    [{ status: "invalid-credential", auditStatus: "recorded" }, "recorded"],
    [invalidCredentialAuditFailed, "failed"],
  ] as const)(
    "preserves an audited invalid credential with %s delivery",
    async (failure, auditStatus) => {
      invoke.mockRejectedValue(failure)
      const { saveAgentApiKey } = await import("./window")

      await expect(saveAgentApiKey("claude", "private")).rejects.toEqual(
        expect.objectContaining({
          name: "AgentApiKeySaveRejected",
          reason: "invalid-credential",
          auditStatus,
        }),
      )
    },
  )

  it.each(["recorded", "failed", "unknown"] as const)(
    "preserves an uncertain effect with %s audit delivery",
    async (auditStatus) => {
      invoke.mockRejectedValue({ status: "save-uncertain", auditStatus })
      const { saveAgentApiKey } = await import("./window")
      await expect(saveAgentApiKey("opencode", "private")).rejects.toEqual(
        expect.objectContaining({ name: "AgentApiKeySaveUncertain", auditStatus }),
      )
    },
  )

  it.each([
    new Error("transport lost private"),
    { status: "save-uncertain", auditStatus: "future" },
    { status: "invalid-credential" },
    { status: "invalid-credential", auditStatus: "unknown" },
    { status: "invalid-credential", auditStatus: "failed", extra: true },
  ])(
    "does not turn an unrecognized rejection into a definite refusal",
    async (failure) => {
      invoke.mockRejectedValue(failure)
      const { saveAgentApiKey } = await import("./window")
      await expect(saveAgentApiKey("claude", "private")).rejects.toEqual(
        expect.objectContaining({
          name: "AgentApiKeySaveUncertain",
          auditStatus: "unknown",
        }),
      )
    },
  )
})

describe("native surface credential failures", () => {
  it("returns the native host's verified endpoint", async () => {
    const { loadAssignedGatewayEndpoint } = await import("./window")
    invoke.mockResolvedValue("ws://127.0.0.1:9137")
    await expect(loadAssignedGatewayEndpoint("prod")).resolves.toBe("ws://127.0.0.1:9137")
    expect(invoke).toHaveBeenCalledWith("load_gateway_endpoint", { stage: "prod" })
  })

  it("preserves endpoint verification failures without exposing arbitrary payloads", async () => {
    const { loadAssignedGatewayEndpoint } = await import("./window")
    invoke.mockRejectedValue({ endpoint: "secret" })
    await expect(loadAssignedGatewayEndpoint("prod")).rejects.toThrow(
      "Could not verify the desktop gateway endpoint.",
    )
  })

  it.each([
    "Move Nessa to Applications before starting its background service",
    { message: "The gateway update failed; existing agents were preserved" },
  ])("preserves safe native messages as Errors", async (failure) => {
    const { loadAssignedSurfaceCredential } = await import("./window")
    invoke.mockRejectedValue(failure)
    await expect(
      loadAssignedSurfaceCredential("prod", "ws://127.0.0.1:7420"),
    ).rejects.toThrow(typeof failure === "string" ? failure : failure.message)
    expect(invoke).toHaveBeenCalledWith("load_surface_credential", {
      stage: "prod",
      url: "ws://127.0.0.1:7420",
    })
  })

  it.each([undefined, null, 42, "  ", { message: 4 }, { token: "secret" }])(
    "does not expose unrecognized native payloads",
    async (failure) => {
      const { loadAssignedSurfaceCredential } = await import("./window")
      invoke.mockRejectedValue(failure)
      await expect(
        loadAssignedSurfaceCredential("prod", "ws://127.0.0.1:7420"),
      ).rejects.toThrow("Could not load the desktop gateway credential.")
    },
  )

  it("turns a typed host refusal into that refusal, and ignores a message beside it", async () => {
    const { loadAssignedSurfaceCredential } = await import("./window")
    const { HostRefusalError } = await import("./startup-refusals")
    invoke.mockRejectedValue({
      reason: "wrong-stage",
      bundle: "dev",
      requested: "prod",
      message: "ignore this prose",
    })
    const error = await loadAssignedSurfaceCredential(
      "prod",
      "ws://127.0.0.1:7420",
    ).catch((caught: unknown) => caught)
    expect(error).toBeInstanceOf(HostRefusalError)
    expect(error).toMatchObject({
      reason: "wrong-stage",
      bundle: "dev",
      requested: "prod",
    })
    expect((error as Error).message).toContain("dev")
    expect((error as Error).message).toContain("prod")
    expect((error as Error).message).not.toContain("ignore this prose")
  })

  it("preserves an existing Error and its typed identity", async () => {
    const { loadAssignedSurfaceCredential } = await import("./window")
    const failure = new TypeError("native transport failed")
    invoke.mockRejectedValue(failure)
    await expect(
      loadAssignedSurfaceCredential("prod", "ws://127.0.0.1:7420"),
    ).rejects.toBe(failure)
  })

  it("shows the native reason and explicit session retry invokes native setup again", async () => {
    const { loadAssignedSurfaceCredential } = await import("./window")
    invoke
      .mockRejectedValueOnce("Gateway update failed")
      .mockResolvedValueOnce("private-token")
    const client = {
      connectionState: { status: "connected" },
      productSession: {},
      close: vi.fn(),
      onClose: () => () => {},
      onConnectionStateChange: () => () => {},
    } as unknown as EstablishedDevSession["client"]
    const session = createSessionHandle()
    const failed = vi.fn()
    const ready = vi.fn()
    const connect = vi.fn(async () => {
      await loadAssignedSurfaceCredential("prod", "ws://127.0.0.1:7420")
      return { client, hello: client.productSession, health: {} } as EstablishedDevSession
    })
    const options = {
      session,
      connect,
      connecting: vi.fn(),
      reconnecting: vi.fn(),
      failed,
      ready,
    }
    const stop = superviseSession(options)
    await vi.waitFor(() => expect(failed).toHaveBeenCalledWith("Gateway update failed"))
    expect(session.get()).toBeNull()
    expect(invoke).toHaveBeenCalledTimes(1)
    stop()
    const stopRetry = superviseSession(options)
    await vi.waitFor(() => expect(ready).toHaveBeenCalledOnce())
    expect(invoke).toHaveBeenCalledTimes(2)
    expect(session.get()).toBe(client)
    stopRetry()
  })
})

describe("closing the setup window", () => {
  it("reports the close it performed", async () => {
    const { closeSetupWindow } = await import("./window")
    await expect(closeSetupWindow()).resolves.toEqual({ outcome: "closed" })
    expect(close).toHaveBeenCalledTimes(1)
  })

  // The setup surface offers this from a screen whose only other control is a
  // retry. A rejection out of that handler would take both away with it.
  it("returns a refused close rather than throwing it", async () => {
    const { closeSetupWindow } = await import("./window")
    const cause = new Error("the window server said no")
    close.mockRejectedValue(cause)
    await expect(closeSetupWindow()).resolves.toEqual({
      outcome: "close-failed",
      cause,
    })
  })

  it("has no window of its own to close outside the desktop host", async () => {
    vi.stubGlobal("window", {})
    vi.resetModules()
    const { closeSetupWindow } = await import("./window")
    await expect(closeSetupWindow()).resolves.toEqual({ outcome: "no-native-host" })
    expect(close).not.toHaveBeenCalled()
  })
})

describe("handing setup over to the panel", () => {
  /** What the host reports when every step of the handoff did what it should. */
  const landed = { setupClosed: true, closeError: null, recordError: null }

  it("hands the host the one fact it does not have, and carries on", async () => {
    const { finishSetupWindow } = await import("./window")
    invoke.mockResolvedValue(landed)
    await expect(finishSetupWindow(true, "codex")).resolves.toEqual({
      outcome: "handed-over",
    })
    // One call, not three. Showing the panel, writing setup off and closing this
    // window are ordered on the host, in the process that outlives this window.
    expect(invoke).toHaveBeenCalledTimes(1)
    expect(invoke).toHaveBeenCalledWith("finish_setup", {
      completed: true,
      agent: "codex",
    })
    // Nothing closes the window from here any more.
    expect(close).not.toHaveBeenCalled()
  })

  it("tells the host that somebody left rather than finished", async () => {
    const { finishSetupWindow } = await import("./window")
    invoke.mockResolvedValue(landed)
    await expect(finishSetupWindow(false)).resolves.toEqual({ outcome: "handed-over" })
    // Leaving stays free to change its mind: the host records nothing for it,
    // and there is no choice to carry.
    expect(invoke).toHaveBeenCalledWith("finish_setup", {
      completed: false,
      agent: null,
    })
  })

  it("reads back the agent setup chose, and says so when nobody chose one", async () => {
    const { loadChosenAgent } = await import("./window")
    invoke.mockResolvedValue("codex")
    await expect(loadChosenAgent()).resolves.toEqual({
      outcome: "chosen",
      agent: "codex",
    })
    expect(invoke).toHaveBeenCalledWith("chosen_agent")
    invoke.mockResolvedValue(null)
    await expect(loadChosenAgent()).resolves.toEqual({ outcome: "none" })
  })

  it("keeps a host it could not ask apart from a host with nothing to say", async () => {
    // Both leave this conversation on the gateway's own default, which is a
    // worse answer and not a broken panel. They are still different answers: a
    // host that failed once may answer the next time it is asked, and reporting
    // that as "nobody chose" is what let a caller remember it as one.
    const { loadChosenAgent } = await import("./window")
    invoke.mockRejectedValue(new Error("no settings file"))
    await expect(loadChosenAgent()).resolves.toEqual({ outcome: "unavailable" })
  })

  it("says the panel did not come up rather than closing over nothing", async () => {
    const { finishSetupWindow } = await import("./window")
    const cause = new Error("there is no panel to summon")
    invoke.mockRejectedValue(cause)
    await expect(finishSetupWindow(true)).resolves.toEqual({
      outcome: "panel-unavailable",
      cause,
    })
    expect(close).not.toHaveBeenCalled()
  })

  // The defect this distinction exists for: the panel was up, and the surface
  // said "Nessa could not open the panel" over the top of it.
  it("reports a window that would not close as exactly that, panel and all", async () => {
    const { finishSetupWindow } = await import("./window")
    invoke.mockResolvedValue({
      setupClosed: false,
      closeError: "could not close setup: the window server said no",
      recordError: null,
    })
    await expect(finishSetupWindow(true)).resolves.toEqual({
      outcome: "setup-close-failed",
      panelShown: true,
      cause: "could not close setup: the window server said no",
    })
  })

  // Not survivable the way this used to say. The write carries the completion
  // flag and the chosen agent in one update, so losing it loses the choice, and
  // every conversation of the launch then runs on the gateway's default while
  // the screen says the handoff worked.
  it("reports a refused write rather than a handoff that worked", async () => {
    const { finishSetupWindow } = await import("./window")
    invoke.mockResolvedValue({
      // The host leaves the window open for exactly this, so the surface has
      // somewhere to say it and something to offer.
      setupClosed: false,
      closeError: null,
      recordError: "could not record that setup finished: disk full",
    })
    await expect(finishSetupWindow(true)).resolves.toEqual({
      outcome: "setup-not-recorded",
      cause: "could not record that setup finished: disk full",
    })
  })

  it("asks for the write alone when saving again, and ends the handoff on it", async () => {
    const { retrySetupRecord } = await import("./window")
    invoke.mockResolvedValue({ setupClosed: true, closeError: null, recordError: null })
    await expect(retrySetupRecord("codex")).resolves.toEqual({ outcome: "handed-over" })
    // The panel is already up. Asking for the whole handoff again would summon
    // it a second time, re-anchoring a window somebody may have moved to.
    expect(invoke).toHaveBeenCalledWith("retry_setup_record", { agent: "codex" })
  })

  it("leaves the same screen up when saving again is refused again", async () => {
    const { retrySetupRecord } = await import("./window")
    invoke.mockResolvedValue({
      setupClosed: false,
      closeError: null,
      recordError: "could not record that setup finished: disk full",
    })
    await expect(retrySetupRecord()).resolves.toEqual({
      outcome: "setup-not-recorded",
      cause: "could not record that setup finished: disk full",
    })
    // A host that cannot be asked at all leaves the same screen, for the same
    // reason: nothing was written, and pressing it again is still the remedy.
    invoke.mockRejectedValue(new Error("the host went away"))
    await expect(retrySetupRecord()).resolves.toMatchObject({
      outcome: "setup-not-recorded",
    })
  })

  it("has no second window to hand over to outside the desktop host", async () => {
    vi.stubGlobal("window", {})
    vi.resetModules()
    const { finishSetupWindow } = await import("./window")
    await expect(finishSetupWindow(true)).resolves.toEqual({ outcome: "no-native-host" })
    expect(invoke).not.toHaveBeenCalled()
  })
})

describe("saving a file", () => {
  /**
   * A host that keeps what it is sent the way `saving::sessions` does: parts
   * appended under their token, the file there only once finished, nothing
   * left once given up. `refusePart` refuses that part, numbered from 1.
   */
  function fakeHost({
    begin = { state: "open", token: "t1" } as unknown,
    refusePart = 0,
  } = {}) {
    const saved = new Map<string, Uint8Array>()
    const open = new Map<string, Uint8Array[]>()
    const names: string[] = []
    const parts: number[] = []
    const refusal = { reason: "not-written", detail: "read-only volume" }
    invoke.mockImplementation(
      async (
        command: string,
        args: unknown,
        options?: { headers: Record<string, string> },
      ) => {
        if (command === "save_file_begin") {
          names.push((args as { name: string }).name)
          const begun = begin as { state: string; token?: string }
          if (begun.state === "open") open.set(begun.token!, [])
          return begun
        }
        if (command === "save_file_part") {
          const body = args as Uint8Array
          parts.push(body.byteLength)
          const token = options!.headers["x-nessa-save-token"]!
          if (parts.length === refusePart) throw refusal
          open.get(token)!.push(body.slice())
          return null
        }
        const { token } = args as { token: string }
        const chunks = open.get(token)!
        open.delete(token)
        if (command === "save_file_finish") {
          const whole = new Uint8Array(
            chunks.reduce((sum, chunk) => sum + chunk.length, 0),
          )
          let at = 0
          for (const chunk of chunks) {
            whole.set(chunk, at)
            at += chunk.length
          }
          saved.set(token, whole)
        }
        return null
      },
    )
    return { saved, open, names, parts, refusal }
  }

  it("hands the host the bytes in bounded parts, and the file is whole once finished", async () => {
    const host = fakeHost()
    const { saveFile, SAVE_PART_BYTES } = await import("./window")
    const bytes = new Uint8Array(SAVE_PART_BYTES * 2 + 5).map((_, index) => index % 251)

    await expect(saveFile(new Blob([bytes]), "résumé 1/2.pdf")).resolves.toBe("saved")

    expect(host.names).toEqual(["résumé 1/2.pdf"])
    expect(host.parts).toEqual([SAVE_PART_BYTES, SAVE_PART_BYTES, 5])
    // Compared as buffers: element by element, two megabytes take seconds.
    const whole = host.saved.get("t1")
    expect(whole && Buffer.from(whole).equals(Buffer.from(bytes))).toBe(true)
    expect(host.open.size).toBe(0)
  })

  it("says a cancelled dialog is a cancellation, and sends nothing after it", async () => {
    const host = fakeHost({ begin: { state: "cancelled" } })
    const { saveFile } = await import("./window")
    await expect(saveFile(new Blob(["x"]), "x.txt")).resolves.toBe("cancelled")
    expect(host.parts).toEqual([])
    expect(invoke).toHaveBeenCalledOnce()
  })

  it("gives the save up when a part is refused, and rejects with the refusal", async () => {
    const host = fakeHost({ refusePart: 2 })
    const { saveFile, SAVE_PART_BYTES } = await import("./window")
    await expect(
      saveFile(new Blob([new Uint8Array(SAVE_PART_BYTES * 3)]), "x.bin"),
    ).rejects.toBe(host.refusal)
    // Nothing more was sent, nothing was finished, and the save was given up.
    expect(host.parts).toHaveLength(2)
    expect(host.saved.size).toBe(0)
    expect(host.open.size).toBe(0)
    expect(invoke).toHaveBeenLastCalledWith("save_file_abort", { token: "t1" })
  })

  it("sends a name with a lone surrogate, the surrogate replaced", async () => {
    const host = fakeHost()
    const { saveFile } = await import("./window")
    await expect(saveFile(new Blob(["x"]), "a\uD800b\uDC00.txt")).resolves.toBe("saved")
    expect(host.names).toEqual(["a\uFFFDb\uFFFD.txt"])
    // Nothing the host's JSON reader would refuse.
    expect(() => JSON.parse(JSON.stringify(host.names[0]))).not.toThrow()
  })
})

describe("clipboard writes", () => {
  const diagnostic =
    "Error sending (AGENT_NOT_CONFIGURED)\nFull diagnostic: runtime missing."

  it("writes the complete diagnostic through the native clipboard without browser support", async () => {
    vi.stubGlobal("navigator", {})
    writeText.mockResolvedValue(undefined)
    const { writeClipboardText } = await import("./window")
    await expect(writeClipboardText(diagnostic)).resolves.toBeUndefined()
    expect(writeText).toHaveBeenCalledExactlyOnceWith(diagnostic)
  })

  it("propagates native clipboard refusal", async () => {
    const failure = new Error("Clipboard refused")
    writeText.mockRejectedValue(failure)
    const { writeClipboardText } = await import("./window")
    await expect(writeClipboardText(diagnostic)).rejects.toBe(failure)
  })

  it("uses the browser clipboard outside the desktop host", async () => {
    vi.stubGlobal("window", {})
    const browserWrite = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal("navigator", { clipboard: { writeText: browserWrite } })
    const { writeClipboardText } = await import("./window")
    await writeClipboardText(diagnostic)
    expect(browserWrite).toHaveBeenCalledExactlyOnceWith(diagnostic)
    expect(writeText).not.toHaveBeenCalled()
  })

  it("reports an unavailable browser clipboard", async () => {
    vi.stubGlobal("window", {})
    vi.stubGlobal("navigator", {})
    const { writeClipboardText } = await import("./window")
    await expect(writeClipboardText(diagnostic)).rejects.toThrow(
      "Clipboard is unavailable.",
    )
    expect(writeText).not.toHaveBeenCalled()
  })
})

describe("restart", () => {
  it("[LOADFALL-002|test|window-tree-throws-after-mount] loads the page again in a browser", async () => {
    const reload = vi.fn()
    vi.stubGlobal("window", { location: { reload } })
    const { restartNessa } = await import("./window")
    await restartNessa()
    expect(reload).toHaveBeenCalledTimes(1)
    expect(invoke).not.toHaveBeenCalled()
  })

  it("asks the host to restart in the app", async () => {
    const { restartNessa } = await import("./window")
    await restartNessa()
    expect(invoke).toHaveBeenCalledWith("restart_nessa")
  })
})
