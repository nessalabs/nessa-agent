import { NessaRpcError } from "@nessa/client/internal"
import { answeringClient, losing, refusing } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { agentRuntimesGateway, runtimeProblemOf } from "./agent-runtimes-gateway"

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
    expect(refused("not_allowed")).toEqual({ kind: "not_allowed" })
    expect(refused("agent_runtime_storage_failed")).toEqual({ kind: "not-saved" })
    expect(refused("agent_runtime_audit_failed")).toEqual({ kind: "not-saved" })
    expect(refused("busy")).toEqual({ kind: "busy" })
    expect(refused("request_reused")).toEqual({ kind: "busy" })
    expect(refused("invalid_request")).toEqual({ kind: "not-a-path" })
    expect(refused("not_supported")).toEqual({ kind: "no-agents" })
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
    const { calls, asked } = answeringClient({
      "agents.setEnabled": ({ agent, enabled }) => ({
        agent,
        enabled,
        gatewayEpoch: "0".repeat(32),
        snapshotId: 3,
      }),
    })
    const gateway = agentRuntimesGateway({ connected: async () => calls })
    expect(await gateway.setEnabled("quokka", "a".repeat(64), "r1")).toEqual({
      ok: true,
      enabled: true,
      gatewayEpoch: "0".repeat(32),
      snapshotId: 3,
    })
    await gateway.setEnabled("quokka", undefined, "r2")
    expect(asked.map(({ params }) => params)).toEqual([
      { agent: "quokka", enabled: true, ifLaunchDigest: "a".repeat(64), requestId: "r1" },
      { agent: "quokka", enabled: false, requestId: "r2" },
    ])
  })

  it("reads a refusal's details through the calls, and a lost answer as unanswered", async () => {
    const { calls } = answeringClient({
      "agents.setExecutablePath": () => {
        throw refusing("agent_executable_invalid", {
          details: { reason: "temporary_folder" },
        })
      },
      "agents.checkRuntimes": () => {
        throw losing()
      },
    })
    const gateway = agentRuntimesGateway({ connected: async () => calls })
    expect(await gateway.setPath("claude", "/tmp/claude", "r1")).toEqual({
      ok: false,
      problem: { kind: "invalid", reason: "temporary_folder" },
    })
    expect(await gateway.recheck(undefined, "r2")).toEqual({
      ok: false,
      problem: { kind: "unanswered" },
    })
  })

  it("RUNUPD-026: asks for one agent's update or every agent's, and names a failed one", async () => {
    const answer = {
      gatewayEpoch: "0".repeat(32),
      generations: [{ agent: "kiro", generation: 3 }],
    }
    const { calls, asked } = answeringClient({ "agents.updateRuntimes": () => answer })
    const gateway = agentRuntimesGateway({ connected: async () => calls })
    expect(await gateway.update("kiro", "r1")).toEqual({ ok: true, ...answer })
    await gateway.update(undefined, "r2")
    expect(asked.map(({ params }) => params)).toEqual([
      { agent: "kiro", requestId: "r1" },
      { requestId: "r2" },
    ])
    for (const code of ["agent_runtime_audit_failed", "request_reused", "busy"])
      expect(runtimeProblemOf("update", new NessaRpcError(code, code))).toEqual({
        kind: "not-updated",
      })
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
