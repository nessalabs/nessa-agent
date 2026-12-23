import { createHash, randomUUID } from "node:crypto"
import { expect, it } from "vitest"
import { bounds } from "../generated/product.js"
import { createAppsApi } from "./apps-api.js"

const APP_TRANSFER_PART_BYTES = bounds.maxAppTransferPartBytes

/**
 * A gateway that answers each method from `answers` in turn, except the
 * transfer methods, which it serves itself as the gateway does: parts in
 * order, the whole checked against the begin. `sent` holds each completed
 * upload's bytes by id; `held` is what a read serves.
 */
function requester(answers: unknown[]) {
  const asked: [string, unknown][] = []
  const parts: { method: string; params: Record<string, unknown> }[] = []
  const open = new Map<string, { size: number; digest: string; bytes: Buffer }>()
  const sent = new Map<string, Buffer>()
  const held = new Map<string, Buffer>()
  return {
    asked,
    parts,
    sent,
    held,
    session: {
      request: async (method: string, params: Record<string, unknown>) => {
        if (method.startsWith("apps.transfer")) {
          parts.push({ method, params })
          if (method === "apps.transferBegin") {
            const transferId = randomUUID()
            open.set(transferId, {
              size: params.size as number,
              digest: params.digest as string,
              bytes: Buffer.alloc(0),
            })
            return { transferId }
          }
          if (method === "apps.transferWrite") {
            const upload = open.get(params.transferId as string)!
            expect(params.offset).toBe(upload.bytes.length)
            const data = Buffer.from(params.data as string, "base64")
            expect(data.length).toBeLessThanOrEqual(APP_TRANSFER_PART_BYTES)
            upload.bytes = Buffer.concat([upload.bytes, data])
            if (params.last) {
              expect(upload.bytes.length).toBe(upload.size)
              expect(createHash("sha256").update(upload.bytes).digest("hex")).toBe(
                upload.digest,
              )
              sent.set(params.transferId as string, upload.bytes)
            }
            return { received: upload.bytes.length, complete: params.last }
          }
          const bytes = held.get(params.transferId as string)!
          const offset = params.offset as number
          return {
            offset,
            data: bytes
              .subarray(offset, offset + (params.maxBytes as number))
              .toString("base64"),
          }
        }
        asked.push([method, params])
        return answers.shift()
      },
    },
  }
}

/** The bytes a transfer named in `params[key]` carried, as text. */
function carried(sent: Map<string, Buffer>, params: unknown, key: string): string {
  return sent.get((params as Record<string, string>)[key])!.toString()
}

it("lists and untrusts apps on their own methods", async () => {
  const { asked, session } = requester([
    { servers: ["charts", "huddle"] },
    { requestId: "r1", applied: true },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.trusted()).resolves.toEqual(["charts", "huddle"])
  await expect(apps.untrust("huddle", "r1")).resolves.toBe(true)
  expect(asked).toEqual([
    ["apps.trusted", {}],
    ["apps.untrust", { requestId: "r1", server: "huddle" }],
  ])
})

it("refuses answers that are not the documented shape", async () => {
  const { session } = requester([
    { servers: [""] },
    { servers: ["a"], extra: 1 },
    { requestId: "other", applied: true },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.trusted()).rejects.toThrow()
  await expect(apps.trusted()).rejects.toThrow()
  await expect(apps.untrust("huddle", "r1")).rejects.toThrow()
})

const digest = "a".repeat(64)
const review = {
  appId: "notes",
  packageVersion: "1.0.0",
  entrypoint: "index.html",
  assetCount: 1,
  digest,
  requestedCapabilities: ["chats.read", "chats.change"],
  desktop: [],
  views: [],
  trust: "local",
}
const pkg = { manifest: "e30=", assets: [{ path: "index.html", bytes: "PHA+" }] }

it("makes, reviews, installs, lists, reads and removes installed apps", async () => {
  const { asked, sent, session } = requester([
    { package: pkg, review },
    review,
    {
      requestId: "r1",
      app: { appId: "notes", packageVersion: "1.0.0", digest, views: [], commands: [] },
    },
    {
      apps: [
        {
          appId: "notes",
          packageVersion: "1.0.0",
          digest,
          views: [],
          commands: [],
          source: "example.com",
        },
      ],
    },
    { package: pkg, review },
    { requestId: "r2", appId: "notes" },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.starter("notes", "1.0.0")).resolves.toEqual({ package: pkg, review })
  await expect(apps.review(pkg)).resolves.toEqual(review)
  await expect(apps.install(pkg, digest, "r1")).resolves.toEqual({
    appId: "notes",
    packageVersion: "1.0.0",
    digest,
    views: [],
    commands: [],
  })
  await expect(apps.installed()).resolves.toEqual([
    {
      appId: "notes",
      packageVersion: "1.0.0",
      digest,
      views: [],
      commands: [],
      source: "example.com",
    },
  ])
  await expect(apps.read("notes")).resolves.toEqual({ package: pkg, review })
  await expect(apps.uninstall("notes", "r2")).resolves.toBeUndefined()
  expect(asked).toEqual([
    ["apps.starter", { appId: "notes", packageVersion: "1.0.0" }],
    ["apps.review", { transfer: expect.any(String) }],
    [
      "apps.install",
      {
        requestId: "r1",
        transfer: expect.any(String),
        reviewedDigest: digest,
        mountedSidebar: false,
      },
    ],
    ["apps.installed", {}],
    ["apps.read", { appId: "notes" }],
    ["apps.uninstall", { requestId: "r2", appId: "notes" }],
  ])
  // Review and install send the package itself, as its JSON, in parts.
  expect(JSON.parse(carried(sent, asked[1]![1], "transfer"))).toEqual(pkg)
  expect(JSON.parse(carried(sent, asked[2]![1], "transfer"))).toEqual(pkg)
})

it("sends a package past one part in order and reads a held answer back whole", async () => {
  const large = {
    manifest: "e30=",
    assets: [{ path: "index.html", bytes: Buffer.alloc(100_000, 7).toString("base64") }],
  }
  const json = Buffer.from(JSON.stringify(large))
  const answer = {
    transfer: {
      transferId: randomUUID(),
      size: json.length,
      digest: createHash("sha256").update(json).digest("hex"),
    },
    review,
  }
  const { asked, parts, sent, held, session } = requester([
    {
      requestId: "r1",
      app: { appId: "notes", packageVersion: "1.0.0", digest, views: [], commands: [] },
    },
    answer,
    { ...answer, transfer: { ...answer.transfer, digest: "b".repeat(64) } },
  ])
  held.set(answer.transfer.transferId, json)
  const apps = createAppsApi(session as never)
  await apps.install(large, digest, "r1", { turnedOff: [] })
  expect(asked[0]![1]).toMatchObject({ turnedOff: [] })
  expect(JSON.parse(carried(sent, asked[0]![1], "transfer"))).toEqual(large)
  const writes = parts.filter((part) => part.method === "apps.transferWrite")
  expect(writes.length).toBe(Math.ceil(json.length / APP_TRANSFER_PART_BYTES))
  expect(writes.map((part) => part.params.last)).toEqual(
    writes.map((_, index) => index === writes.length - 1),
  )
  await expect(apps.read("notes")).resolves.toEqual({ package: large, review })
  // Bytes that are not the digest named are refused.
  await expect(apps.read("notes")).rejects.toThrow()
})

it("refuses installed-app answers that are not the documented shape", async () => {
  const { session } = requester([
    { ...review, digest: "short" },
    { requestId: "r1", app: { appId: "notes" } },
    { apps: [], more: true },
    { package: pkg, review: { ...review, appId: "other" } },
    { requestId: "r2", appId: "other" },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.review(pkg)).rejects.toThrow()
  await expect(apps.install(pkg, digest, "r1")).rejects.toThrow()
  await expect(apps.installed()).rejects.toThrow()
  await expect(apps.read("notes")).rejects.toThrow()
  await expect(apps.uninstall("notes", "r2")).rejects.toThrow()
})

it("issues and revokes an app's credential on their own methods", async () => {
  const issued = {
    requestId: "c1",
    appId: "notes",
    credentialId: "app-1",
    credential: "app-1.secret",
    expiresAt: 99,
    capabilities: ["chats.read", "chats.change"],
  }
  const { asked, session } = requester([
    issued,
    { requestId: "c2", appId: "notes", revoked: 1 },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.issueCredential("notes", "c1")).resolves.toEqual(issued)
  await expect(apps.revokeCredentials("notes", "c2")).resolves.toBe(1)
  expect(asked).toEqual([
    ["apps.issueCredential", { requestId: "c1", appId: "notes" }],
    ["apps.revokeCredentials", { requestId: "c2", appId: "notes" }],
  ])
})

it("refuses credential answers that are not the documented shape", async () => {
  const issued = {
    requestId: "c1",
    appId: "notes",
    credentialId: "app-1",
    credential: "app-1.secret",
    expiresAt: 99,
    capabilities: ["chats.read"],
  }
  const { session } = requester([
    { ...issued, capabilities: [] },
    { ...issued, capabilities: ["chats.read", "chats.read"] },
    { ...issued, capabilities: ["admin"] },
    { ...issued, credential: "" },
    { ...issued, appId: "other" },
    { requestId: "c2", appId: "notes", revoked: -1 },
    { ...review, requestedCapabilities: ["everything.read"] },
  ])
  const apps = createAppsApi(session as never)
  for (let index = 0; index < 5; index += 1)
    await expect(apps.issueCredential("notes", "c1")).rejects.toThrow()
  await expect(apps.revokeCredentials("notes", "c2")).rejects.toThrow()
  await expect(apps.review(pkg)).rejects.toThrow()
})

it("asks for a dynamic starter and reads the server its review names", async () => {
  const dynamic = { ...review, server: { entry: "server/main.mjs", runtime: "bun" } }
  const { asked, session } = requester([
    { package: pkg, review: dynamic },
    { ...review, server: { entry: "server/main.mjs", runtime: "deno" } },
    { ...review, server: { entry: "", runtime: "node" } },
    { ...review, server: { entry: "main.mjs", runtime: "node", args: [] } },
    { ...review, server: null },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.starter("notes", "1.0.0", "bun")).resolves.toEqual({
    package: pkg,
    review: dynamic,
  })
  expect(asked[0]).toEqual([
    "apps.starter",
    { appId: "notes", packageVersion: "1.0.0", server: "bun" },
  ])
  for (let index = 0; index < 4; index += 1)
    await expect(apps.review(pkg)).rejects.toThrow()
})

it("asks for a page's starter with the page and checks the answer", async () => {
  const { asked, sent, session } = requester([{ package: pkg, review }, { package: pkg }])
  const apps = createAppsApi(session as never)
  await expect(apps.pageStarter("notes", "1.0.0", "PGgxPg==")).resolves.toEqual({
    package: pkg,
    review,
  })
  expect(asked[0]).toEqual([
    "apps.starter",
    { appId: "notes", packageVersion: "1.0.0", pageTransfer: expect.any(String) },
  ])
  expect(carried(sent, asked[0]![1], "pageTransfer")).toBe("<h1>")
  await expect(apps.pageStarter("notes", "1.0.0", "PGgxPg==")).rejects.toThrow()
})

it("reads each app's activity whole or not at all, and stops an app's chats", async () => {
  const { asked, session } = requester([
    {
      apps: [
        {
          appId: "notes",
          packageVersion: "1.0.0",
          digest,
          views: [],
          commands: [],
          conversations: 3,
          running: 1,
        },
        { appId: "maps", packageVersion: "2.0.0", digest, views: [], commands: [] },
      ],
    },
    { requestId: "s1", appId: "notes", stopped: 1 },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.installed()).resolves.toEqual([
    {
      appId: "notes",
      packageVersion: "1.0.0",
      digest,
      views: [],
      commands: [],
      conversations: 3,
      running: 1,
    },
    { appId: "maps", packageVersion: "2.0.0", digest, views: [], commands: [] },
  ])
  await expect(apps.stop("notes", "s1")).resolves.toBe(1)
  expect(asked).toEqual([
    ["apps.installed", {}],
    ["apps.stop", { requestId: "s1", appId: "notes" }],
  ])
})

it("refuses activity and stop answers that are not the documented shape", async () => {
  const { session } = requester([
    {
      apps: [
        {
          appId: "notes",
          packageVersion: "1.0.0",
          digest,
          views: [],
          commands: [],
          conversations: 3,
        },
      ],
    },
    {
      apps: [
        {
          appId: "notes",
          packageVersion: "1.0.0",
          digest,
          views: [],
          commands: [],
          conversations: -1,
          running: 0,
        },
      ],
    },
    { requestId: "s1", appId: "notes", stopped: 1.5 },
    { requestId: "s1", appId: "other", stopped: 1 },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.installed()).rejects.toThrow()
  await expect(apps.installed()).rejects.toThrow()
  await expect(apps.stop("notes", "s1")).rejects.toThrow()
  await expect(apps.stop("notes", "s1")).rejects.toThrow()
})

it("pins and unpins mounted sidebar apps and refuses mismatched mount answers", async () => {
  const { asked, session } = requester([
    {
      requestId: "m1",
      app: {
        appId: "notes",
        packageVersion: "1.0.0",
        digest,
        views: [],
        commands: [],
        mountedSidebar: true,
      },
    },
    {
      requestId: "m2",
      app: { appId: "notes", packageVersion: "1.0.0", digest, views: [], commands: [] },
    },
    {
      requestId: "wrong",
      app: {
        appId: "notes",
        packageVersion: "1.0.0",
        digest,
        views: [],
        commands: [],
        mountedSidebar: true,
      },
    },
    {
      requestId: "m3",
      app: {
        appId: "other",
        packageVersion: "1.0.0",
        digest,
        views: [],
        commands: [],
        mountedSidebar: true,
      },
    },
    {
      requestId: "m4",
      app: { appId: "notes", packageVersion: "1.0.0", digest, views: [], commands: [] },
    },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.setMounted("notes", true, "m1")).resolves.toEqual({
    appId: "notes",
    packageVersion: "1.0.0",
    digest,
    views: [],
    commands: [],
    mountedSidebar: true,
  })
  await expect(apps.setMounted("notes", false, "m2")).resolves.toEqual({
    appId: "notes",
    packageVersion: "1.0.0",
    digest,
    views: [],
    commands: [],
  })
  await expect(apps.setMounted("notes", true, "m3")).rejects.toThrow()
  await expect(apps.setMounted("notes", true, "m3")).rejects.toThrow()
  await expect(apps.setMounted("notes", true, "m4")).rejects.toThrow()
  expect(asked.slice(0, 2)).toEqual([
    ["apps.setMounted", { requestId: "m1", appId: "notes", sidebar: true }],
    ["apps.setMounted", { requestId: "m2", appId: "notes", sidebar: false }],
  ])
})

it("[PLUGIN-006|unit|team-approves-version] approves a version with its bytes, withdraws without them, and blocks a source on their own methods", async () => {
  const { asked, sent, session } = requester([
    { requestId: "a1", changed: true },
    { requestId: "a2", changed: true },
    { requestId: "b1", ended: ["notes"] },
    { requestId: "other", changed: true },
    { requestId: "b2", ended: ["Not An App"] },
  ])
  const apps = createAppsApi(session as never)
  await expect(
    apps.approveVersion("notes", digest, { approved: true, package: pkg }, "a1"),
  ).resolves.toBe(true)
  await expect(
    apps.approveVersion("notes", digest, { approved: false }, "a2"),
  ).resolves.toBe(true)
  await expect(apps.blockSource("example.com", true, "b1")).resolves.toEqual(["notes"])
  await expect(
    apps.approveVersion("notes", digest, { approved: false }, "a3"),
  ).rejects.toThrow()
  await expect(apps.blockSource("example.com", true, "b2")).rejects.toThrow()
  expect(asked.slice(0, 3)).toEqual([
    [
      "apps.approveVersion",
      {
        requestId: "a1",
        appId: "notes",
        digest,
        approved: true,
        transfer: expect.any(String),
      },
    ],
    ["apps.approveVersion", { requestId: "a2", appId: "notes", digest, approved: false }],
    ["apps.blockSource", { requestId: "b1", source: "example.com", blocked: true }],
  ])
  expect(JSON.parse(carried(sent, asked[0]![1], "transfer"))).toEqual(pkg)
})

const entry = {
  appId: "notes",
  name: "notes",
  packageVersion: "1.0.0",
  digest,
  trust: "team",
  requestedCapabilities: ["chats.read"],
  desktop: [],
}

it("[PLUGIN-018|unit|catalogue-read-listed-only] lists what could be added and reads one version, inline or by transfer", async () => {
  const json = Buffer.from(JSON.stringify(pkg))
  const transfer = {
    transferId: randomUUID(),
    size: json.length,
    digest: createHash("sha256").update(json).digest("hex"),
  }
  const { asked, held, session } = requester([
    { entries: [entry] },
    { package: pkg, review },
    { transfer, review },
  ])
  held.set(transfer.transferId, json)
  const apps = createAppsApi(session as never)
  await expect(apps.catalogue()).resolves.toEqual([entry])
  await expect(apps.catalogueRead("notes", digest)).resolves.toEqual({
    package: pkg,
    review,
  })
  await expect(apps.catalogueRead("notes", digest)).resolves.toEqual({
    package: pkg,
    review,
  })
  expect(asked).toEqual([
    ["apps.catalogue", {}],
    ["apps.catalogueRead", { appId: "notes", digest }],
    ["apps.catalogueRead", { appId: "notes", digest }],
  ])
})

it("[PLUGIN-018|unit|catalogue-read-listed-only] refuses a catalogue answer of another shape, app or version", async () => {
  const { session } = requester([
    { entries: [{ ...entry, trust: "local" }] },
    { package: pkg, review: { ...review, appId: "other" } },
    { package: pkg, review: { ...review, digest: "b".repeat(64) } },
    { review },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.catalogue()).rejects.toThrow()
  await expect(apps.catalogueRead("notes", digest)).rejects.toThrow()
  await expect(apps.catalogueRead("notes", digest)).rejects.toThrow()
  await expect(apps.catalogueRead("notes", digest)).rejects.toThrow()
})

it("answers an update installed on its check, or asked again with what is off", async () => {
  const next = { ...review, digest: "b".repeat(64), trust: "team" }
  const app = {
    appId: "notes",
    packageVersion: "1.0.0",
    digest: next.digest,
    views: [],
    commands: [],
  }
  const { asked, session } = requester([
    { requestId: "u1", review: next, app },
    {
      requestId: "u2",
      review: { ...next, trust: "local" },
      turnedOff: ["chats.change"],
      added: ["chats.change"],
    },
    { requestId: "u3", review: next, app },
    { requestId: "u4", review: next, app },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.update(pkg, "u1")).resolves.toEqual({
    kind: "updated",
    app,
    review: next,
  })
  await expect(apps.update(pkg, "u2")).resolves.toEqual({
    kind: "asked",
    review: { ...next, trust: "local" },
    turnedOff: ["chats.change"],
    added: ["chats.change"],
  })
  await expect(
    apps.update(pkg, "u3", { reviewedDigest: next.digest, turnedOff: ["chats.read"] }),
  ).resolves.toEqual({ kind: "updated", app, review: next })
  await apps.update(pkg, "u4", { reviewedDigest: next.digest })
  expect(asked).toEqual([
    ["apps.update", { requestId: "u1", transfer: expect.any(String) }],
    ["apps.update", { requestId: "u2", transfer: expect.any(String) }],
    [
      "apps.update",
      {
        requestId: "u3",
        transfer: expect.any(String),
        reviewedDigest: next.digest,
        turnedOff: ["chats.read"],
      },
    ],
    [
      "apps.update",
      { requestId: "u4", transfer: expect.any(String), reviewedDigest: next.digest },
    ],
  ])
})

it("refuses an update answer that is neither updated nor asked", async () => {
  const next = { ...review, digest: "b".repeat(64) }
  const app = {
    appId: "notes",
    packageVersion: "1.0.0",
    digest: next.digest,
    views: [],
    commands: [],
  }
  const { session } = requester([
    { requestId: "u1", review: next, app, turnedOff: [], added: [] },
    { requestId: "u2", review: next },
    { requestId: "u3", review: next, app: { ...app, digest } },
    { requestId: "u4", review: next, turnedOff: [], added: [] },
    { requestId: "other", review: next, app },
  ])
  const apps = createAppsApi(session as never)
  await expect(apps.update(pkg, "u1")).rejects.toThrow()
  await expect(apps.update(pkg, "u2")).rejects.toThrow()
  await expect(apps.update(pkg, "u3")).rejects.toThrow()
  await expect(
    apps.update(pkg, "u4", { reviewedDigest: next.digest, turnedOff: [] }),
  ).rejects.toThrow()
  await expect(apps.update(pkg, "u5")).rejects.toThrow()
})
