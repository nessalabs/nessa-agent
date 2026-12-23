import { readFileSync } from "node:fs"
import { describe, expect, it, vi } from "vitest"

import { NessaMcpServersError } from "../application/mcp-servers-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { RequestDeadline } from "../ports/session-port.js"
import {
  McpServersErrorCode,
  mcpServerInspect,
  productMethodGrants,
} from "../generated/product.js"
import { productTimeLimits } from "../generated/product-method-rules.js"
import { carriesMcpServersGrant, createMcpServersApi } from "./mcp-servers-api.js"

const entry = {
  kind: "stdio",
  name: "charts",
  command: "/usr/bin/node",
  args: ["server.mjs"],
  envNames: ["TOKEN"],
  enabled: true,
  managed: false,
}
const managed = { ...entry, name: "nessa", envNames: [], managed: true }
const csp = {
  connectDomains: [],
  resourceDomains: [],
  frameDomains: [],
  baseUriDomains: [],
}
const permissions = {
  camera: false,
  microphone: false,
  geolocation: false,
  clipboardWrite: false,
}

function session(answer: (method: string, params: unknown) => unknown) {
  const calls: { method: string; params: unknown; deadline?: RequestDeadline }[] = []
  const request = vi.fn(
    async (method: string, params: unknown, deadline?: RequestDeadline) => {
      calls.push({ method, params, ...(deadline ? { deadline } : {}) })
      return answer(method, params)
    },
  )
  return { api: createMcpServersApi({ request }), calls }
}

const refusing = (code: string, details?: unknown) =>
  session(() => {
    throw new NessaRpcError(code, "refused", details)
  })

async function failure(run: Promise<unknown>): Promise<NessaMcpServersError> {
  const error = await run.then(
    () => undefined,
    (error: unknown) => error,
  )
  expect(error).toBeInstanceOf(NessaMcpServersError)
  return error as NessaMcpServersError
}

describe("client.mcpServers answers", () => {
  it("lists the servers in the gateway's order", async () => {
    const { api, calls } = session(() => ({
      complete: true,
      revision: "r1",
      servers: [entry, managed],
    }))
    const listed = await api.list()
    expect(calls).toEqual([{ method: "mcpServers.list", params: {} }])
    expect(listed.complete).toBe(true)
    expect(listed.revision).toBe("r1")
    expect(listed.servers.map((each) => each.name)).toEqual(["charts", "nessa"])
  })

  it("lists a server stored by hand with empty strings, as the schema allows", async () => {
    // Held to the schema's shape only: an entry the gateway would refuse to
    // save is still listed, so the window can show it and remove it.
    const byHand = { ...entry, name: "", command: "", args: [""] }
    const { api } = session(() => ({
      complete: true,
      revision: "",
      servers: [byHand, managed],
    }))
    const listed = await api.list()
    expect(listed.revision).toBe("")
    expect(listed.servers[0]).toEqual(byHand)
    const tool = session(() => ({
      complete: true,
      tools: [{ name: "", ui: { uri: "ui://c", csp, permissions } }],
    }))
    await expect(tool.api.inspect("charts")).resolves.toMatchObject({
      tools: [{ name: "", ui: { uri: "ui://c" } }],
    })
    const write = session(() => ({ revision: "", live: true }))
    await expect(write.api.remove({ revision: "r1", name: "" })).resolves.toEqual({
      revision: "",
      live: true,
    })
  })

  it("refuses an entry that is not the schema's shape", async () => {
    const { api } = session(() => ({
      complete: true,
      revision: "r1",
      servers: [{ ...entry, name: 7 }],
    }))
    await expect(api.list()).rejects.toThrow()
  })

  it("sends a save and a remove as given, and answers the new revision", async () => {
    const answers = [
      { revision: "r2", live: true },
      { revision: "r2", live: false },
    ]
    const { api, calls } = session(() => answers.shift())
    const save = {
      revision: "r1",
      previousName: "old",
      server: { ...entry, env: [{ name: "TOKEN", value: null }] },
    }
    delete (save.server as Partial<typeof entry>).envNames
    delete (save.server as Partial<typeof entry>).managed
    await expect(api.save(save as never)).resolves.toEqual({ revision: "r2", live: true })
    // A remove that leaves a hand-edited list past a bound answers live false.
    await expect(api.remove({ revision: "r2", name: "charts" })).resolves.toEqual({
      revision: "r2",
      live: false,
    })
    expect(calls.map((each) => [each.method, each.params])).toEqual([
      ["mcpServers.save", save],
      ["mcpServers.remove", { revision: "r2", name: "charts" }],
    ])
  })

  it("waits the published inspection deadline, and reads a cut inspection", async () => {
    const { api, calls } = session(() => ({
      complete: false,
      cut: "ui",
      tools: [
        {
          name: "show_chart",
          readOnlyHint: true,
          ui: { uri: "ui://c", csp, permissions },
        },
        { name: "drop", destructiveHint: true },
      ],
    }))
    const inspected = await api.inspect("charts")
    expect(calls).toEqual([
      {
        method: "mcpServers.inspect",
        params: { name: "charts" },
        deadline: {
          atLeastMs: mcpServerInspect.requestDeadlineMs + productTimeLimits.travelMs,
        },
      },
    ])
    expect(inspected.cut).toBe("ui")
    expect(inspected.tools[0].ui?.uri).toBe("ui://c")
    expect(inspected.tools[1]).toEqual({ name: "drop", destructiveHint: true })
  })

  it("reads an inspection the gateway cut because it began to stop", async () => {
    const { api } = session(() => ({ complete: false, cut: "stopping", tools: [] }))
    expect(await api.inspect("charts")).toEqual({
      complete: false,
      cut: "stopping",
      tools: [],
    })
  })

  it.each([
    [
      "a list with unknown fields",
      "list",
      { complete: true, revision: "r", servers: [], extra: 1 },
    ],
    [
      "an entry of another kind",
      "list",
      { complete: true, revision: "r", servers: [{ ...entry, kind: "http" }] },
    ],
    [
      "an entry without its managed flag",
      "list",
      { complete: true, revision: "r", servers: [{ ...entry, managed: undefined }] },
    ],
    ["a write without a revision", "remove", { live: true }],
    ["a write without live", "remove", { revision: "r" }],
    ["a write whose live is not a boolean", "remove", { revision: "r", live: "yes" }],
    ["a write with unknown fields", "remove", { revision: "r", live: true, extra: 1 }],
    ["an incomplete inspection without a cut", "inspect", { complete: false, tools: [] }],
    [
      "a complete inspection with a cut",
      "inspect",
      { complete: true, cut: "ui", tools: [] },
    ],
    [
      "an app URI that is empty",
      "inspect",
      { complete: true, tools: [{ name: "t", ui: { uri: "", csp, permissions } }] },
    ],
    [
      "an app URI past 2048 UTF-8 bytes",
      "inspect",
      {
        complete: true,
        // 683 three-byte characters are 2049 bytes in 683 code units.
        tools: [{ name: "t", ui: { uri: "€".repeat(683), csp, permissions } }],
      },
    ],
    [
      "a hint that is not a boolean",
      "inspect",
      { complete: true, tools: [{ name: "t", readOnlyHint: "yes" }] },
    ],
  ])("refuses %s as no answer", async (_, method, answer) => {
    const { api } = session(() => answer)
    const run =
      method === "list"
        ? api.list()
        : method === "remove"
          ? api.remove({ revision: "r", name: "n" })
          : api.inspect("n")
    const error = await failure(run)
    expect(error.refusal).toBeUndefined()
    expect(error.forbidden).toBe(false)
  })
})

describe("NessaMcpServersError narrows the refusal", () => {
  it("types the invalid details by problem and name", async () => {
    const { api } = refusing("mcp_servers_invalid", { problem: "command" })
    const error = await failure(api.list())
    expect(error.method).toBe("mcpServers.list")
    expect(error.refusal).toEqual({
      code: "mcp_servers_invalid",
      details: { problem: "command" },
    })
    expect(error.code).toBe("mcp_servers_invalid")
  })

  it("types the invalid details' server and variable", async () => {
    const { api } = refusing("mcp_servers_invalid", {
      problem: "environment_value",
      server: "charts",
      name: "TOKEN",
    })
    expect((await failure(api.list())).refusal).toEqual({
      code: "mcp_servers_invalid",
      details: { problem: "environment_value", server: "charts", name: "TOKEN" },
    })
  })

  it("narrows mcp_servers_stopping, which carries no details", async () => {
    const { api } = refusing("mcp_servers_stopping")
    const error = await failure(api.inspect("n"))
    expect(error.refusal).toEqual({ code: "mcp_servers_stopping" })
    expect(error.code).toBe(McpServersErrorCode.McpServersStopping)
  })

  it("keeps the refusal and drops details that are not its code's shape", async () => {
    const { api } = refusing("mcp_servers_invalid", { problem: "constructor" })
    const error = await failure(api.list())
    expect(error.refusal).toEqual({ code: "mcp_servers_invalid", details: undefined })
  })

  it("types a conflict's revision", async () => {
    const { api } = refusing("mcp_servers_revision_conflict", { revision: "r9" })
    expect((await failure(api.remove({ revision: "r1", name: "n" }))).refusal).toEqual({
      code: "mcp_servers_revision_conflict",
      details: { revision: "r9" },
    })
  })

  it("types an audit refusal's applied and code, never audit_unavailable", async () => {
    const applied = refusing("audit_unavailable", {
      applied: true,
      code: "mcp_servers_busy",
    })
    expect((await failure(applied.api.list())).refusal).toEqual({
      code: "audit_unavailable",
      details: { applied: true, code: "mcp_servers_busy" },
    })
    const looped = refusing("audit_unavailable", {
      applied: false,
      code: "audit_unavailable",
    })
    expect((await failure(looped.api.list())).refusal).toEqual({
      code: "audit_unavailable",
      details: { applied: false },
    })
  })

  it("types a too-large list refusal's revision", async () => {
    const { api } = refusing("mcp_servers_config_too_large", { revision: "r7" })
    expect((await failure(api.list())).refusal).toEqual({
      code: "mcp_servers_config_too_large",
      details: { revision: "r7" },
    })
  })

  it.each([undefined, {}, { revision: 7 }, { revision: "r7", extra: 1 }])(
    "keeps a too-large refusal and drops details %o, which are not its shape",
    async (details) => {
      const { api } = refusing("mcp_servers_config_too_large", details)
      expect((await failure(api.save({} as never))).refusal).toEqual({
        code: "mcp_servers_config_too_large",
        details: undefined,
      })
    },
  )

  it("reads an app URI of exactly 2048 UTF-8 bytes", async () => {
    const uri = `ui://${"€".repeat(681)}` // 5 + 2043 bytes
    const { api } = session(() => ({
      complete: true,
      tools: [{ name: "t", ui: { uri, csp, permissions } }],
    }))
    expect((await api.inspect("n")).tools[0].ui?.uri).toBe(uri)
  })

  it.each([true, false])("types a storage refusal's applied (%s)", async (applied) => {
    const { api } = refusing("mcp_servers_storage_unavailable", { applied })
    expect((await failure(api.save({} as never))).refusal).toEqual({
      code: "mcp_servers_storage_unavailable",
      details: { applied },
    })
  })

  it.each([undefined, {}, { applied: "yes" }, { applied: true, extra: 1 }])(
    "keeps a storage refusal and drops details %o, which are not its shape",
    async (details) => {
      const { api } = refusing("mcp_servers_storage_unavailable", details)
      expect((await failure(api.save({} as never))).refusal).toEqual({
        code: "mcp_servers_storage_unavailable",
        details: undefined,
      })
    },
  )

  it("types a remote error's code and message", async () => {
    const { api } = refusing("mcp_server_remote_error", { code: -32601, message: "no" })
    expect((await failure(api.inspect("n"))).refusal).toEqual({
      code: "mcp_server_remote_error",
      details: { code: -32601, message: "no" },
    })
  })

  it.each(["constructor", "toString", "__proto__", "conversation_not_found", "unknown"])(
    "gives no typed refusal for %s",
    async (code) => {
      const error = await failure(refusing(code).api.list())
      expect(error.refusal).toBeUndefined()
      expect(error.code).toBeUndefined()
      expect(error.forbidden).toBe(false)
    },
  )

  it("says forbidden for the session's refusal of the caller", async () => {
    const error = await failure(refusing("forbidden").api.list())
    expect(error.forbidden).toBe(true)
    expect(error.refusal).toBeUndefined()
  })

  it("keeps a transport failure as its cause", async () => {
    const lost = new Error("socket closed")
    const { api } = session(() => {
      throw lost
    })
    const error = await failure(api.save({} as never))
    expect(error.cause).toBe(lost)
    expect(error.refusal).toBeUndefined()
  })
})

describe("carriesMcpServersGrant", () => {
  const manifest = JSON.parse(
    readFileSync(
      new URL("../../../../protocol/product/manifest.json", import.meta.url),
      "utf8",
    ),
  ) as {
    methods: Record<string, { params: string | null; grant?: string | null }>
  }
  const connected = { gatewayId: "gateway", organizationId: "org" }
  const grantOf = (
    action: string,
    resource: { organizationId: string; id: string } = {
      organizationId: connected.organizationId,
      id: connected.gatewayId,
    },
  ) => ({ action, resource })

  function publishedGrant(): string {
    const declared = Object.fromEntries(
      Object.entries(manifest.methods).map(([method, spec]) => {
        expect(Object.hasOwn(spec, "grant"), method).toBe(true)
        return [method, spec.grant]
      }),
    )
    expect(productMethodGrants).toEqual(declared)
    const mcpServers = Object.entries(declared).filter(([method]) =>
      method.startsWith("mcpServers."),
    )
    const required = mcpServers[0]?.[1]
    if (typeof required !== "string")
      throw new Error("mcpServers methods have no published grant")
    expect(mcpServers.every(([, grant]) => grant === required)).toBe(true)
    return required
  }

  it("follows the manifest, and the window does not keep its own copy", () => {
    const required = publishedGrant()
    const source = readFileSync(new URL("./mcp-servers-api.ts", import.meta.url), "utf8")
    expect(source).not.toContain(`"${required}"`)
    expect(carriesMcpServersGrant({ ...connected, grants: [grantOf(required)] })).toBe(
      true,
    )
    expect(
      carriesMcpServersGrant({
        ...connected,
        grants: [grantOf("conversation.read"), grantOf("sessions.change")],
      }),
    ).toBe(false)
    expect(carriesMcpServersGrant({ ...connected, grants: [] })).toBe(false)
  })

  it("is false when the same action names another resource", () => {
    const required = publishedGrant()
    expect(
      carriesMcpServersGrant({
        ...connected,
        grants: [
          grantOf(required, {
            organizationId: connected.organizationId,
            id: "other-gateway",
          }),
        ],
      }),
    ).toBe(false)
    expect(
      carriesMcpServersGrant({
        ...connected,
        grants: [
          grantOf(required, { organizationId: "other-org", id: connected.gatewayId }),
        ],
      }),
    ).toBe(false)
  })
})
