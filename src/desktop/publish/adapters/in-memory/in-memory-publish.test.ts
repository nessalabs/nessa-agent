import { describe, expect, it } from "vitest"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../../cloud/adapters/in-memory/sample-cloud"
import { refusalFrom } from "../../../cloud/testing/part-contract"
import { standInWorld } from "../../../cloud/testing/stand-in-world"
import { tripArtifacts } from "../../../workspace/sample"
import { publishContract } from "../../testing/publish-contract"

const trip = { gatewayId: "local", artifactId: tripArtifacts.trip }
const pageId = "page-trip-planner"

function worldOf(name: string) {
  const world = standInWorld()
  const scene = sampleCloudScene(`?cloud=${name}`)
  const source = scene && sampleCloud(scene, world.ports).publish
  if (!source) throw new Error(`${name} has no publishing`)
  return { ...world, source }
}

const worlds = {
  published: "app-unused",
  unpublished: "publish-new",
  shared: "publish-live",
}

publishContract("the publishing stand-in", (artifact) => ({
  ...worldOf(worlds[artifact]),
  artifact: trip,
  pageId,
  takenName: "lisbon-notes",
  freeName: "lisbon-with-friends",
}))

describe("the publishing stand-in", () => {
  it("[CLOUDUI-008|test|page-limit] publishes up to the limit, and says what the limit is", async () => {
    const { source } = worldOf("limits-reached")
    const stopped = { kind: "limit_reached", limit: "published_pages", most: 10 }
    const standing = await source.standing(trip)
    if (standing.kind !== "no_page") throw new Error("Already published")
    expect(standing.stopped).toEqual(stopped)
    const { offer } = standing
    const publish = {
      kind: "publish",
      artifact: trip,
      version: offer.version,
      to: { access: "public", name: offer.address.suggested },
      rules: offer.rules,
    } as const
    expect(await refusalFrom(source.change("press-1", publish))).toEqual(stopped)
    const [first] = (await source.pages()).pages
    if (!first) throw new Error("No pages")
    await source.change("press-2", {
      kind: "take_down",
      pageId: first.pageId,
      over: first.change,
    })
    expect(await refusalFrom(source.change("press-3", publish))).toEqual(stopped)
    const { pageId } = first
    const over = first.change + 1
    await source.change("press-4", { kind: "update", pageId, version: 1, over })
    expect((await source.page(pageId)).state).toBe("live")
    await source.change("press-5", { kind: "delete", pageId, over: over + 1 })
    await source.change("press-6", publish)
    expect((await source.standing(trip)).kind).toBe("page")
  })

  it("[CLOUDUI-010|test|two-versions] an update waits until both changes are together", async () => {
    const { source, passTime } = worldOf("build-merge")
    const page = await source.page(pageId)
    expect(page).toMatchObject({ releaseId: "trip-planner-4", ready: { version: 4 } })
    expect(page.liveVersion).toBeUndefined()
    const update = { kind: "update", pageId, version: 4, over: page.change } as const
    expect(await refusalFrom(source.change("press-1", update))).toEqual({
      kind: "changed_since",
    })
    let heard = 0
    source.follow(() => (heard += 1))
    await source.change("press-2", { kind: "merge", pageId })
    expect((await source.clash(pageId))?.merge).toEqual({ kind: "merging" })
    passTime()
    expect(heard).toBe(2)
    expect((await source.clash(pageId))?.merge).toEqual({ kind: "merged", version: 5 })
    const { change: over } = await source.page(pageId)
    await source.change("press-3", { kind: "update", pageId, version: 5, over })
    expect(await source.page(pageId)).toMatchObject({ liveVersion: 5 })
    expect(await source.clash(pageId)).toBeNull()
  })

  it("[CLOUDUI-010|test|builder] a builder publishes versions and changes nothing else", async () => {
    const { source } = worldOf("build-member")
    const { change: over } = await source.page(pageId)
    const deleting = source.change("press-1", { kind: "delete", pageId, over })
    expect(await refusalFrom(deleting)).toEqual({ kind: "not_allowed" })
    await source.change("press-2", { kind: "update", pageId, version: 4, over })
    expect((await source.page(pageId)).liveVersion).toBe(4)
  })

  it("[CLOUDUI-010|test|draft] a draft is replaced, made live or closed", async () => {
    const { source } = worldOf("build-draft")
    const draftOf = async () => (await source.page(pageId)).draft
    const first = await draftOf()
    if (!first) throw new Error("No draft")
    const late = { kind: "publish_draft", pageId, artifact: trip, version: 4 } as const
    expect((await refusalFrom(source.change("press-1", late))).kind).toBe("changed_since")
    await source.change("press-2", { ...late, replaces: first.releaseId })
    const second = await draftOf()
    if (!second) throw new Error("No draft")
    expect(second.releaseId).not.toBe(first.releaseId)
    const { change: over } = await source.page(pageId)
    const live = { kind: "make_live", pageId, releaseId: second.releaseId, over } as const
    await source.change("press-3", live)
    expect(await source.page(pageId)).toMatchObject({
      releaseId: second.releaseId,
      liveVersion: 4,
    })
    expect(await draftOf()).toBeUndefined()
  })

  it("[CLOUDUI-010|test|draft-checks] a draft holds the newest version and waits for a merge", async () => {
    const { source, passTime } = worldOf("build-merge")
    const draft = { kind: "publish_draft", pageId, artifact: trip, version: 4 } as const
    const unknown = source.change("press-1", { ...draft, version: 99 })
    expect(await refusalFrom(unknown)).toEqual({ kind: "gone" })
    await source.change("press-2", draft)
    const page = await source.page(pageId)
    if (!page.draft) throw new Error("No draft")
    const live = source.change("press-3", {
      kind: "make_live",
      pageId,
      releaseId: page.draft.releaseId,
      over: page.change,
    })
    expect((await refusalFrom(live)).kind).toBe("changed_since")
    expect((await source.clash(pageId))?.merge.kind).toBe("not_started")
    await source.change("press-4", { kind: "merge", pageId })
    passTime()
    expect((await source.clash(pageId))?.merge.kind).toBe("merged")
    const old = source.change("press-5", {
      kind: "make_live",
      pageId,
      releaseId: page.draft.releaseId,
      over: page.change,
    })
    expect((await refusalFrom(old)).kind).toBe("changed_since")
  })

  it("[CLOUDUI-010|test|clash-stays] putting the same version back up does not settle a clash", async () => {
    const { source } = worldOf("build-merge")
    const { releaseId = "", change: over } = await source.page(pageId)
    await source.change("press-1", { kind: "take_down", pageId, over })
    const up = { kind: "make_live", pageId, releaseId, over: over + 1 } as const
    await source.change("press-2", up)
    expect((await source.clash(pageId))?.merge.kind).toBe("not_started")
  })

  it("[CLOUDUI-007|test|paused-mode] a page cannot change its mode while publishing is paused", async () => {
    const { source } = worldOf("limits-paused")
    const [page] = (await source.pages()).pages
    if (!page) throw new Error("No pages")
    const { pageId, change: over } = page
    const moved = source.change("press-1", { kind: "make_private", pageId, over })
    expect(await refusalFrom(moved)).toEqual({ kind: "paused" })
    expect((await source.page(pageId)).access).toBe("public")
  })

  it("[CLOUDUI-007|test|servers-read] servers read a private page only when the owner lets them", async () => {
    const { source } = worldOf("page-private")
    expect((await source.page(pageId)).serversCanRead).toBe(false)
    const reading = { kind: "let_servers_read", pageId, understood: true } as const
    await source.change("press-1", { ...reading, on: true })
    expect((await source.page(pageId)).serversCanRead).toBe(true)
    await source.change("press-2", { ...reading, on: false })
    expect((await source.page(pageId)).serversCanRead).toBe(false)
  })
})
