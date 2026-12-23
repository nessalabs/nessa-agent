import { NessaRpcError } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import {
  agentRuntimesGateway,
  runtimeProblemOf,
  type AgentRuntimesClient,
} from "./agent-runtimes-gateway"

const refused = (code: string, details?: unknown) =>
  runtimeProblemOf("pin", new NessaRpcError(code, code, details))

describe("RUNUPD-003: a refused runtime command says what the gateway answered", () => {
  it("names each code the gateway refuses with", () => {
    expect(refused("rate_limited", { retryAfterMs: 4200 })).toEqual({
      kind: "rate-limited",
      retryAfterMs: 4200,
    })
    expect(refused("agent_executable_invalid", { reason: "temporary_folder" })).toEqual({
      kind: "invalid",
      reason: "temporary_folder",
    })
    expect(refused("agent_runtime_managed")).toEqual({ kind: "managed" })
    expect(refused("forbidden")).toEqual({ kind: "forbidden" })
    expect(refused("agent_runtime_storage_failed")).toEqual({ kind: "not-saved" })
    expect(refused("agent_runtime_audit_failed")).toEqual({ kind: "not-saved" })
    expect(refused("temporarily_unavailable")).toEqual({ kind: "busy" })
    expect(refused("request_reused")).toEqual({ kind: "busy" })
    expect(refused("invalid_request")).toEqual({ kind: "not-a-path" })
    expect(refused("conversations_not_configured")).toEqual({ kind: "no-agents" })
  })

  it("never says the gateway was unreachable when it answered", () => {
    expect(refused("rate_limited")).toEqual({ kind: "refused" })
    expect(refused("agent_executable_invalid", { reason: "new_reason" })).toEqual({
      kind: "refused",
    })
    expect(refused("something_new")).toEqual({ kind: "refused" })
    expect(
      runtimeProblemOf(
        "recheck",
        new NessaRpcError("invalid_request", "invalid_request"),
      ),
    ).toEqual({ kind: "refused" })
    expect(runtimeProblemOf("pin", new Error("socket closed"))).toEqual({
      kind: "unanswered",
    })
  })
})

describe("AGENT-042: agents.setEnabled through the Agents tab", () => {
  it("sends the shown launch's digest, or none to turn off", async () => {
    const setEnabled = vi.fn(async (agent: string, choice: { enabled: boolean }) => ({
      agent,
      enabled: choice.enabled,
      gatewayEpoch: "e",
      snapshotId: 3,
    }))
    const gateway = agentRuntimesGateway({
      connected: async () =>
        ({ agents: { setEnabled } }) as unknown as AgentRuntimesClient,
    })
    expect(await gateway.setEnabled("quokka", "a".repeat(64), "r1")).toEqual({
      ok: true,
      enabled: true,
      gatewayEpoch: "e",
      snapshotId: 3,
    })
    expect(setEnabled).toHaveBeenCalledWith(
      "quokka",
      { enabled: true, launchDigest: "a".repeat(64) },
      "r1",
    )
    await gateway.setEnabled("quokka", undefined, "r2")
    expect(setEnabled).toHaveBeenLastCalledWith("quokka", { enabled: false }, "r2")
  })

  it("names a changed launch", () => {
    expect(
      runtimeProblemOf("enable", new NessaRpcError("launch_changed", "launch_changed")),
    ).toEqual({ kind: "launch-changed" })
    expect(
      runtimeProblemOf(
        "enable",
        new NessaRpcError("not_a_catalog_agent", "not_a_catalog_agent"),
      ),
    ).toEqual({ kind: "refused" })
  })
})
