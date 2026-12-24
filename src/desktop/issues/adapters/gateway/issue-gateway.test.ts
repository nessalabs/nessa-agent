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
  createdAt: 1,
  updatedAt: 1,
  version: 1,
  changeSeq: 1,
  helpers: [],
  childCount: 0,
  doneChildren: 0,
  entryCount: 0,
  lastEntryAt: 1,
}

const source: IssueSourceResult = {
  projectId: "default",
  source: { kind: "nessa", state: "armed" },
  sync: { state: "off", sourceVersion: 1 },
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
      "issue.children": () => ({ issues: [], complete: true }),
      "issue.create": () => ({ issue }),
      "issue.setSource": () => source,
      "issue.sync": () => ({ status: source.sync }),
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
        method: "issue.children",
        params: { issue: issue.issueId, cursor: { number: 3 } },
      },
      {
        method: "issue.create",
        params: { projectId: "default", title: "T" },
      },
      {
        method: "issue.setSource",
        params: { projectId: "default", source: { kind: "nessa" } },
      },
      { method: "issue.sync", params: { projectId: "default" } },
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
      "issue.slot": () => ({
        issueVersion: 3,
        sourceVersion: 2,
        pageId,
        transfer: {
          transferId: "00000000-0000-4000-8000-000000000002",
          size: bytes.length,
          digest,
        },
      }),
      "issue.slotClose": () => ({}),
      "apps.transferRead": ({ offset }) => ({
        offset,
        data: btoa(String.fromCharCode(...held.subarray(offset))),
      }),
    })
    const port = issueGateway(
      async () => ({ ...calls }) as unknown as IssueClient,
      "local",
    )
    expect(await port.slot!(issue.issueId)).toEqual({
      issueVersion: 3,
      sourceVersion: 2,
      opened: { pageId, page },
    })
    held = bytes.map((byte) => byte ^ 1)
    await expect(port.slot!(issue.issueId)).rejects.toThrow("Invalid transfer response")
    expect(asked.at(-1)).toEqual({ method: "issue.slotClose", params: { page: pageId } })
  })

  it("hands on why the gateway refused, in the words' own codes", async () => {
    const refuses = (code: string) => () => {
      throw refusing(code)
    }
    const { calls } = answeringClient({
      "issue.setStatus": refuses("issue_stale"),
      "issue.comment": refuses("issue_closed"),
      "issue.readGithub": refuses("issue_source_not_connected"),
      "github.repositories": refuses("github_not_connected"),
    })
    const port = issueGateway(
      async () => ({ ...calls }) as unknown as IssueClient,
      "local",
    )
    const why = (asked: Promise<unknown>) => asked.catch((error: unknown) => error)
    const moved = await why(
      port.setStatus({ issue: issue.issueId, version: 1, action: "close" }),
    )
    expect(issueRefusal(moved)).toBe("issue_stale")
    const said = await why(port.comment({ issue: issue.issueId, body: "Done" }))
    expect(issueRefusal(said)).toBe("issue_closed")
    const read = await why(port.readGithub(issue.issueId, "cached"))
    expect(refusalCode(read)).toBe("issue_source_not_connected")
    expect(refusalCode(await why(port.repositories()))).toBe("github_not_connected")
  })

  it("spec_provider_014_provider_board pins personal sync and read to one source version", async () => {
    const project = qualifyEntityId("box", gatewayChannel.id)
    const board: ProviderBoard = {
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
    const { calls, asked } = answeringClient({
      "issue.readSource": () => ({
        ...source,
        availableProvider: "configured",
        source: { kind: "provider", state: "armed" },
        sync: { ...source.sync, sourceVersion: 2, lastOutcome: "complete" },
      }),
      "issue.sync": () => ({ status: { ...source.sync, sourceVersion: 2 } }),
      "issue.list": () => ({
        issues: [],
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
    const pinned = { projectId: "default", providerSourceVersion: 2 }
    expect(sent("issue.sync")).toEqual([pinned])
    expect(sent("issue.list")).toEqual([pinned])
    await expect(port.providerBoard!(project, 1, true)).rejects.toThrow()
    expect(sent("issue.list")).toHaveLength(1)
    await expect(port.providerBoard!(project, 1, false)).rejects.toThrow()
    expect(await port.providerBoard!(project, 2, false)).toEqual(board)
    expect(sent("issue.sync")).toHaveLength(2)
    expect(
      issueGateway(connect, "box", { kind: "group", id: "other" }).providerBoard,
    ).toBeUndefined()
    expect(
      issueGateway(connect, "box", { kind: "person", id: "else" }).providerBoard,
    ).toBeUndefined()
  })
})
