import { expect, it, vi } from "vitest"

const host = vi.hoisted(() => ({
  kept: [] as string[],
  running: [] as string[],
  did: [] as string[],
  granted: ["localCode"],
  breaks: false,
}))
vi.mock("../../../host", () => ({
  runningInstalledApps: async () => host.running,
  installedAppGrants: async () => ({ requested: ["localCode"], granted: host.granted }),
  stopInstalledApp: async () => void host.did.push("stop"),
  openInstalledApp: async () => {
    if (host.breaks) throw new Error("no host")
    host.did.push("open")
  },
  handInstalledAppCredential: async (_appId: string, credential: string) => {
    host.kept.push(credential)
  },
}))

import type { AppsIssueCredentialResult, CheckedAppPackage } from "@nessa/client"
import { handAppCredential, replaceAppCredential } from "./open-standalone-app"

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

it("[PLUGIN-019|test|on-again-gives-it-back] restarts a running plugin with its new sign-in, and issues none where its program may not run", async () => {
  host.kept.length = 0
  host.running = ["notes"]
  const gateway = {
    read: async () =>
      ({
        package: {},
        review: { digest: "d", server: {}, requestedCapabilities: ["send"] },
      }) as unknown as CheckedAppPackage,
    issueCredential: vi.fn(
      async () => ({ credential: "again" }) as AppsIssueCredentialResult,
    ),
  }
  await replaceAppCredential(gateway, "notes", () => "r", false)
  expect(host.kept).toEqual(["again"])
  expect(host.did).toEqual(["stop", "open"])
  host.breaks = true
  const broken = await replaceAppCredential(gateway, "notes", () => "r", false)
  expect(broken).toEqual({ signedIn: false, wasRunning: true })
  host.running = []
  host.breaks = false
  host.did.length = 0
  const mended = await replaceAppCredential(gateway, "notes", () => "r", true)
  expect(mended).toEqual({ signedIn: true, wasRunning: true })
  expect(host.did).toEqual(["stop", "open"])
  host.granted = []
  await replaceAppCredential(gateway, "notes", () => "r", false)
  expect(gateway.issueCredential).toHaveBeenCalledTimes(3)
})
