import { describe, expect, it, vi } from "vitest"
import {
  CallFailed,
  fromBase64,
  NessaConnectionClosedError,
  NessaRpcError,
  Refusal,
  terminalInputLimit,
} from "@nessa/client/internal"
import type { TerminalProtocolMessage } from "../../application/ports"
import type { TerminalEntry } from "../../model/terminal"
import { settle } from "../../testing"
import { deferred, fakeGateway } from "./fake-gateway"
import { terminalGateway, type TerminalClient } from "./terminal-gateway"

const refusedStart = (code: string, applied: "no" | "unknown") =>
  new Refusal("terminals.open", code, applied, { message: code, listed: true })

/** Past every queued send: they wait in line, so a few microtasks are not enough. */
const drained = () => new Promise((resolve) => setTimeout(resolve, 30))

function setup() {
  const gateway = fakeGateway()
  let next = 0
  const source = terminalGateway({
    connected: async () => gateway.client,
    newId: () => `view-${++next}`,
  })
  return { gateway, source }
}

function reconnect(gateway: ReturnType<typeof fakeGateway>) {
  gateway.setState({
    status: "reconnecting",
    attempt: 1,
    error: new NessaConnectionClosedError(1006, "closed"),
  })
  gateway.setState({ status: "connected" })
}

describe("the gateway's terminals", () => {
  it("are listed, then followed as they change, in the window's channel ids", async () => {
    const { source } = setup()
    const lists: (readonly TerminalEntry[])[] = []
    source.follow((list) => lists.push(list))
    await settle()
    expect(lists.at(-1)).toEqual([])
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    await settle()
    expect(lists.at(-1)?.map((terminal) => terminal.id)).toEqual([opened.id])
    expect(opened.channelId).toBe("gateway-conversations")
    await source.close(opened.id)
    await settle()
    expect(lists.at(-1)).toEqual([])
  })

  it("keep a newer list that arrives before the answer to an older question", async () => {
    const { gateway, source } = setup()
    const { window } = gateway.client
    const answer = deferred<Awaited<ReturnType<typeof window.listTerminals>>>()
    const older = await window.listTerminals()
    vi.spyOn(window, "listTerminals").mockReturnValue(answer.promise)
    const lists: (readonly TerminalEntry[])[] = []
    source.follow((list) => lists.push(list))
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    await settle()
    answer.resolve(older)
    await settle()
    expect(older.items).toEqual([])
    expect(lists.at(-1)?.map((terminal) => terminal.id)).toEqual([opened.id])
  })

  it("show a view only once it is measured, and route its output to it alone", async () => {
    const { source } = setup()
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    const first = source.view(opened.id)
    const second = source.view(opened.id)
    const seen: TerminalProtocolMessage[] = []
    const other: TerminalProtocolMessage[] = []
    first.subscribe((message) => seen.push(message))
    second.subscribe((message) => other.push(message))
    await settle()
    expect(seen).toEqual([])
    first.fit({ cols: 40, rows: 5 })
    await drained()
    expect(seen.map((message) => message.type)).toEqual(["ready", "frame"])
    expect(other).toEqual([])
    first.input(new TextEncoder().encode("ls\r"))
    await drained()
    const rows = (seen.at(-1)?.rows ?? []) as { cells: [string][] }[]
    expect(rows.map((row) => row.cells.map(([text]) => text).join(""))).toContain(
      "ran: ls",
    )
    first.release()
    second.release()
  })

  it("send keys in the order they were typed, though the gateway answers out of order", async () => {
    const gateway = fakeGateway()
    const arrived: string[] = []
    // Like the gateway, each input lands when its own request runs: an
    // earlier one can take longer than a later one.
    let delay = 8
    vi.spyOn(gateway.client.window, "writeTerminal").mockImplementation(
      ({ data }) =>
        new Promise((resolve) =>
          setTimeout(
            () => {
              arrived.push(new TextDecoder().decode(fromBase64(data)))
              resolve({})
            },
            Math.max(0, delay--),
          ),
        ),
    )
    const source = terminalGateway({
      connected: async () => gateway.client,
      newId: () => "view-1",
    })
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    const view = source.view(opened.id)
    for (const key of "echo s1\r") {
      view.input(new TextEncoder().encode(key))
      await new Promise((resolve) => setTimeout(resolve, 1))
    }
    await new Promise((resolve) => setTimeout(resolve, 60))
    expect(arrived.join("")).toBe("echo s1\r")
    // Keys typed while one was on its way went together.
    expect(arrived.length).toBeLessThan(8)
    view.release()
  })

  it("attach every view again when the connection comes back", async () => {
    const { gateway, source } = setup()
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    const view = source.view(opened.id)
    const seen: TerminalProtocolMessage[] = []
    view.subscribe((message) => seen.push(message))
    view.fit({ cols: 40, rows: 5 })
    await settle()
    const before = seen.length
    reconnect(gateway)
    await settle()
    expect(seen.length).toBeGreaterThan(before)
    expect(seen.at(-2)?.type).toBe("ready")
    view.release()
  })

  it("[TERM-005|test|offline-keys] drops keys typed offline, also behind a scroll that was still waiting", async () => {
    const { gateway, source } = setup()
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    const calls = gateway.client.window
    let online = true
    const arrived: string[] = []
    vi.spyOn(calls, "getTerminalHistory").mockImplementation(
      (_params, options) =>
        new Promise((resolve, reject) => {
          back.promise.then(() => resolve({}))
          options?.signal?.addEventListener("abort", () => reject(new Error("aborted")))
        }),
    )
    const back = deferred<void>()
    vi.spyOn(calls, "writeTerminal").mockImplementation(async ({ data }) => {
      if (!online) throw new NessaConnectionClosedError(1006, "closed")
      arrived.push(new TextDecoder().decode(fromBase64(data)))
      return {}
    })
    const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
    const view = source.view(opened.id)
    view.fit({ cols: 40, rows: 5 })
    await drained()
    view.history(0, 20)
    await drained()

    online = false
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, "closed"),
    })
    view.input(new TextEncoder().encode("rm -r build\r"))
    await drained()
    online = true
    gateway.setState({ status: "connected" })
    back.resolve()
    await drained()
    expect(arrived).toEqual([])

    view.input(new TextEncoder().encode("ls\r"))
    await drained()
    expect(arrived).toEqual(["ls\r"])
    view.release()
    warned.mockRestore()
  })

  it("restores focus only to the last focused view after reconnect", async () => {
    const { gateway, source } = setup()
    const focus = vi.spyOn(gateway.client.window, "focusTerminal")
    const opened = await source.open({ kind: "shell" }, "r1", { cols: 80, rows: 24 })
    const first = source.view(opened.id)
    const second = source.view(opened.id)
    second.focus({ cols: 60, rows: 20 })
    first.focus({ cols: 80, rows: 24 })
    await drained()
    focus.mockClear()

    reconnect(gateway)
    await settle()
    expect(focus).toHaveBeenCalledExactlyOnceWith({
      terminalId: opened.id,
      viewId: "view-1",
      cols: 80,
      rows: 24,
    })
    first.release()
    second.release()
  })

  it("TERM-006: drops a key typed while the gateway cannot be reached, and sends the keys typed once it is back", async () => {
    const before = fakeGateway()
    const after = fakeGateway()
    const connected = vi
      .fn<() => Promise<TerminalClient>>()
      .mockResolvedValueOnce(before.client)
      .mockRejectedValueOnce(new Error("unavailable"))
      .mockResolvedValue(after.client)
    const input = vi.spyOn(after.client.window, "writeTerminal").mockResolvedValue({})
    const source = terminalGateway({ connected, newId: () => "view-1" })
    const type = async (text: string) => {
      source.input("t1", new TextEncoder().encode(text))
      await drained()
    }
    vi.spyOn(before.client.window, "writeTerminal").mockResolvedValue({})
    await type("a")
    await type("x")
    await type("l")
    await type("s")
    expect(
      input.mock.calls.map(([{ data }]) => new TextDecoder().decode(fromBase64(data))),
    ).toEqual(["l", "s"])
  })

  it("attaches a first fit once when that fit also needs to bind the client", async () => {
    const { gateway, source } = setup()
    const fit = { cols: 80, rows: 24 }
    const { terminal } = await gateway.client.window.openTerminal(fit, {
      requestId: "r1",
    })
    const attach = vi.spyOn(gateway.client.window, "attachTerminal")
    const view = source.view(terminal.terminalId)
    view.fit(fit)
    await settle(20)
    expect(attach).toHaveBeenCalledExactlyOnceWith({
      terminalId: terminal.terminalId,
      viewId: "view-1",
      ...fit,
    })
    view.release()
  })

  it("attaches using the saved fit when the workspace adopts a client after a refused first fit", async () => {
    const gateway = fakeGateway()
    const fit = { cols: 80, rows: 24 }
    const { terminal } = await gateway.client.window.openTerminal(fit, {
      requestId: "r1",
    })
    const attach = vi.spyOn(gateway.client.window, "attachTerminal")
    const initial = deferred<TerminalClient>()
    const connected = vi
      .fn()
      .mockReturnValueOnce(initial.promise)
      .mockResolvedValue(gateway.client)
    const followClient = vi
      .fn<(adopt: (client: TerminalClient) => void) => () => void>()
      .mockReturnValue(() => {})
    const source = terminalGateway({ connected, followClient, newId: () => "view-1" })
    const view = source.view(terminal.terminalId)
    const output: string[] = []
    view.subscribe((message) => output.push(message.type))
    view.fit(fit)
    await settle()
    expect(connected).toHaveBeenCalledTimes(1)
    initial.reject(new Error("unavailable"))
    await settle(20)
    expect(attach).not.toHaveBeenCalled()

    followClient.mock.calls[0][0](gateway.client)
    await settle(20)
    expect(connected).toHaveBeenCalledTimes(1)
    expect(attach).toHaveBeenCalledExactlyOnceWith({
      terminalId: terminal.terminalId,
      viewId: "view-1",
      ...fit,
    })
    expect(output).toEqual(["ready", "frame"])
    view.release()
  })

  it.each(["fit", "release"] as const)(
    "orders a pane's %s behind a delayed restoration attach",
    async (action) => {
      const { gateway, source } = setup()
      const initial = { cols: 80, rows: 24 }
      const latest = { cols: 100, rows: 30 }
      const opened = await source.open({ kind: "shell" }, "r1", initial)
      const view = source.view(opened.id)
      const focus = vi.spyOn(gateway.client.window, "focusTerminal")
      view.focus(initial)
      await vi.waitFor(() => expect(focus).toHaveBeenCalledTimes(1))
      focus.mockClear()
      const started = deferred<void>()
      const acknowledge = deferred<void>()
      const restoreAttach = gateway.client.window.attachTerminal
      vi.spyOn(gateway.client.window, "attachTerminal").mockImplementationOnce(
        async (params) => {
          started.resolve()
          await acknowledge.promise
          return restoreAttach(params)
        },
      )
      const fit = vi.spyOn(gateway.client.window, "fitTerminal")
      const detach = vi.spyOn(gateway.client.window, "detachTerminal")
      reconnect(gateway)
      await started.promise
      if (action === "fit") view.fit(latest)
      else view.release()
      await settle(20)
      expect(fit).not.toHaveBeenCalled()
      expect(detach).not.toHaveBeenCalled()

      acknowledge.resolve()
      await settle(20)
      if (action === "fit") {
        expect(focus).toHaveBeenCalledExactlyOnceWith({
          terminalId: opened.id,
          viewId: "view-1",
          ...latest,
        })
        expect(fit).toHaveBeenCalledTimes(1)
        view.release()
      } else {
        expect(detach).toHaveBeenCalledExactlyOnceWith({
          terminalId: opened.id,
          viewId: "view-1",
        })
        expect(focus).not.toHaveBeenCalled()
      }
    },
  )

  it("say why a terminal did not open", async () => {
    const cases: readonly [string, string][] = [
      ["unavailable", "unavailable"],
      ["terminal_limit_reached", "limit"],
      ["terminal_folder_missing", "folder-missing"],
      ["terminal_start_failed", "start-failed"],
      ["project_not_found", "not-found"],
      ["session_not_found", "not-found"],
      ["unknown_error_code", "unavailable"],
      ["toString", "unavailable"],
      ["constructor", "unavailable"],
      ["__proto__", "unavailable"],
    ]
    for (const [code, reason] of cases) {
      const { gateway, source } = setup()
      vi.spyOn(gateway.client.window, "openTerminal").mockRejectedValue(
        refusedStart(code, "no"),
      )
      await expect(
        source.open({ kind: "shell" }, "r", { cols: 1, rows: 1 }),
      ).rejects.toMatchObject({ reason })
    }
    for (const [unsure, reason] of [
      [refusedStart("terminal_start_failed", "unknown"), "start-unsure"],
      [new CallFailed("terminals.open", "lost", "unknown"), "start-unsure"],
      [new CallFailed("terminals.open", "not_connected", "no"), "unavailable"],
    ] as const) {
      const { gateway, source } = setup()
      vi.spyOn(gateway.client.window, "openTerminal").mockRejectedValue(unsure)
      await expect(
        source.open({ kind: "shell" }, "r", { cols: 1, rows: 1 }),
      ).rejects.toMatchObject({ reason })
    }
    const { gateway, source } = setup()
    vi.spyOn(gateway.client.window, "openTerminal").mockRejectedValue(
      new Error("transport reset"),
    )
    await expect(
      source.open({ kind: "shell" }, "r", { cols: 1, rows: 1 }),
    ).rejects.toMatchObject({ reason: "unavailable" })
  })

  it("reports an empty list without warning when the gateway has no terminals", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      for (const code of ["unavailable", "method_not_found"]) {
        const { gateway, source } = setup()
        vi.spyOn(gateway.client.window, "listTerminals").mockRejectedValue(
          new NessaRpcError(code, code),
        )
        const lists: (readonly TerminalEntry[])[] = []
        const stop = source.follow((list) => lists.push(list))
        await settle()
        expect(lists.at(-1)).toEqual([])
        stop()
      }
      expect(warn).not.toHaveBeenCalled()
    } finally {
      warn.mockRestore()
    }
  })

  it("sends a large paste in pieces the gateway takes, in order, and an empty one once", async () => {
    const { gateway, source } = setup()
    const { terminal } = await gateway.client.window.openTerminal(
      { cols: 80, rows: 24 },
      { requestId: "r1" },
    )
    const write = vi.spyOn(gateway.client.window, "writeTerminal")
    const pasted = new Uint8Array(terminalInputLimit * 2 + 1).map((_, at) => at % 251)
    source.input(terminal.terminalId, pasted)
    await drained()
    const pieces = write.mock.calls.map(([{ data }]) => fromBase64(data))
    expect(pieces.map((piece) => piece.length)).toEqual([
      terminalInputLimit,
      terminalInputLimit,
      1,
    ])
    expect(pieces.flatMap((piece) => [...piece])).toEqual([...pasted])
    write.mockClear()
    source.input(terminal.terminalId, new Uint8Array())
    await drained()
    expect(write).toHaveBeenCalledTimes(1)
  })
})
