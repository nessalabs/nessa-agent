import { describe, expect, it } from "vitest"
import { NessaRpcError, type IssueSlotCall } from "@nessa/client"
import { slotAppCalls, slotAppServer, slotCallOf, type SlotPageRead } from "./slot-app"

const read: SlotPageRead = {
  issueId: "issue-1",
  issueVersion: 4,
  pageId: "6f1c2a7e-0000-4000-8000-000000000001",
  page: {
    uri: "ui://provider/issue-details",
    html: "<p>extras</p>",
    inputJson: JSON.stringify({ scope: "s", handle: "h", version: "v4" }),
    prefersBorder: true,
  },
}

const address = {
  sessionId: "issue-slot:issue-1",
  server: "issue-slot:issue-1",
  app: {
    executionId: "6f1c2a7e-0000-4000-8000-000000000001:v4",
    toolId: "issue.details",
    instanceId: "i",
  },
}

function recording(answer: () => Promise<{ outcome: string; comment?: string }>) {
  const sent: { page: string; call: IssueSlotCall }[] = []
  const server = slotAppServer(read, {
    slotCall: (params) => {
      sent.push(params)
      return answer()
    },
  })
  return { server, sent }
}

describe("the calls a page may make", () => {
  it("takes a comment with its body and nothing else", () => {
    expect(slotCallOf("provider_comment", { body: "hi" })).toEqual({
      tool: "provider_comment",
      body: "hi",
    })
    expect(slotCallOf("provider_comment", { body: "hi", scope: "other" })).toBeUndefined()
    expect(slotCallOf("provider_comment", { body: 3 })).toBeUndefined()
    expect(slotCallOf("provider_comment", {})).toBeUndefined()
  })

  it("takes a reaction on the issue or one comment, and nothing else", () => {
    expect(
      slotCallOf("provider_react", {
        target: { kind: "issue" },
        reaction: "+1",
        on: true,
      }),
    ).toEqual({
      tool: "provider_react",
      target: { kind: "issue" },
      reaction: "+1",
      on: true,
    })
    expect(
      slotCallOf("provider_react", {
        target: { kind: "comment", comment: "c1" },
        reaction: "heart",
        on: false,
      }),
    ).toEqual({
      tool: "provider_react",
      target: { kind: "comment", comment: "c1" },
      reaction: "heart",
      on: false,
    })
    expect(
      slotCallOf("provider_react", {
        target: { kind: "comment" },
        reaction: "+1",
        on: true,
      }),
    ).toBeUndefined()
    expect(
      slotCallOf("provider_react", {
        target: { kind: "issue", handle: "other" },
        reaction: "+1",
        on: true,
      }),
    ).toBeUndefined()
    expect(
      slotCallOf("provider_react", { target: { kind: "issue" }, reaction: "+1" }),
    ).toBeUndefined()
  })

  it("refuses every other tool", () => {
    expect(slotCallOf("provider_update", { title: "x" })).toBeUndefined()
    expect(slotCallOf("provider_issue", {})).toBeUndefined()
  })
})

describe("the page's server", () => {
  it("reads only its own page, declaring no network", async () => {
    const { server } = recording(async () => ({ outcome: "applied" }))
    const own = await server.readResource(
      address,
      read.page.uri,
      new AbortController().signal,
    )
    expect(own).toEqual({
      kind: "ok",
      result: {
        contents: [
          {
            uri: read.page.uri,
            mimeType: "text/html;profile=mcp-app",
            text: "<p>extras</p>",
            _meta: { ui: { prefersBorder: true } },
          },
        ],
      },
    })
    const other = await server.readResource(
      address,
      "ui://provider/other",
      new AbortController().signal,
    )
    expect(other.kind).toBe("refused")
  })

  it("sends a comment as issue.slotCall from its own page instance", async () => {
    const { server, sent } = recording(async () => ({
      outcome: "applied",
      comment: "c9",
    }))
    const answer = await server.callTool(address, "provider_comment", {
      body: "looks good",
    })
    expect(sent).toEqual([
      {
        page: "6f1c2a7e-0000-4000-8000-000000000001",
        call: { tool: "provider_comment", body: "looks good" },
      },
    ])
    expect(answer).toEqual({
      kind: "ok",
      result: {
        content: [{ type: "text", text: "applied" }],
        structuredContent: { outcome: "applied", comment: "c9" },
      },
    })
  })

  it("sends nothing for a call out of shape", async () => {
    const { server, sent } = recording(async () => ({ outcome: "applied" }))
    const answer = await server.callTool(address, "provider_comment", {
      body: "x",
      handle: "another-issue",
    })
    expect(answer.kind).toBe("refused")
    expect(sent).toEqual([])
  })

  it("tells the page the gateway's refusals, and fails what it cannot place", async () => {
    for (const code of [
      "issue_slot_closed",
      "issue_not_found",
      "issue_not_permitted",
      "invalid_request",
    ]) {
      const { server } = recording(() => Promise.reject(new NessaRpcError(code, code)))
      expect(
        (await server.callTool(address, "provider_comment", { body: "x" })).kind,
      ).toBe("refused")
    }
    const { server } = recording(() =>
      Promise.reject(new NessaRpcError("issue_source_unreachable", "down")),
    )
    expect(await server.callTool(address, "provider_comment", { body: "x" })).toEqual({
      kind: "failed",
    })
  })
})

describe("the page's call", () => {
  it("is done, with the slot input as arguments and result, named for the version", () => {
    const calls = slotAppCalls(read)
    const known = calls.read("issue.details")
    expect(known).toEqual({
      kind: "known",
      call: {
        sessionId: "issue-slot:issue-1",
        executionId: "6f1c2a7e-0000-4000-8000-000000000001:v4",
        toolId: "issue.details",
        tool: "issue.details",
        resourceUri: read.page.uri,
        phase: {
          kind: "done",
          arguments: { scope: "s", handle: "h", version: "v4" },
          result: {
            content: [],
            structuredContent: { scope: "s", handle: "h", version: "v4" },
          },
        },
      },
    })
    expect(calls.read("issue.details")).toBe(known)
  })

  it("is missing when the input is not an object", () => {
    const calls = slotAppCalls({ ...read, page: { ...read.page, inputJson: "[1]" } })
    expect(calls.read("issue.details")).toEqual({ kind: "missing" })
  })
})
