import { describe, expect, it, vi } from "vitest"
import type { WorkspaceWindow } from "../generated/product.js"
import { createWorkspaceApi } from "./workspace-api.js"

const windowId = "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6"

const window: WorkspaceWindow = {
  arrangement: "columns",
  sidebar: true,
  sessionList: true,
  showing: "panes",
  panel: { open: false, tabs: [] },
  columns: [
    {
      widthPercent: 100,
      panes: [{ heightPercent: 100, focused: true, item: { kind: "draft" } }],
    },
  ],
}

describe("telling the gateway what the window shows", () => {
  it("publishes a window, and withdraws it with none", async () => {
    const request = vi.fn().mockResolvedValue({ revision: 2, applied: true })
    const api = createWorkspaceApi({ request })
    expect(await api.publish(windowId, 2, window)).toEqual({ revision: 2, applied: true })
    expect(request).toHaveBeenCalledWith("workspace.publish", {
      windowId,
      revision: 2,
      window,
    })
    await api.publish(windowId, 3)
    expect(request).toHaveBeenLastCalledWith("workspace.publish", {
      windowId,
      revision: 3,
    })
  })

  it("refuses an answer that is not the protocol's", async () => {
    for (const answer of [
      null,
      [],
      { revision: -1, applied: true },
      { revision: 1 },
      { revision: 1, applied: true, extra: 1 },
    ]) {
      const api = createWorkspaceApi({ request: vi.fn().mockResolvedValue(answer) })
      await expect(api.publish(windowId, 1, window)).rejects.toThrow(
        "Invalid workspace.publish answer",
      )
    }
  })

  it("reads and arranges a window, naming one only when asked to", async () => {
    const done = { windowId, revision: 4, changed: true }
    const request = vi.fn().mockResolvedValue(done)
    const api = createWorkspaceApi({ request })
    const action = { kind: "sidebar", open: false } as const
    expect(await api.arrange(action)).toEqual(done)
    expect(request).toHaveBeenLastCalledWith("workspace.arrange", { action })
    await api.arrange(action, windowId)
    expect(request).toHaveBeenLastCalledWith("workspace.arrange", { windowId, action })
    await api.closePane(windowId)
    expect(request).toHaveBeenLastCalledWith("workspace.closePane", {
      conversationId: windowId,
    })
    const open = { windows: [{ windowId, revision: 4, window }], complete: true }
    request.mockResolvedValue(open)
    expect(await api.read()).toEqual(open)
    expect(request).toHaveBeenLastCalledWith("workspace.read", {})
  })

  it("answers a command, and refuses an answer that is not the protocol's", async () => {
    const request = vi.fn().mockResolvedValue({ settled: true })
    const api = createWorkspaceApi({ request })
    const answer = { windowId, commandId: 4, outcome: "applied", revision: 9 } as const
    expect(await api.answer(answer)).toEqual({ settled: true })
    expect(request).toHaveBeenCalledWith("workspace.answer", answer)
    for (const bad of [null, {}, { settled: "yes" }, { settled: true, extra: 1 }]) {
      const refusing = createWorkspaceApi({ request: vi.fn().mockResolvedValue(bad) })
      await expect(refusing.answer(answer)).rejects.toThrow(
        "Invalid workspace.answer answer",
      )
    }
  })
})
