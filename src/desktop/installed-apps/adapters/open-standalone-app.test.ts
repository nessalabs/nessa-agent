import { expect, it, vi } from "vitest"

const host = vi.hoisted(() => ({
  kept: [] as string[],
  runningInstalledApps: async () => [],
}))
vi.mock("../../../host", () => ({
  runningInstalledApps: host.runningInstalledApps,
  handInstalledAppCredential: async (_appId: string, credential: string) => {
    host.kept.push(credential)
  },
}))

import type { AppsIssueCredentialResult } from "@nessa/client"
import { handAppCredential } from "./open-standalone-app"

it("[PLUGIN-019|test|off-ends-its-reach] keeps the newest sign-in when two are asked for at once", async () => {
  const answers: ((issued: string) => void)[] = []
  const gateway = {
    issueCredential: vi.fn(
      () =>
        new Promise<AppsIssueCredentialResult>((resolve) =>
          answers.push((credential) =>
            resolve({ credential } as AppsIssueCredentialResult),
          ),
        ),
    ),
  }
  const pkg = { manifest: "", assets: [] }
  const hand = () => handAppCredential(gateway, "notes", pkg, "d", () => "r")
  const both = [hand(), hand()]
  await vi.waitFor(() => expect(answers).toHaveLength(1))
  expect(gateway.issueCredential).toHaveBeenCalledTimes(1)
  answers[0]?.("first")
  await vi.waitFor(() => expect(answers).toHaveLength(2))
  answers[1]?.("second")
  await Promise.all(both)
  expect(host.kept).toEqual(["first", "second"])
})
