import { describe, expect, it, vi } from "vitest"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import { gatewayChannel } from "../../../workspace/adapters/gateway/gateway-views"
import { gatewayProjectId, issueGateway, type IssueClient } from "./issue-gateway"

describe("the issue port on a gateway client", () => {
  it("names the default Conversations channel default, on any gateway", () => {
    expect(gatewayProjectId(gatewayChannel.id)).toBe("default")
    expect(gatewayProjectId(qualifyEntityId("box", gatewayChannel.id))).toBe("default")
    expect(gatewayProjectId("ch_abcdefghij")).toBe("ch_abcdefghij")
    expect(gatewayProjectId(qualifyEntityId("box", "ch_abcdefghij"))).toBe(
      "ch_abcdefghij",
    )
  })

  it("sends the gateway's project id on every project method", async () => {
    const subscribe = vi.fn(async (_project: string) => ({}))
    const issues = {
      create: vi.fn(async () => ({})),
      readSource: vi.fn(async () => ({})),
      setSource: vi.fn(async () => ({})),
      sync: vi.fn(async () => ({})),
    }
    const client = {
      issues,
      subscriptions: { issues: subscribe },
    } as unknown as IssueClient
    const port = issueGateway(async () => client, "local")
    const project = gatewayChannel.id
    await port.follow(project, { changes: () => undefined, ended: () => undefined }, {})
    await port.create({ project, title: "T" })
    await port.readSource(project)
    await port.setSource({ project, source: { kind: "nessa" } })
    await port.sync(project)
    expect(subscribe.mock.calls[0]?.[0]).toBe("default")
    expect(issues.create).toHaveBeenCalledWith({ projectId: "default", title: "T" })
    expect(issues.readSource).toHaveBeenCalledWith("default")
    expect(issues.setSource).toHaveBeenCalledWith({
      projectId: "default",
      source: { kind: "nessa" },
    })
    expect(issues.sync).toHaveBeenCalledWith("default")
  })
})
