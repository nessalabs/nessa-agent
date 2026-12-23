import { readPermissions, workPermissions } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import {
  cleanName,
  closedDialog,
  grantsFor,
  keyDialog,
  outsideKeysOf,
  outsidePrincipal,
  type KeyDialog,
  type KeyDialogEvent,
} from "./outside-keys"

function events(state: KeyDialog): KeyDialogEvent[] {
  const versions = [state.version - 1, state.version]
  const ids = ["r1", "r2"]
  return [
    { type: "open" },
    { type: "close" },
    { type: "named", name: "Dashboard" },
    { type: "named", name: " " },
    { type: "scoped", scope: "chats" },
    ...ids.map((requestId) => ({ type: "make" as const, requestId })),
    ...versions.flatMap((version) =>
      ids.flatMap((requestId) => [
        {
          type: "issued" as const,
          version,
          requestId,
          secret: `s-${version}-${requestId}`,
        },
        { type: "issued" as const, version, requestId },
        { type: "refused" as const, version, requestId, words: "no" },
      ]),
    ),
  ]
}

describe("the key dialog", () => {
  it("holds every rule on every state reached in up to eight events", () => {
    let frontier: { state: KeyDialog; secrets: number }[] = [
      { state: closedDialog, secrets: 0 },
    ]
    let paths = 0
    const seen = new Set<string>()
    for (let depth = 0; depth < 8; depth += 1) {
      const next: typeof frontier = []
      for (const { state, secrets } of frontier) {
        for (const event of events(state)) {
          const after = keyDialog(state, event)
          paths += 1
          expect(after.version).toBeGreaterThanOrEqual(state.version)
          const shownNow =
            after.phase === "showing" &&
            after.secret !== undefined &&
            !(state.phase === "showing" && state.secret === after.secret)
          if (after.phase === "showing" && state.phase !== "showing") {
            expect(event.type).toBe("issued")
            if (event.type !== "issued") continue
            expect(state.phase).toBe("issuing")
            if (state.phase !== "issuing") continue
            expect(event.version).toBe(state.version)
            expect(event.requestId).toBe(state.requestId)
            expect(after.secret).toBe(event.secret)
          }
          if (after.phase === "issuing" && state.phase === "naming") {
            expect(cleanName(state.name)).not.toBe("")
            if (state.requestId !== undefined)
              expect(after.requestId).toBe(state.requestId)
          }
          if (event.type === "close" && state.phase !== "closed")
            expect(after).toEqual({ phase: "closed", version: state.version + 1 })
          if (state.phase === "closed" && event.type !== "open") expect(after).toBe(state)
          next.push({ state: after, secrets: secrets + (shownNow ? 1 : 0) })
        }
      }
      expect(next.every((each) => each.secrets <= 1)).toBe(true)
      frontier = next.filter((each) => {
        const key = JSON.stringify(each)
        if (seen.has(key)) return false
        seen.add(key)
        return true
      })
    }
    expect(seen.size).toBeGreaterThan(40)
    expect(paths).toBeGreaterThan(1_000)
  })

  it("retries the same request after a refusal, and a new one once the name changes", () => {
    let state = keyDialog(closedDialog, { type: "open" })
    state = keyDialog(state, { type: "named", name: "Board" })
    state = keyDialog(state, { type: "make", requestId: "first" })
    state = keyDialog(state, {
      type: "refused",
      version: state.version,
      requestId: "first",
      words: "unreachable",
    })
    expect(state).toMatchObject({ phase: "naming", failure: "unreachable" })
    const retried = keyDialog(state, { type: "make", requestId: "second" })
    expect(retried).toMatchObject({ phase: "issuing", requestId: "first" })
    const renamed = keyDialog(state, { type: "named", name: "Board 2" })
    expect(keyDialog(renamed, { type: "make", requestId: "second" })).toMatchObject({
      requestId: "second",
    })
  })

  it("drops an answer for a dialog closed and opened again since", () => {
    let state = keyDialog(closedDialog, { type: "open" })
    state = keyDialog(state, { type: "named", name: "Board" })
    state = keyDialog(state, { type: "make", requestId: "r" })
    const old = state.version
    state = keyDialog(keyDialog(state, { type: "close" }), { type: "open" })
    state = keyDialog(state, { type: "named", name: "Board" })
    state = keyDialog(state, { type: "make", requestId: "r" })
    expect(
      keyDialog(state, { type: "issued", version: old, requestId: "r", secret: "x" }),
    ).toBe(state)
  })
})

describe("outside keys in the gateway's list", () => {
  const credential = (
    id: string,
    principalId: string,
    actions: string[],
    issuedAt = 1,
  ) => ({
    id,
    principalId,
    organizationId: "org",
    audienceId: "gw",
    issuedAt,
    expiresAt: null,
    revokedAt: null,
    grants: actions.map((action) => ({
      action,
      resource: { organizationId: "org", id: "gw" },
    })),
  })

  it("lists only live outside principals, with their names and scopes, newest first", () => {
    const keys = outsideKeysOf(
      [
        credential(
          "a",
          outsidePrincipal("1", "Board", 256),
          ["agents.read", "machines.read"],
          5,
        ),
        credential(
          "b",
          outsidePrincipal("2", "Reader: two", 256),
          [...workPermissions, ...readPermissions],
          9,
        ),
        credential("c", "phone", ["sessions.history"]),
        {
          ...credential("d", outsidePrincipal("3", "Gone", 256), [
            "agents.read",
            "machines.read",
          ]),
          revokedAt: 3,
        },
        credential("e", outsidePrincipal("4", "Odd", 256), ["sessions.change"]),
        credential("f", outsidePrincipal("5", "Old", 256), ["nobody.used"], 0),
      ],
      new Set(["f"]),
    )
    expect(keys).toEqual([
      { credentialId: "b", name: "Reader: two", scope: "chats", issuedAt: 9 },
      { credentialId: "a", name: "Board", scope: "health", issuedAt: 5 },
      { credentialId: "e", name: "Odd", scope: "other", issuedAt: 1 },
      { credentialId: "f", name: "Old", scope: "outdated", issuedAt: 0 },
    ])
  })

  it("issues the grants each scope names, on this gateway only", () => {
    expect(grantsFor("chats", "org", "gw").map((grant) => grant.action)).toEqual([
      ...readPermissions,
      ...workPermissions,
    ])
    expect(cleanName(` a\u0007b ${"x".repeat(80)}`)).toHaveLength(60)
  })
})
