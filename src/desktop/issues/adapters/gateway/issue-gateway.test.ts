import {
  issueRefusal,
  refusalCode,
  type Issue,
  type IssueSourceResult,
  type ProviderBoard,
} from "@nessa/client/internal"
import { answeringClient, refusing } from "@nessa/client/testing"
import { describe, expect, it, vi } from "vitest"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import { gatewayChannel } from "../../../workspace/adapters/gateway/gateway-views"
import { everyProject } from "../../model/feed-key"
import { gatewayProjectId, issueGateway, type IssueClient } from "./issue-gateway"

const issue: Issue = {
  issueId: `iss_${"1".repeat(32)}`,
  number: 1,
  projectId: "default",
  title: "T",
  description: "",
  status: "todo",
  priority: "none",
  labels: [],
  external: [],
  createdBy: { kind: "person", id: "owner" },
  createdAtMs: 1,
  updatedAtMs: 1,
  revision: 1,
  changeSeq: 1,
  helpers: [],
  childCount: 0,
  doneChildren: 0,
  entryCount: 0,
  lastEntryAtMs: 1,
}

const source: IssueSourceResult = {
  projectId: "default",
  source: { kind: "nessa", state: "armed" },
  sync: { state: "off", sourceRevision: 1 },
}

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
    const follow = vi.fn(async function* () {})
    const { calls, asked } = answeringClient({
      "issues.listChildren": () => ({ items: [], complete: true }),
      "issues.create": () => ({ issue }),
      "issues.setSource": () => source,
      "issues.syncSource": () => ({ status: source.sync }),
    })
    const client = {
      ...calls,
      issues: { ...calls.issues, follow },
    } as unknown as IssueClient
    const port = issueGateway(async () => client, "local")
    const project = gatewayChannel.id
    const { signal } = new AbortController()
    for await (const _ of port.follow(project, { closedSince: 5, signal }));
    for await (const _ of port.follow(everyProject("local"), { closedSince: 5 }));
    await port.children(issue.issueId, 3)
    expect(await port.create({ project, title: "T" })).toEqual(issue)
    await port.setSource({ project, source: { kind: "nessa" } })
    await port.sync(project)
    expect(follow.mock.calls).toEqual([
      [{ projectId: "default", closedSince: 5 }, { signal }],
      [{ closedSince: 5 }, {}],
    ])
    expect(asked).toEqual([
      {
        method: "issues.listChildren",
        params: { parentIssueId: issue.issueId, after: { number: 3 } },
      },
      {
        method: "issues.create",
        params: { requestId: "request-1", projectId: "default", title: "T" },
      },
      {
        method: "issues.setSource",
        params: { projectId: "default", source: { kind: "nessa" } },
      },
      { method: "issues.syncSource", params: { projectId: "default" } },
    ])
  })

  it("reads a slot's large page in parts, and lets the page go when it can't be read", async () => {
    const page = { uri: "ui://card", html: "<p>Card</p>", inputJson: "{}" }
    const bytes = new TextEncoder().encode(JSON.stringify(page))
    const digest = Array.from(
      new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
      (byte) => byte.toString(16).padStart(2, "0"),
    ).join("")
    let held = bytes
    const pageId = "00000000-0000-4000-8000-000000000001"
    const { calls, asked } = answeringClient({
      "issues.openSlot": () => ({
        issueRevision: 3,
        sourceRevision: 2,
        pageId,
        transfer: {
          transferId: "00000000-0000-4000-8000-000000000002",
          size: bytes.length,
          digest,
        },
      }),
      "issues.closeSlot": () => ({}),
      "plugins.readTransfer": ({ offset }) => ({
        offset,
        data: btoa(String.fromCharCode(...held.subarray(offset))),
      }),
    })
    const port = issueGateway(
      async () => ({ ...calls }) as unknown as IssueClient,
      "local",
    )
    expect(await port.slot!(issue.issueId)).toEqual({
      issueRevision: 3,
      sourceRevision: 2,
      opened: { pageId, page },
    })
    held = bytes.map((byte) => byte ^ 1)
    await expect(port.slot!(issue.issueId)).rejects.toThrow("Invalid transfer response")
    expect(asked.at(-1)).toEqual({ method: "issues.closeSlot", params: { page: pageId } })
  })

  it("hands on why the gateway refused, in the words' own codes", async () => {
    const refuses = (code: string) => () => {
      throw refusing(code)
    }
    const { calls } = answeringClient({
      "issues.setStatus": refuses("revision_moved"),
      "issues.addComment": refuses("issue_closed"),
      "issues.getGithub": refuses("issue_source_not_connected"),
      "github.listRepositories": refuses("github_not_connected"),
    })
    const port = issueGateway(
      async () => ({ ...calls }) as unknown as IssueClient,
      "local",
    )
    const why = (asked: Promise<unknown>) => asked.catch((error: unknown) => error)
    const moved = await why(
      port.setStatus({ issueId: issue.issueId, ifRevision: 1, action: "close" }),
    )
    expect(issueRefusal(moved)).toBe("revision_moved")
    const said = await why(port.comment({ issueId: issue.issueId, body: "Done" }))
    expect(issueRefusal(said)).toBe("issue_closed")
    const read = await why(port.readGithub(issue.issueId, "cached"))
    expect(refusalCode(read)).toBe("issue_source_not_connected")
    expect(refusalCode(await why(port.repositories()))).toBe("github_not_connected")
  })

  it("spec_provider_014_provider_board pins personal sync and read to one source version", async () => {
    const project = qualifyEntityId("box", gatewayChannel.id)
    const board: ProviderBoard = {
      sourceRevision: 2,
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
    const { calls, asked } = answeringClient({
      "issues.getSource": () => ({
        ...source,
        availableProvider: "configured",
        source: { kind: "provider", state: "armed" },
        sync: { ...source.sync, sourceRevision: 2, lastOutcome: "complete" },
      }),
      "issues.syncSource": () => ({ status: { ...source.sync, sourceRevision: 2 } }),
      "issues.list": () => ({
        items: [],
        head: { incarnation: "i", changeSeq: 1 },
        more: false,
        providerBoard: board,
      }),
    })
    const sent = (method: string) =>
      asked.filter((each) => each.method === method).map(({ params }) => params)
    const connect = async () => ({ ...calls }) as unknown as IssueClient
    const port = issueGateway(connect, "box")
    expect(await port.providerBoard!(project, 2, true)).toEqual(board)
    const pinned = { projectId: "default", ifSourceRevision: 2 }
    expect(sent("issues.syncSource")).toEqual([pinned])
    expect(sent("issues.list")).toEqual([pinned])
    await expect(port.providerBoard!(project, 1, true)).rejects.toThrow()
    expect(sent("issues.list")).toHaveLength(1)
    await expect(port.providerBoard!(project, 1, false)).rejects.toThrow()
    expect(await port.providerBoard!(project, 2, false)).toEqual(board)
    expect(sent("issues.syncSource")).toHaveLength(2)
    expect(
      issueGateway(connect, "box", { kind: "group", id: "other" }).providerBoard,
    ).toBeUndefined()
    expect(
      issueGateway(connect, "box", { kind: "person", id: "else" }).providerBoard,
    ).toBeUndefined()
  })
})
