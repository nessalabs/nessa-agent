import { mcpAppDeadlines, type McpAppsApi } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import type { AppAddress } from "../../application/ports"
import { lazyServerPorts } from "./lazy-server-ports"

const address: AppAddress = {
  sessionId: "session",
  server: "tools",
  app: { executionId: "execution", toolId: "tool", instanceId: "mount" },
}

function ports(api: Partial<McpAppsApi>) {
  return lazyServerPorts(api as McpAppsApi, { after: () => () => {} }, () => "request")
}

describe("lazyServerPorts", () => {
  it("sends each request once its code has loaded", async () => {
    const callTool = vi.fn(async () => ({ resultJson: '{"done":true}' }))
    const releaseApp = vi.fn(async () => {})
    const { server } = ports({ callTool, releaseApp } as unknown as Partial<McpAppsApi>)
    expect(await server.callTool(address, "get", { a: 1 })).toEqual({
      kind: "ok",
      result: { done: true },
    })
    await server.release(address)
    expect(callTool).toHaveBeenCalledWith(
      "session",
      address.app,
      "tools",
      "get",
      '{"a":1}',
    )
    expect(releaseApp).toHaveBeenCalledWith("session", address.app, {
      requestId: "request",
    })
  })

  it("keeps a mount's context updates in the order they were asked", async () => {
    const sent: string[] = []
    const updateModelContext = async (
      _session: string,
      _app: unknown,
      _server: string,
      update: { text?: string },
    ) => {
      sent.push(update.text ?? "")
    }
    const { conversation } = ports({
      updateModelContext,
    } as unknown as Partial<McpAppsApi>)
    const { signal } = new AbortController()
    const update = (text: string) =>
      conversation.updateModelContext(
        address,
        { content: [{ type: "text", text }] },
        signal,
      )
    await Promise.all([update("first"), update("second"), update("third")])
    expect(sent).toEqual(["first", "second", "third"])
  })

  it("waits as long as the ports it loads", async () => {
    const { server, conversation } = ports({})
    const loaded = await import("./server-ports")
    const api = {} as McpAppsApi
    expect(server.callWithin).toBe(
      loaded.gatewayAppServer(
        api,
        () => () => {},
        () => "",
      ).callWithin,
    )
    expect(conversation.within).toBe(loaded.gatewayAppConversation(api).within)
    expect(server.callWithin).toBe(mcpAppDeadlines.callToolMs)
  })
})
