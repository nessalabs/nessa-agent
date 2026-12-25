import { describe, expect, it } from "vitest"
import { clashIn } from "./clash-in"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import {
  partContract,
  refusalFrom,
  type PartWorld,
} from "../../cloud/testing/part-contract"
import type { PublishSource } from "../application/ports"
import type { PublishedPage } from "../model/page"
import type { OverPageChange, PageChange } from "../model/page-change"

export interface PublishWorld extends Pick<
  PartWorld<PageChange>,
  "setWeather" | "passTime" | "refused"
> {
  readonly source: PublishSource
  readonly artifact: ArtifactRef
  readonly pageId: string
  readonly takenName: string
  readonly freeName: string
}

type Pressed<C> = C extends unknown ? Omit<C, "pageId" | "over"> : never

export function publishContract(
  name: string,
  make: (artifact: "published" | "unpublished" | "shared" | "clashing") => PublishWorld,
) {
  const pageOf = async ({ source, artifact }: PublishWorld): Promise<PublishedPage> => {
    const standing = await source.standing(artifact)
    if (standing.kind !== "page") throw new Error("The world has no published page")
    return standing.page
  }
  let press = 0
  const nextId = () => `press-${(press += 1)}`
  const change = async (world: PublishWorld, pressed: Pressed<OverPageChange>) => {
    const { pageId, change: over } = await pageOf(world)
    await world.source.change(nextId(), { ...pressed, pageId, over } as OverPageChange)
  }
  const peopleOf = async (world: PublishWorld) =>
    (await world.source.people((await pageOf(world)).pageId)).items

  partContract<PageChange>(name, () => {
    const world = make("published")
    return {
      part: world.source,
      read: async () => (await peopleOf(world)).map((each) => each.email),
      change: {
        kind: "invite",
        pageId: world.pageId,
        email: "ana@example.com",
        role: "edit",
      },
      other: {
        kind: "invite",
        pageId: world.pageId,
        email: "leo@example.com",
        role: "view",
      },
      setWeather: world.setWeather,
      passTime: world.passTime,
      ...(world.refused ? { refused: world.refused } : {}),
      changeElsewhere: () =>
        world.source.change("elsewhere-1", {
          kind: "invite",
          pageId: world.pageId,
          email: "zoe@example.com",
          role: "view",
        }),
    }
  })

  describe(`${name} keeps what publishing promises`, () => {
    it.each(["public", "link", "private"] as const)(
      "[CLOUDUI-010|test|first-publish] publishing gives a %s page of the offered version",
      async (access) => {
        const { source, artifact, freeName } = make("unpublished")
        const standing = await source.standing(artifact)
        if (standing.kind !== "no_page") throw new Error("Already published")
        const { offer } = standing
        await source.change(nextId(), {
          kind: "publish",
          artifact,
          version: offer.version,
          to: access === "public" ? { access, name: freeName } : { access },
          rules: offer.rules,
        })
        const after = await source.standing(artifact)
        if (after.kind !== "page") throw new Error("Not published")
        expect(after.page).toMatchObject({
          state: "live",
          access,
          liveVersion: offer.version,
          serversCanRead: access === "public",
        })
        expect(after.page.url.includes(freeName)).toBe(access === "public")
        expect(after.page.together.anyone).toBe(
          access === "private" ? undefined : offer.rules.anyone,
        )
        expect(after.page.link !== undefined).toBe(access === "link")
      },
    )

    it("[CLOUDUI-010|test|taken-address] an address someone has is refused, and nothing is published", async () => {
      const { source, artifact, takenName } = make("unpublished")
      const standing = await source.standing(artifact)
      if (standing.kind !== "no_page") throw new Error("Already published")
      const { offer } = standing
      const publishing = source.change(nextId(), {
        kind: "publish",
        artifact,
        version: offer.version,
        to: { access: "public", name: takenName },
        rules: offer.rules,
      })
      expect(await refusalFrom(publishing)).toEqual({ kind: "address_taken" })
      expect(await source.standing(artifact)).toEqual(standing)
    })

    it("[CLOUDUI-010|test|stale-page] a change over an older page is refused and changes nothing", async () => {
      const world = make("published")
      const { source } = world
      const seen = await pageOf(world)
      await change(world, {
        kind: "set_options",
        options: { ...seen.options, copies: !seen.options.copies },
      })
      const now = await pageOf(world)
      const { pageId, change: over } = seen
      const taking = source.change(nextId(), { kind: "take_down", pageId, over })
      expect((await refusalFrom(taking)).kind).toBe("changed_since")
      expect(await pageOf(world)).toEqual(now)
    })

    it("[CLOUDUI-010|test|stale-parts] together and each person have their own change", async () => {
      const world = make("published")
      const { source, pageId } = world
      const { change: over, together } = await pageOf(world)
      const stop = {
        kind: "set_together",
        pageId,
        on: false,
        overTogether: together.change,
      } as const
      await source.change(nextId(), stop)
      expect((await refusalFrom(source.change(nextId(), stop))).kind).toBe(
        "changed_since",
      )
      expect((await pageOf(world)).change).toBe(over)
      const person = (await peopleOf(world)).find((each) => each.role === "edit")
      if (!person) throw new Error("The world has nobody who edits")
      const over1 = { pageId, personId: person.personId, overPerson: person.revision }
      await source.change(nextId(), { kind: "set_role", role: "view", ...over1 })
      const removing = source.change(nextId(), { kind: "remove_person", ...over1 })
      expect((await refusalFrom(removing)).kind).toBe("changed_since")
      expect((await peopleOf(world)).map((each) => each.personId)).toContain(
        person.personId,
      )
    })

    it("[CLOUDUI-007|test|going-private] going private keeps the people on the list and no one else", async () => {
      const world = make("published")
      const before = await peopleOf(world)
      const live = await pageOf(world)
      expect(live.together.anyone).toBeDefined()
      await change(world, { kind: "make_private" })
      const page = await pageOf(world)
      expect(page).toMatchObject({ access: "private", serversCanRead: false })
      expect(page.url).toMatch(/^https:\/\/nessa\.page\/p\/[^#]+#[a-z0-9-]+$/)
      expect(page.together.anyone).toBeUndefined()
      expect(page.options.searchable).toBe(false)
      expect(page.url).not.toBe(live.url)
      expect(await peopleOf(world)).toEqual(before)
      const again = change(world, { kind: "make_private" })
      expect(await refusalFrom(again)).toEqual({ kind: "not_allowed" })
    })

    it("[CLOUDUI-007|test|shared-content] an app with shared content says it stays as it is, and is refused", async () => {
      const world = make("shared")
      const before = await pageOf(world)
      expect(before.accessFixed).toBe("shared_content")
      const other =
        before.access === "public"
          ? ({ kind: "make_private" } as const)
          : ({ kind: "make_public", name: world.freeName } as const)
      expect(await refusalFrom(change(world, other))).toEqual({
        kind: "shared_content_stays",
      })
      expect(await pageOf(world)).toEqual(before)
      expect((await pageOf(make("published"))).accessFixed).toBeUndefined()
    })

    it("[CLOUDUI-007|test|other-mode] the page stays up in its new mode with only the version people see", async () => {
      const world = make("published")
      const { source, pageId } = world
      const live = await pageOf(world)
      const old = (await source.releases(pageId)).releases
      expect(old.length).toBeGreaterThan(1)
      await change(world, { kind: "make_private" })
      const page = await pageOf(world)
      expect(page).toMatchObject({ state: "live", liveVersion: live.liveVersion })
      expect(page.draft).toBeUndefined()
      const { releases } = await source.releases(pageId)
      expect(releases.map((each) => each.releaseId)).toEqual([page.releaseId])
      expect(old.map((each) => each.releaseId)).not.toContain(page.releaseId)
      const open = { kind: "make_public", name: world.freeName } as const
      await change(world, open)
      const { url } = await pageOf(world)
      await change(world, { kind: "make_private" })
      await change(world, open)
      expect((await pageOf(world)).url).toBe(url)
    })

    it("[CLOUDUI-007|test|going-public] going public opens the page to anyone who has the link", async () => {
      const world = make("published")
      await change(world, { kind: "make_private" })
      await change(world, { kind: "make_public", name: world.freeName })
      const page = await pageOf(world)
      expect(page).toMatchObject({ access: "public", serversCanRead: true })
      expect(page.together.anyone).toBe("view")
      expect(page.url).toContain(world.freeName)
    })

    it("[CLOUDUI-007|test|by-link] a page opens by a link of its own, which can be made anew and ends with the choice", async () => {
      const world = make("published")
      const { copies } = (await pageOf(world)).options
      await change(world, { kind: "make_link_only" })
      const page = await pageOf(world)
      expect(page).toMatchObject({
        access: "link",
        serversCanRead: false,
        options: { copies, searchable: false },
      })
      expect(page.together.anyone).toBe("view")
      expect(page.link?.startsWith(page.url)).toBe(true)
      expect(await refusalFrom(change(world, { kind: "make_link_only" }))).toEqual({
        kind: "not_allowed",
      })
      await change(world, { kind: "renew_link" })
      const renewed = await pageOf(world)
      expect(renewed).toMatchObject({ access: "link", url: page.url })
      expect(renewed.link).not.toBe(page.link)
      expect(renewed.releaseId).toBe(page.releaseId)
      await change(world, { kind: "make_private" })
      expect((await pageOf(world)).link).toBeUndefined()
      expect(await refusalFrom(change(world, { kind: "renew_link" }))).toEqual({
        kind: "not_allowed",
      })
    })

    it("[CLOUDUI-009|test|published-among] says which of the artifacts asked for are published", async () => {
      const world = make("published")
      const { artifact, source } = world
      const unknown = { ...artifact, artifactId: "0".repeat(32) }
      const { pageId, url } = await pageOf(world)
      expect([...(await source.publishedAmong([artifact, unknown]))]).toEqual([
        [artifactRefKey(artifact), { pageId, url }],
      ])
      await change(world, { kind: "take_down" })
      expect((await source.publishedAmong([artifact])).size).toBe(0)
    })

    it("[CLOUDUI-010|test|visit-span] visits have one row for each day asked for", async () => {
      const { source, pageId } = make("published")
      for (const span of [7, 30] as const) {
        const days = (await source.visits(pageId, span)).map((each) => each.day)
        expect(new Set(days).size).toBe(span)
        expect(days).toEqual([...days].sort().reverse())
      }
    })

    it("[CLOUDUI-007|test|private-stays-private] a private page takes no one by link and no search", async () => {
      const world = make("published")
      await change(world, { kind: "make_private" })
      const page = await pageOf(world)
      const { pageId, together } = page
      const anyone = world.source.change(nextId(), {
        kind: "set_together",
        pageId,
        on: true,
        anyone: "edit",
        overTogether: together.change,
      })
      expect(await refusalFrom(anyone)).toEqual({ kind: "not_allowed" })
      const searchable = change(world, {
        kind: "set_options",
        options: { ...page.options, searchable: true },
      })
      expect(await refusalFrom(searchable)).toEqual({ kind: "not_allowed" })
      expect(await pageOf(world)).toEqual(page)
    })

    it("[CLOUDUI-010|test|down-and-back] a page taken down keeps its address and can come back", async () => {
      const world = make("published")
      const live = await pageOf(world)
      await change(world, { kind: "take_down" })
      const down = await pageOf(world)
      expect(down).toMatchObject({ state: "down", url: live.url })
      await change(world, { kind: "update", version: down.liveVersion ?? 0 })
      expect(await pageOf(world)).toMatchObject({ state: "live", url: live.url })
    })

    it("[CLOUDUI-010|test|down-and-back] a page taken down still names the release people saw last", async () => {
      const world = make("published")
      const { releaseId, liveVersion } = await pageOf(world)
      if (releaseId === undefined) throw new Error("The page has no release")
      await change(world, { kind: "take_down" })
      expect((await pageOf(world)).releaseId).toBe(releaseId)
      await change(world, { kind: "make_live", releaseId })
      expect(await pageOf(world)).toMatchObject({ state: "live", releaseId, liveVersion })
    })

    it("[CLOUDUI-010|test|down-other-mode] a page taken down is up again in the mode it is changed to", async () => {
      const world = make("published")
      await change(world, { kind: "take_down" })
      await change(world, { kind: "make_private" })
      expect(await pageOf(world)).toMatchObject({ state: "live", access: "private" })
      await change(world, { kind: "take_down" })
      await change(world, { kind: "make_public", name: "trip-again" })
      expect(await pageOf(world)).toMatchObject({ state: "live", access: "public" })
      const [place] = await world.source.publishedAmong([world.artifact])
      expect(place?.[1].url).toBe((await pageOf(world)).url)
    })

    it("[CLOUDUI-010|test|deleted-page] a deleted page is gone and its artifact can be published", async () => {
      const world = make("published")
      const { pageId } = await pageOf(world)
      await change(world, { kind: "delete" })
      expect(await refusalFrom(world.source.page(pageId))).toEqual({ kind: "gone" })
      const standing = await world.source.standing(world.artifact)
      if (standing.kind !== "no_page") throw new Error("The page is still there")
      const { offer } = standing
      await world.source.change(nextId(), {
        kind: "publish",
        artifact: world.artifact,
        version: offer.version,
        to: { access: "public", name: world.freeName },
        rules: offer.rules,
      })
      expect((await pageOf(world)).url).toContain(world.freeName)
    })

    it("[CLOUDUI-010|test|go-back] going back to a release keeps every release", async () => {
      const world = make("published")
      const { pageId } = await pageOf(world)
      const { releases } = await world.source.releases(pageId)
      const older = releases.find((each) => !each.live)
      if (!older) throw new Error("The world has one release")
      await change(world, { kind: "make_live", releaseId: older.releaseId })
      expect(await pageOf(world)).toMatchObject({
        releaseId: older.releaseId,
        liveVersion: older.version,
      })
      const after = (await world.source.releases(pageId)).releases
      expect(after).toEqual(
        releases.map((each) => ({
          ...each,
          live: each.releaseId === older.releaseId,
        })),
      )
    })

    it("[BUILDUI-005|test|copy-opens] a copy is one new artifact, however often it is asked for", async () => {
      const world = make("published")
      const { source, artifact } = world
      const { url, options } = await pageOf(world)
      if (!options.copies)
        await change(world, {
          kind: "set_options",
          options: { ...options, copies: true },
        })
      const before = await pageOf(world)
      const id = nextId()
      const copy = await source.bring(id, { kind: "copy", url, place: {} })
      expect(copy.artifact.artifactId).not.toBe(artifact.artifactId)
      expect(await source.bring(id, { kind: "copy", url, place: {} })).toEqual(copy)
      expect(await pageOf(world)).toEqual(before)
      const second = await source.bring(nextId(), { kind: "copy", url, place: {} })
      expect(second.artifact).not.toEqual(copy.artifact)
    })

    it("[BUILDUI-005|test|copies-off] nothing is copied when the owner does not allow it, or from a private page", async () => {
      const world = make("published")
      const { source } = world
      const { url, options } = await pageOf(world)
      await change(world, { kind: "set_options", options: { ...options, copies: false } })
      const refused = source.bring(nextId(), { kind: "copy", url, place: {} })
      expect(await refusalFrom(refused)).toEqual({ kind: "copies_off" })
      await change(world, { kind: "make_private" })
      const { url: privateUrl } = await pageOf(world)
      const hidden = source.bring(nextId(), { kind: "copy", url: privateUrl, place: {} })
      expect(await refusalFrom(hidden)).toEqual({ kind: "gone" })
    })

    it("[BUILDUI-005|test|get-app] the version people see comes to the artifact that is already here", async () => {
      const world = make("published")
      const { source, artifact, pageId } = world
      const { access } = await pageOf(world)
      const live = await source.bring(nextId(), { kind: "live", pageId, access })
      expect(live).toEqual({ artifact, version: (await pageOf(world)).liveVersion })
    })

    it("[BUILDUI-005|test|get-app-access-seen] an app is not brought from a page that went public or private since it was shown", async () => {
      const world = make("published")
      const { source, pageId } = world
      const { access: seen } = await pageOf(world)
      await change(
        world,
        seen === "public"
          ? { kind: "make_private" }
          : { kind: "make_public", name: world.freeName },
      )
      const late = source.bring(nextId(), { kind: "live", pageId, access: seen })
      expect(await refusalFrom(late)).toEqual({ kind: "changed_since" })
      const { access } = await pageOf(world)
      const live = await source.bring(nextId(), { kind: "live", pageId, access })
      expect(live.artifact).toEqual(world.artifact)
    })

    it("[BUILDUI-001|test|draft-has-live] a draft has the live version until another one goes live, and then cannot be published", async () => {
      const world = make("published")
      const { source, artifact, pageId } = world
      const { liveVersion: version = 0 } = await pageOf(world)
      await source.change(nextId(), { kind: "publish_draft", pageId, artifact, version })
      const { draft } = await pageOf(world)
      if (!draft) throw new Error("No draft")
      expect(draft.hasLive).toBe(true)
      const { releases } = await source.releases(pageId)
      const other = releases.find((each) => !each.live)
      if (!other) throw new Error("The world has one release")
      await change(world, { kind: "make_live", releaseId: other.releaseId })
      expect((await pageOf(world)).draft?.hasLive).toBe(false)
      const late = change(world, { kind: "make_live", releaseId: draft.releaseId })
      expect((await refusalFrom(late)).kind).toBe("changed_since")
    })

    it("[BUILDUI-001|test|draft-closed] a draft that was closed does not go live, also from a window that still shows it", async () => {
      const world = make("published")
      const { source, artifact, pageId } = world
      const { liveVersion: version = 0, change: over } = await pageOf(world)
      await source.change(nextId(), { kind: "publish_draft", pageId, artifact, version })
      const { draft } = await pageOf(world)
      if (!draft) throw new Error("No draft")
      const { releaseId } = draft
      await source.change(nextId(), { kind: "close_draft", pageId, releaseId })
      const late = {
        kind: "make_live",
        pageId,
        releaseId,
        over,
        fromDraft: true,
      } as const
      expect((await refusalFrom(source.change(nextId(), late))).kind).toBe(
        "changed_since",
      )
      expect((await pageOf(world)).liveVersion).toBe(version)
    })

    it("[BUILDUI-001|test|merge-over-clash] a merge is for the clash that was seen, and its number moves", async () => {
      const { source, pageId } = make("clashing")
      const clash = await clashIn(source, pageId)
      if (!clash) throw new Error("The world has no clash")
      const { ready, change: over, access } = await source.page(pageId)
      const update = {
        kind: "update",
        pageId,
        version: ready?.version ?? 0,
        over,
      } as const
      expect((await refusalFrom(source.change(nextId(), update))).kind).toBe(
        "changed_since",
      )
      const merge = { kind: "merge", pageId, overClash: clash.change, access } as const
      await source.change(nextId(), merge)
      expect((await clashIn(source, pageId))?.change).not.toBe(clash.change)
      expect((await refusalFrom(source.change(nextId(), merge))).kind).toBe(
        "changed_since",
      )
    })

    it("[BUILDUI-001|test|merge-access-seen] a merge from a page shown with another access is refused and starts nothing", async () => {
      const { source, pageId } = make("clashing")
      const clash = await clashIn(source, pageId)
      if (!clash) throw new Error("The world has no clash")
      const { access } = await source.page(pageId)
      const late = source.change(nextId(), {
        kind: "merge",
        pageId,
        overClash: clash.change,
        access: access === "public" ? "private" : "public",
      })
      expect(await refusalFrom(late)).toEqual({ kind: "changed_since" })
      expect(await clashIn(source, pageId)).toEqual(clash)
    })
  })
}
