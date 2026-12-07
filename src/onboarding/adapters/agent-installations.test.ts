import { expect, it, vi } from "vitest"
import { NessaRpcError, type AgentsApi } from "@nessa/client"
import { gatewayAgentInstallations } from "./agent-installations"

it.each([
  ["agent_download_failed", "download"],
  ["agent_download_refused", "refused"],
  ["agent_install_storage_failed", "storage"],
  ["agent_install_verification_failed", "verification"],
  ["agent_install_busy", "busy"],
  ["agent_install_unsupported", "unavailable"],
  ["agent_install_not_confirmed", "not-confirmed"],
])("maps %s from its typed code", async (code, reason) => {
  const api: AgentsApi = {
    describe: vi.fn(),
    list: vi.fn(),
    installOptions: vi.fn(),
    install: vi.fn().mockRejectedValue(new NessaRpcError(code, "same diagnostic")),
    setNativeHooks: vi.fn(),
    setLaunchSource: vi.fn(),
    applyLaunchSources: vi.fn(),
  }
  const source = gatewayAgentInstallations(
    () => api,
    () => "request",
    () => () => {},
  )
  expect(await source.install("claude")).toEqual({ status: "failed", reason })
  expect(api.install).toHaveBeenCalledWith("claude", "request")
})

it("does not mistake a transport failure or another agent's answer for confirmed installation", async () => {
  const api: AgentsApi = {
    describe: vi.fn(),
    list: vi.fn(),
    installOptions: vi.fn(),
    install: vi.fn().mockRejectedValue(new Error("lost connection")),
    setNativeHooks: vi.fn(),
    setLaunchSource: vi.fn(),
    applyLaunchSources: vi.fn(),
  }
  const source = gatewayAgentInstallations(
    () => api,
    () => "request",
    () => () => {},
  )
  expect(await source.install("claude")).toEqual({
    status: "failed",
    reason: "not-confirmed",
  })
  vi.mocked(api.install).mockResolvedValue({
    agent: "codex",
    version: "test",
    downloaded: true,
    cleanupPending: false,
  })
  expect(await source.install("claude")).toEqual({
    status: "failed",
    reason: "not-confirmed",
  })
})

it("waits for the composed gateway before making the captured installation request", async () => {
  const api: AgentsApi = {
    describe: vi.fn(),
    list: vi.fn(),
    installOptions: vi.fn(),
    setNativeHooks: vi.fn(),
    setLaunchSource: vi.fn(),
    applyLaunchSources: vi.fn(),
    install: vi.fn().mockResolvedValue({
      agent: "claude",
      version: "pinned",
      downloaded: true,
      cleanupPending: false,
    }),
  }
  let connect!: (api: AgentsApi) => void
  const connected = new Promise<AgentsApi>((resolve) => {
    connect = resolve
  })
  const source = gatewayAgentInstallations(
    () => connected,
    () => "captured-request",
    () => () => {},
  )
  const installing = source.install("claude")
  expect(api.install).not.toHaveBeenCalled()
  connect(api)
  expect(await installing).toEqual({ status: "installed", cleanupPending: false })
  expect(api.install).toHaveBeenCalledExactlyOnceWith("claude", "captured-request")
})

it("reports a session that could not connect as unavailable, since nothing was sent", async () => {
  for (const agents of [
    () => {
      throw new Error("no session")
    },
    () => Promise.reject(new Error("no session")),
  ]) {
    const source = gatewayAgentInstallations(
      agents,
      () => "request",
      () => () => {},
    )
    expect(await source.install("claude")).toEqual({
      status: "failed",
      reason: "unavailable",
    })
  }
})
