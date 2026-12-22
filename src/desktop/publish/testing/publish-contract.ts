import { describe, expect, it } from "vitest"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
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
  "setWeather" | "passTime"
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
  make: (artifact: "published" | "unpublished") => PublishWorld,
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
    (await world.source.people((await pageOf(world)).pageId)).people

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
    }
  })

  describe(`${name} keeps what publishing promises`, () => {
    it.each(["public", "private"] as const)(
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
          access === "public" ? offer.rules.anyone : undefined,
        )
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
      const over1 = { pageId, personId: person.personId, overPerson: person.change }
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
      expect(page.together.anyone).toBeUndefined()
      expect(page.options.searchable).toBe(false)
      expect(page.url).not.toBe(live.url)
      expect(await peopleOf(world)).toEqual(before)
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
      await refusalFrom(anyone)
      await refusalFrom(
        change(world, {
          kind: "set_options",
          options: { ...page.options, searchable: true },
        }),
      )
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

    it("[CLOUDUI-010|test|deleted-page] a deleted page is gone and its artifact can be published", async () => {
      const world = make("published")
      const { pageId } = await pageOf(world)
      await change(world, { kind: "delete" })
      expect(await refusalFrom(world.source.page(pageId))).toEqual({ kind: "gone" })
      expect((await world.source.standing(world.artifact)).kind).toBe("no_page")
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
  })
}
