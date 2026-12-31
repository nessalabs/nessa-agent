import { NessaRpcError } from "@nessa/client/internal"
import { expect, it } from "vitest"
import type { PullRead } from "../../model/pull-checks"
import { readPull, type ReadsPulls } from "./pull-checks"

const ask = { repository: "nessalabs/nessa-agent", number: 3 }

const refusing = (cause: unknown): ReadsPulls => ({
  issues: { getGithubPull: () => Promise.reject(cause) },
})

it.each<[string, PullRead]>([
  ["vault_locked", { kind: "trouble", why: "locked" }],
  ["github_not_connected", { kind: "trouble", why: "signedOut" }],
  ["github_not_found", { kind: "trouble", why: "missing" }],
  ["github_rejected", { kind: "trouble", why: "refused" }],
  ["not_allowed", { kind: "notTheirs" }],
  ["not_supported", { kind: "notTheirs" }],
])("reads %s as an answer (CHATVIEW-030)", async (code, said) => {
  const cause = new NessaRpcError(code, "refused")
  await expect(readPull(refusing(cause), ask)).resolves.toEqual(said)
})

it("leaves a lost read to the reader (CHATVIEW-030)", async () => {
  const lost = [
    new NessaRpcError("github_unreachable", "refused"),
    new NessaRpcError("busy", "refused"),
    new Error("closed"),
  ]
  for (const cause of lost)
    await expect(readPull(refusing(cause), ask)).rejects.toBe(cause)
})
