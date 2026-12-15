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
  it("spec_provider_014_provider_board pins personal sync and read to one source version", async () => {
    const project = qualifyEntityId("box", gatewayChannel.id)
    const board = {
      sourceVersion: 2,
      more: false,
      issues: [
        {
          issueId: "opaque",
          title: "Task",
          status: "review",
          native: "Reviewed",
          labels: ["urgent"],
        },
      ],
    }
    const issues = {
      readSource: vi.fn(async () => ({
        projectId: "default",
        availableProvider: "configured",
        source: { kind: "provider" },
        sync: { sourceVersion: 2, lastOutcome: "complete" },
      })),
      sync: vi.fn(async () => ({ status: { sourceVersion: 2 } })),
      list: vi.fn(async () => ({ providerBoard: board })),
    }
    const connect = async () => ({ issues }) as unknown as IssueClient
    const port = issueGateway(connect, "box")
    expect(await port.providerBoard!(project, 2, true)).toEqual(board)
    expect(issues.sync).toHaveBeenCalledWith("default", 2)
    expect(issues.list).toHaveBeenCalledWith({
      projectId: "default",
      providerSourceVersion: 2,
    })
    await expect(port.providerBoard!(project, 1, true)).rejects.toThrow()
    expect(issues.list).toHaveBeenCalledTimes(1)
    await expect(port.providerBoard!(project, 1, false)).rejects.toThrow()
    expect(await port.providerBoard!(project, 2, false)).toEqual(board)
    expect(issues.sync).toHaveBeenCalledTimes(2)
    expect(
      issueGateway(connect, "box", { kind: "group", id: "other" }).providerBoard,
    ).toBeUndefined()
    expect(
      issueGateway(connect, "box", { kind: "person", id: "else" }).providerBoard,
    ).toBeUndefined()
  })
})
