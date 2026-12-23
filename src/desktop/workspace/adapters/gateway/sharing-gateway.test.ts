import {
  ConversationErrorCode,
  NessaRpcError,
  sharePage,
  toolPolicyBounds,
  type ConversationCapability,
  type ConversationSharesResult,
} from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it, vi } from "vitest"
import { SharingError } from "../../application/ports"
import { failureOf, sharingGateway, wirePolicy } from "./sharing-gateway"

function credential(id: string, actions: string[], revokedAt: number | null = null) {
  return {
    id,
    principalId: "owner",
    organizationId: "personal",
    audienceId: "gateway",
    issuedAt: 1_700_000_000,
    expiresAt: null,
    revokedAt,
    grants: actions.map((action) => ({
      action,
      resource: { organizationId: "personal", id: "gateway" },
    })),
  }
}

const shares: ConversationSharesResult = {
  changeRevision: 1,
  items: [
    { credentialId: "phone", capabilities: ["read"], policyRevision: 1, grantedAtMs: 5 },
    {
      credentialId: "tablet",
      capabilities: ["read", "comment", "drive"],
      policy: { allow: ["Read"], deny: [] },
      policyRevision: 3,
      grantedAtMs: 6,
    },
    {
      credentialId: "laptop",
      capabilities: ["drive", "read", "comment"],
      policy: { preset: "no_shell" },
      policyRevision: 1,
      grantedAtMs: 7,
    },
  ],
}

const listed = [
  credential("admin", ["conversation.read", "sessions.change"]),
  credential("old-owner-phone", [
    "conversation.read",
    "conversation.write",
    "server.read",
  ]),
  credential("owner-phone", [
    "conversation.read",
    "artifacts.change",
    "issues.change",
    "issues.read",
    "projects.read",
    "sessions.change",
    "sessions.read",
    "server.read",
  ]),
  credential("phone", ["conversation.read"]),
  credential("revoked", ["conversation.read"], 1_700_000_100),
  credential("session-credential", ["conversation.read"]),
  credential("tablet", ["conversation.read"]),
]

const chat = "00000000-0000-4000-8000-000000000001"

const refuses = (code: string) => () => {
  throw refusing(code)
}

function over(answers: Answers = {}) {
  const { calls, asked } = answeringClient({
    "conversation.shares": () => shares,
    "conversation.share": ({ requestId }) => ({
      requestId,
      applied: true,
      policyRevision: 9,
    }),
    "conversation.unshare": ({ requestId }) => ({ requestId, applied: true }),
    "credential.list": () => ({ credentials: listed }),
    "auth.session": () => ({
      version: 1,
      gatewayId: "gateway",
      buildVersion: "0.2.1",
      principalId: "owner",
      organizationId: "personal",
      membershipId: "membership",
      credentialId: "session-credential",
      audienceId: "gateway",
      expiresAt: null,
      grants: [],
      complete: true,
      methods: [],
    }),
    ...answers,
  })
  return {
    source: sharingGateway({ connected: async () => calls }),
    sent: (method: string) =>
      asked.filter((each) => each.method === method).map(({ params }) => params),
  }
}

describe("reading a session's sharing", () => {
  it("[AUTHZ-008|test|an-old-phone-is-no-share-target] offers no phone of the owner's", async () => {
    const { source } = over()
    const { targets } = await source.choices()
    expect(targets.map((target) => target.credentialId)).toEqual(["phone", "tablet"])
  })

  it("reads its grants, the linked devices and the schema's bounds", async () => {
    const { source, sent } = over()
    const grants = await source.grants(chat)
    const read = await source.choices()
    expect(sent("conversation.shares")).toEqual([
      { conversationId: chat, pageSize: sharePage.pageSize },
    ])
    expect(grants).toEqual([
      { credentialId: "phone", role: "read", policyRevision: 1, grantedAtMs: 5 },
      {
        credentialId: "tablet",
        role: "drive",
        policy: { kind: "rules", allow: ["Read"], deny: [] },
        policyRevision: 3,
        grantedAtMs: 6,
      },
      {
        credentialId: "laptop",
        role: "drive",
        policy: { kind: "preset", preset: "no_shell" },
        policyRevision: 1,
        grantedAtMs: 7,
      },
    ])
    // Not the session's own, not revoked, not one holding more than reading,
    // and not the owner's phone, which reads every chat already.
    expect(read.targets.map((target) => target.credentialId)).toEqual(["phone", "tablet"])
    expect(read.limits).toBe(toolPolicyBounds)
    expect(read.limits).toEqual({
      patterns: 16,
      patternBytes: 48,
    })
  })

  it("D12: reads every page of grants and stops when the list finishes", async () => {
    const first = shares.items[0]
    const rest = shares.items.slice(1)
    const cursor = {
      grantedAtMs: first.grantedAtMs,
      credentialId: first.credentialId,
    }
    const { source, sent } = over({
      "conversation.shares": (params) =>
        params.cursor === undefined
          ? { changeRevision: 1, items: [first], cursor }
          : { changeRevision: 1, items: rest },
    })
    await expect(source.grants(chat)).resolves.toHaveLength(3)
    const asked = { conversationId: chat, pageSize: sharePage.pageSize }
    expect(sent("conversation.shares")).toEqual([asked, { ...asked, cursor }])
  })

  it("D12: is unanswered when a later page repeats a grant or passes the grant cap", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      const repeated = shares.items[0]
      const { source } = over({
        "conversation.shares": () => ({
          changeRevision: 1,
          items: [repeated],
          cursor: {
            grantedAtMs: repeated.grantedAtMs,
            credentialId: repeated.credentialId,
          },
        }),
      })
      await expect(source.grants(chat)).rejects.toEqual(new SharingError("unanswered"))
      let n = 0
      const { source: endless } = over({
        "conversation.shares": () => {
          n += 1
          const credentialId = `c${n}`
          return {
            changeRevision: 1,
            items: [
              {
                credentialId,
                capabilities: ["read"],
                policyRevision: 1,
                grantedAtMs: n,
              },
            ],
            cursor: { credentialId, grantedAtMs: n },
          }
        },
      })
      await expect(endless.grants(chat)).rejects.toEqual(new SharingError("unanswered"))
      expect(n).toBe(sharePage.grants + 1)
    } finally {
      warn.mockRestore()
    }
  })

  it("D12: starts again when a later page names another catalogue revision", async () => {
    const dropped = shares.items[0]
    const kept = {
      credentialId: "watch",
      capabilities: ["read"] as ConversationCapability[],
      policyRevision: 4,
      grantedAtMs: 8,
    }
    let calls = 0
    const { source } = over({
      "conversation.shares": ({ cursor }) => {
        calls += 1
        if (calls === 1)
          return {
            changeRevision: 1,
            items: [dropped],
            cursor: {
              grantedAtMs: dropped.grantedAtMs,
              credentialId: dropped.credentialId,
            },
          }
        if (calls === 2) return { changeRevision: 2, items: [kept] }
        expect(cursor).toBeUndefined()
        return { changeRevision: 2, items: [kept] }
      },
    })
    await expect(source.grants(chat)).resolves.toEqual([
      { credentialId: "watch", role: "read", policyRevision: 4, grantedAtMs: 8 },
    ])
    expect(calls).toBe(3)
  })

  it("D12: is unanswered when the catalogue revision keeps moving", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      let n = 0
      const { source } = over({
        "conversation.shares": () => {
          n += 1
          const credentialId = `c${n}`
          const page = {
            changeRevision: n,
            items: [
              {
                credentialId,
                capabilities: ["read"] as ConversationCapability[],
                policyRevision: 1,
                grantedAtMs: n,
              },
            ],
          }
          return n % 2 === 1
            ? { ...page, cursor: { credentialId, grantedAtMs: n } }
            : page
        },
      })
      await expect(source.grants(chat)).rejects.toEqual(new SharingError("unanswered"))
      // Two restarts are kept. The third drift — a page, a drift, twice, then
      // one more page and its drift — is unanswered.
      expect(n).toBe(6)
    } finally {
      warn.mockRestore()
    }
  })

  it("is refused as a typed kind when a part is, and the other part still reads", async () => {
    const { source } = over({
      "conversation.shares": refuses("conversation_not_found"),
      "credential.list": refuses("forbidden"),
    })
    await expect(source.grants(chat)).rejects.toEqual(new SharingError("not-found"))
    await expect(source.choices()).rejects.toEqual(new SharingError("refused"))
    const { source: grantsOnly } = over({ "credential.list": refuses("forbidden") })
    await expect(grantsOnly.grants(chat)).resolves.toHaveLength(3)
  })

  it("is unanswered, and logged, when no connection could be made or an answer failed the client's validation", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      const offline = new Error("offline")
      const source = sharingGateway({ connected: () => Promise.reject(offline) })
      await expect(source.grants(chat)).rejects.toEqual(new SharingError("unanswered"))
      expect(warn).toHaveBeenLastCalledWith(
        "Sharing got no answer it could read",
        offline,
      )
      const away = over({
        "conversation.share": () => {
          throw losing()
        },
        "conversation.unshare": refuses("forbidden"),
      })
      await expect(
        away.source.share(
          chat,
          { credentialId: "phone", role: "read", expectedPolicyRevision: 0 },
          "r",
        ),
      ).rejects.toEqual(new SharingError("unanswered"))
      expect(warn).toHaveBeenLastCalledWith(
        "Sharing got no answer it could read",
        expect.objectContaining({ name: "CallFailed" }),
      )
      // A refusal the dialog has words for is not logged.
      warn.mockClear()
      await expect(away.source.unshare(chat, "x", 1, "r")).rejects.toEqual(
        new SharingError("refused"),
      )
      expect(warn).not.toHaveBeenCalled()
    } finally {
      warn.mockRestore()
    }
  })
})

describe("sharing and revoking", () => {
  it("sends the capability set, the policy as the wire takes it, the revision it was built on and the request id, and answers the grant's revision", async () => {
    const { source, sent } = over()
    expect(
      await source.share(
        chat,
        { credentialId: "phone", role: "read", expectedPolicyRevision: 0 },
        "req-1",
      ),
    ).toBe(9)
    expect(sent("conversation.share").at(-1)).toEqual({
      conversationId: chat,
      requestId: "req-1",
      credentialId: "phone",
      capabilities: ["read"],
      expectedPolicyRevision: 0,
    })
    await source.share(
      chat,
      {
        credentialId: "phone",
        role: "drive",
        policy: { kind: "rules", allow: ["Read"], deny: [] },
        expectedPolicyRevision: 4,
      },
      "req-2",
    )
    expect(sent("conversation.share").at(-1)).toEqual({
      conversationId: chat,
      requestId: "req-2",
      credentialId: "phone",
      capabilities: ["read", "comment", "drive"],
      policy: { allow: ["Read"], deny: [] },
      expectedPolicyRevision: 4,
    })
    await source.unshare(chat, "phone", 9, "req-3")
    expect(sent("conversation.unshare")).toEqual([
      {
        conversationId: chat,
        requestId: "req-3",
        credentialId: "phone",
        expectedPolicyRevision: 9,
      },
    ])
  })

  it("puts a policy on the wire as its preset, or its allow and deny", () => {
    expect(wirePolicy({ kind: "preset", preset: "all" })).toEqual({ preset: "all" })
    expect(wirePolicy({ kind: "rules", allow: [], deny: ["Write"] })).toEqual({
      allow: [],
      deny: ["Write"],
    })
  })
})

const rpc = (code: string) => new NessaRpcError(code, "refused")

describe("a refusal", () => {
  it.each([
    [ConversationErrorCode.ShareTargetNotPaired, "not-paired"],
    [ConversationErrorCode.ShareGrantChanged, "changed"],
    [ConversationErrorCode.InvalidRequest, "invalid"],
    [ConversationErrorCode.ConversationDeleted, "deleted"],
    [ConversationErrorCode.ConversationNotFound, "not-found"],
    [ConversationErrorCode.TemporarilyUnavailable, "busy"],
    [ConversationErrorCode.ConversationCapacity, "busy"],
    [ConversationErrorCode.ConversationStorageUnavailable, "storage"],
    [ConversationErrorCode.ConversationStateUnreadable, "storage"],
    [ConversationErrorCode.AuditUnavailable, "audit"],
    [ConversationErrorCode.ConversationsNotConfigured, "not-configured"],
    [ConversationErrorCode.DrivePolicyUnenforceable, "unenforceable"],
    [ConversationErrorCode.TurnRunning, "other"],
    [ConversationErrorCode.SelectionChanged, "other"],
  ] as const)("%s is %s", (code, kind) => {
    expect(failureOf(rpc(code))).toBe(kind)
  })

  it.each([
    ["forbidden", "refused"],
    ["unauthorized", "signed-out"],
  ] as const)("the session's %s is %s", (code, kind) => {
    expect(failureOf(rpc(code))).toBe(kind)
  })

  it("is unanswered for a code this build does not know, or no answer at all", () => {
    expect(failureOf(rpc("something_new"))).toBe("unanswered")
    expect(failureOf(new Error("socket closed"))).toBe("unanswered")
    expect(failureOf(undefined)).toBe("unanswered")
    // An own-property table: an inherited name is no code.
    expect(failureOf(rpc("toString"))).toBe("unanswered")
  })

  it("comes back as a typed SharingError from every call", async () => {
    const { source } = over({
      "conversation.share": refuses(ConversationErrorCode.ShareTargetNotPaired),
      "conversation.unshare": refuses("forbidden"),
    })
    await expect(
      source.share(
        chat,
        { credentialId: "x", role: "read", expectedPolicyRevision: 0 },
        "r",
      ),
    ).rejects.toEqual(new SharingError("not-paired"))
    await expect(source.unshare(chat, "x", 1, "r")).rejects.toEqual(
      new SharingError("refused"),
    )
  })
})
