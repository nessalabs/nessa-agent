import { describe, expect, it } from "vitest"
import { createDesktopDependencies } from "../../../dependencies"
import { sampleWorkspace, sampleWorkspaceFor } from "../../../sample-workspace"
import { sampleTrips, tripArtifacts } from "../../../workspace/sample"
import { placeOfArtifact } from "../../model/copies"
import type { CloudSources } from "../../ui/cloud-sources"
import { refusalFrom } from "../../testing/part-contract"
import { testNow } from "../../testing/stand-in-world"
import { sampleRecoveryCode } from "./in-memory-account-key"
import {
  sampleCloud,
  sampleCloudScene,
  sampleCloudScenes,
  sampleCloudWeathers,
} from "./sample-cloud"

const inMock = [
  "publish-chat",
  "publish-new",
  "publish-live",
  "publish-update",
  "publish-versions",
  "publish-down",
  "publish-agent",
  "publish-sign-in",
  "people-list",
  "people-history",
  "doc-live",
  "doc-share",
  "build-builders",
  "build-draft",
  "build-merge",
  "limits-usage",
  "limits-reached",
  "limits-paused",
  "limits-paused-everyone",
  "limits-paid",
  "page-general",
  "page-delete",
  "page-visits",
  "page-doc",
  "library-all",
  "library-published",
  "library-synced",
  "library-asleep",
  "library-copy",
  "library-offer",
  "library-password",
  "library-new-computer",
  "library-approve",
]

const here = (artifactId: string) => ({ gatewayId: "local", artifactId })
const trip = here(tripArtifacts.trip)

function sourcesOf(query: string): Required<Omit<CloudSources, "on">> {
  const scene = sampleCloudScene(`?cloud=${query}`)
  if (!scene) throw new Error("No scene")
  const { publish, copies, accountKey, usage, vaultHere } = sampleCloud(scene, {
    now: () => testNow,
    after: (_ms, run) => {
      run()
      return () => {}
    },
  })
  if (!publish || !copies || !accountKey || !usage || !vaultHere)
    throw new Error("A part is missing")
  return { publish, copies, accountKey, usage, vaultHere }
}

describe("the sample window's cloud", () => {
  it("[CLOUDUI-006|test|mock-scenes] has every cloud state of the mock", () => {
    expect(sampleCloudScenes).toEqual(expect.arrayContaining(inMock))
  })

  it.each(sampleCloudScenes)(
    "[CLOUDUI-006|test|scene-opens] opens %s with every part read",
    async (name) => {
      const sample = sampleWorkspaceFor(`?cloud=${name}`)
      const { cloud, workspace } = createDesktopDependencies({ sample })
      const { sessions } = await workspace.index()
      expect(sessions.map((each) => each.id)).toContain("trip-planner")
      if (!cloud?.publish || !cloud.copies || !cloud.accountKey || !cloud.usage)
        throw new Error("A part is missing")
      const { pages } = await cloud.publish.pages("local")
      for (const { pageId } of pages) {
        await cloud.publish.releases(pageId)
        await cloud.publish.people(pageId)
        await cloud.publish.building(await cloud.publish.page(pageId))
        await cloud.publish.visits(pageId, 30)
        await cloud.publish.contentCopies(pageId)
      }
      await cloud.publish.standing(trip)
      const copies = cloud.copies.standing()
      if (name === "account-not-yours")
        await expect(copies).rejects.toMatchObject({
          refusal: { kind: "not_your_account" },
        })
      else await copies
      await cloud.accountKey.standing()
      const { publishedPages } = await cloud.usage.usage("sam")
      expect(publishedPages.used).toBe(pages.length)
    },
  )

  it.each([
    ["publish-new", { kind: "no_page", offer: { version: 3 } }],
    ["publish-live", { kind: "page", page: { liveVersion: 3, badge: true } }],
    ["publish-update", { page: { liveVersion: 3, ready: { version: 4 } } }],
    ["publish-down", { page: { state: "down" } }],
    ["publish-sign-in", { stopped: { kind: "signed_out" } }],
    ["limits-paused", { stopped: { kind: "paused" } }],
    ["limits-paused-everyone", { stopped: { kind: "paused", forEveryone: true } }],
    ["limits-reached", { stopped: { kind: "limit_reached", most: 10 } }],
    ["limits-paid", { page: { badge: false } }],
    ["page-private", { page: { access: "private" } }],
    ["build-member", { page: { yourRole: "build" } }],
  ])("[CLOUDUI-006|test|trip-standing] %s shows its state", async (name, standing) => {
    expect(await sourcesOf(name).publish.standing(trip)).toMatchObject(standing)
  })

  it.each([
    ["library-offer", "none"],
    ["library-new-computer", "locked"],
    ["library-offer-help", "none"],
    ["library-new-computer-help", "locked"],
    ["library-asking", "waiting"],
    ["library-approve", "open"],
  ])("[CLOUDUI-006|test|key-standing] %s has its key %s", async (name, kind) => {
    expect((await sourcesOf(name).accountKey.standing()).kind).toBe(kind)
  })

  it("[CLOUDUI-006|test|real-versions] publishes only artifact versions the window holds", async () => {
    for (const name of sampleCloudScenes) {
      const { tripVersions } = sampleCloudScene(`?cloud=${name}`) ?? { tripVersions: 0 }
      const held = sampleTrips(tripVersions).artifacts.find(
        (each) => each.file.artifactId === tripArtifacts.trip,
      )
      expect(1 + (held?.edits?.length ?? 0), name).toBe(tripVersions)
      const standing = await sourcesOf(name).publish.standing(trip)
      const version =
        standing.kind === "page"
          ? (standing.page.ready?.version ?? standing.page.liveVersion)
          : standing.offer.version
      expect(version, name).toBe(tripVersions)
      const { rows } = await sourcesOf(name).copies.rows("local")
      const copy = rows.find((row) => row.artifactId === tripArtifacts.trip)
      if (copy) expect(copy.version, name).toBe(tripVersions)
    }
  })

  it("[CLOUDUI-009|test|one-place] an artifact is published, synced or only here", async () => {
    const { publish, copies } = sourcesOf("library-all")
    const refs = [tripArtifacts.trip, tripArtifacts.duel, "unknown"].map(here)
    const states = await copies.statesOf(refs)
    const published = await publish.publishedAmong(refs)
    const places = refs.map((each) => placeOfArtifact(each, published, states))
    expect(places).toEqual(["published", "published", "only_here"])
    const unpublished = refs.map((each) => placeOfArtifact(each, new Map(), states))
    expect(unpublished).toEqual(["synced", "only_here", "only_here"])
    const down = sourcesOf("publish-down").publish
    const left = await down.publishedAmong(refs)
    expect(placeOfArtifact(trip, left, states)).toBe("synced")
  })

  it.each([
    ["offline", "offline"],
    ["absent", "not_available"],
    ["malformed", "malformed"],
    ["lost", "unanswered"],
    ["outage", "unavailable"],
    ["refused", "paused"],
  ])("[CLOUDUI-005|test|window-weather] every part meets %s", async (weather, kind) => {
    const { publish, copies, accountKey, usage } = sourcesOf(
      `library-all&cloudWeather=${weather}`,
    )
    const reads = [
      publish.pages("local"),
      copies.standing(),
      accountKey.standing(),
      usage.usage("sam"),
    ]
    const refusals = await Promise.all(reads.map(refusalFrom))
    expect(refusals.map((each) => each.kind)).toEqual([kind, kind, kind, kind])
  })

  it("[CLOUDUI-011|test|key-opens-copies] a new computer opens copies once it has the key", async () => {
    const { accountKey, copies } = sourcesOf("library-new-computer")
    const [row] = (await copies.rows("mac-mini")).rows
    if (!row) throw new Error("No copies")
    expect(await refusalFrom(copies.open(row))).toEqual({ kind: "locked" })
    let heard = 0
    copies.follow(() => (heard += 1))
    const code = { kind: "use_recovery_code", code: sampleRecoveryCode } as const
    await accountKey.change("press-1", code)
    expect(heard).toBe(1)
    expect((await copies.open(row)).row).toEqual(row)
  })

  it("[CLOUDUI-011|test|copies-need-a-key] copying starts only once there is a key", async () => {
    const { accountKey, copies } = sourcesOf("library-offer")
    const keep = { kind: "keep_all", on: true } as const
    expect(await refusalFrom(copies.change("press-1", keep))).toEqual({ kind: "locked" })
    await accountKey.change("press-2", { kind: "create" })
    await copies.change("press-3", keep)
    expect((await copies.standing()).state).toBe("up_to_date")
  })

  it("[CLOUDUI-008|test|usage-follows] usage is told when what it counts changes", async () => {
    const { copies, usage } = sourcesOf("limits-usage")
    let heard = 0
    const stop = usage.follow(() => (heard += 1))
    expect((await usage.usage("sam")).storedBytes.used).toBeGreaterThan(0)
    await copies.change("press-1", { kind: "keep_all", on: false })
    expect(heard).toBe(1)
    expect((await usage.usage("sam")).storedBytes.used).toBe(0)
    stop()
    await copies.change("press-2", { kind: "keep_all", on: true })
    expect(heard).toBe(1)
  })

  it("[CLOUDUI-006|test|unknown-scene] refuses a name it does not have", () => {
    for (const name of ["nothing", "toString", "__proto__"])
      expect(() => sampleWorkspaceFor(`?cloud=${name}`)).toThrow(/No sample is named/)
    expect(() => sampleWorkspaceFor("?cloud=library-all&cloudWeather=hail")).toThrow(
      /cloudWeather=hail/,
    )
    expect(sampleCloudWeathers).toContain("slow")
  })

  it("[CLOUDUI-006|test|no-scene] is absent from a window that names no scene", async () => {
    const { cloud, workspace } = createDesktopDependencies({ sample: sampleWorkspace })
    expect(cloud).toBeUndefined()
    const { sessions } = await workspace.index()
    expect(sessions.map((each) => each.id)).not.toContain("trip-planner")
  })
})
