import { expect, it, vi } from "vitest"
import { createCredentialApi, type IssueCredentialParams } from "./credential-api.js"
import { NessaMutationError } from "../application/mutation-error.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"

it("generates an ID once, exposes it on failure, and accepts it on explicit retry", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new NessaConnectionClosedError(1006, ""))
    .mockResolvedValueOnce({ credentialId: "target", revision: 2 })
  const generate = vi.fn(() => "generated-id")
  const api = createCredentialApi({ request }, generate)
  const failure = await api.revoke("target").catch((error) => error)
  expect(failure).toBeInstanceOf(NessaMutationError)
  expect(failure).toMatchObject({ requestId: "generated-id", code: 1006 })
  expect(request).toHaveBeenCalledTimes(1)
  expect(await api.revoke("target", failure.requestId)).toMatchObject({
    requestId: "generated-id",
    revision: 2,
  })
  expect(generate).toHaveBeenCalledTimes(1)
  expect(request.mock.calls.map((call) => call[1])).toEqual([
    { credentialId: "target", requestId: "generated-id" },
    { credentialId: "target", requestId: "generated-id" },
  ])
})

it("adds a generated ID to issuance without mutating caller input or replaying requests", async () => {
  const request = vi.fn().mockRejectedValue(new Error("offline"))
  const api = createCredentialApi({ request }, () => "issue-id")
  const params: IssueCredentialParams = {
    principal: { id: "reader", kind: "agent" },
    membership: {
      id: "member",
      principalId: "reader",
      organizationId: "org",
      role: "member",
      state: "active",
    },
    expiresAt: 2000,
    grants: [],
  }
  await expect(api.issue(params)).rejects.toMatchObject({ requestId: "issue-id" })
  expect(params.requestId).toBeUndefined()
  expect(request).toHaveBeenCalledOnce()
  expect(request.mock.calls[0][1]).toEqual({ ...params, requestId: "issue-id" })
})

it("mints a browser login code with empty params and refuses an answer off its schema", async () => {
  const answer = { code: "a".repeat(64), credentialId: "browser-1", expiresAt: 120 }
  const request = vi
    .fn()
    .mockResolvedValueOnce(answer)
    .mockResolvedValueOnce({ ...answer, code: "short" })
  const api = createCredentialApi({ request }, () => "unused")
  expect(await api.loginCode()).toEqual(answer)
  expect(request.mock.calls[0]).toEqual(["browser.loginCode", {}])
  await expect(api.loginCode()).rejects.toThrow()
})

it("follows credential pages and refuses a non-advancing continuation", async () => {
  const credential = (id: string) => ({
    id,
    principalId: "owner",
    organizationId: "org",
    audienceId: "gateway",
    issuedAt: 1,
    expiresAt: null,
    revokedAt: null,
    grants: Array.from({ length: 17 }, (_, i) => ({
      action: "sessions.history",
      resource: { organizationId: "org", id: `conversation-${i}` },
    })),
  })
  const first = { credentials: [credential("a")], outdated: ["a"], next: "a" }
  const request = vi
    .fn()
    .mockResolvedValueOnce(first)
    .mockResolvedValueOnce({ credentials: [credential("b")] })
  const api = createCredentialApi({ request }, () => "unused")
  expect(await api.list()).toEqual({
    credentials: [credential("a"), credential("b")],
    outdated: new Set(["a"]),
  })
  for (const outdated of ["a", ["b"]]) {
    request.mockResolvedValueOnce({ credentials: [credential("a")], outdated })
    await expect(api.list()).rejects.toThrow("outdated")
  }
  request.mockClear()
  request.mockResolvedValueOnce(first).mockResolvedValueOnce({ credentials: [] })
  await api.list()
  expect(request.mock.calls).toEqual([
    ["credential.list", {}],
    ["credential.list", { after: "a" }],
  ])
  request
    .mockResolvedValueOnce({ credentials: [credential("b")], next: "b" })
    .mockResolvedValueOnce({ credentials: [credential("a"), credential("b")] })
  await expect(api.list()).rejects.toThrow("invalid continuation")
  request
    .mockResolvedValueOnce({ credentials: [credential("\ue000")], next: "\ue000" })
    .mockResolvedValueOnce({ credentials: [credential("😀")] })
  expect((await api.list()).credentials.map((row) => row.id)).toEqual(["\ue000", "😀"])
  request.mockResolvedValue(first)
  await expect(api.list()).rejects.toThrow("invalid continuation")
})
