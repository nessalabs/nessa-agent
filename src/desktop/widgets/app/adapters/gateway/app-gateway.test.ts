import { answeringClient } from "@nessa/client/testing"
import { expect, it, vi } from "vitest"
import { appGateway } from "./app-gateway"

const conversationId = "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d"
const app = {
  turnId: "execution-1",
  toolId: "call-1",
  instanceId: "6f1d2c3b-4a5e-4f60-8172-839405a6b7c8",
}
const mount = { sessionId: conversationId, mountId: app, server: "weather" }
const applied = ({ requestId }: { requestId: string }) => ({ requestId, applied: true })

it("asks on the connection of the moment, and shows the chat only for what a person reviews", async () => {
  const client = answeringClient({
    "mcpApps.callTool": () => ({ resultJson: '{"content":[]}' }),
    "mcpApps.sendMessage": () => ({ turnId: "turn" }),
    "mcpApps.setModelContext": applied,
    "mcpApps.release": applied,
  })
  const readAppResource = vi.fn(async () => new Uint8Array(1))
  const connected = vi.fn(async () => ({
    ...client.calls,
    files: { readAppResource },
  }))
  const reviewed: string[] = []
  const gateway = appGateway(connected, (id, act) => {
    reviewed.push(id)
    return act()
  })
  expect(connected).not.toHaveBeenCalled()
  await gateway.callMcpAppTool({ ...mount, tool: "get", argumentsJson: "{}" })
  await gateway.sendMcpAppMessage({ ...mount, text: "Plot May" })
  expect(reviewed).toEqual([conversationId, conversationId])
  await gateway.setMcpAppModelContext(mount)
  await gateway.releaseMcpApp(
    { sessionId: conversationId, mountId: app },
    { requestId: "release-1" },
  )
  const page = { ticket: "T".repeat(43), size: 1, sha256: "a".repeat(64) }
  const { signal } = new AbortController()
  await gateway.readAppResource(page, { signal })
  expect(reviewed).toHaveLength(2)
  expect(connected).toHaveBeenCalledTimes(5)
  expect(client.asked.map(({ method }) => method)).toEqual([
    "mcpApps.callTool",
    "mcpApps.sendMessage",
    "mcpApps.setModelContext",
    "mcpApps.release",
  ])
  expect(client.asked.at(-1)?.params).toEqual({
    sessionId: conversationId,
    mountId: app,
    requestId: "release-1",
  })
  expect(readAppResource).toHaveBeenCalledExactlyOnceWith(page, { signal })
})
