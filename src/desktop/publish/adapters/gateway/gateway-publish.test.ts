import { CallFailed, NessaRpcError, PageErrorCode, Refusal } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import { clashIn } from "../../testing/clash-in"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../../cloud/adapters/in-memory/sample-cloud"
import { standInWorld, testNow } from "../../../cloud/testing/stand-in-world"
import { artifactRefKey } from "../../../cloud/model/artifact-ref"
import { CloudRefused, refusalOf } from "../../../cloud/model/refusal"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import { tripArtifacts } from "../../../workspace/sample"
import { readSharing } from "../../application/sharing"
import {
  pageGateway,
  usedLittle,
  type PageGatewayAnswers,
} from "../../testing/page-gateway"
import type { CopyPlace } from "../../model/bring"
import { publishContract } from "../../testing/publish-contract"
import { LibraryRefused } from "../../../workspace/model/artifact-library"
import { gatewayPublish, type GatewayPublishPorts } from "./gateway-publish"

const trip = { gatewayId: "local", artifactId: tripArtifacts.trip }

function worldOf(name: string) {
  const world = standInWorld()
  const scene = sampleCloudScene(`?cloud=${name}`)
  const cloud = scene && sampleCloud(scene, world.ports).publish
  if (!cloud) throw new Error(`${name} has no publishing`)
  const gateway = pageGateway(cloud, [trip], testNow)
  const source = gatewayPublish({
    clientOf: async () => gateway.client,
    library: gateway.library,
    chats: gateway.chats,
    now: () => testNow,
    changes: [],
  })
  return { ...world, source, gateway, cloud }
}

const worlds = {
  published: "app-unused",
  unpublished: "publish-new",
  shared: "publish-live",
  clashing: "build-merge",
}

publishContract("publishing through the gateway", (artifact) => {
  const world = worldOf(worlds[artifact])
  return {
    ...world,
    artifact: trip,
    pageId: world.gateway.wirePage("page-trip-planner"),
    takenName: "lisbon-notes",
    freeName: "lisbon-with-friends",
    refused: { kind: "paused" },
  }
})

function gatewayWorld(name = "publish-live", over: Partial<PageGatewayAnswers> = {}) {
  const world = worldOf(name)
  const pageId = world.gateway.wirePage("page-trip-planner")
  world.gateway.set(over)
  return { ...world, pageId }
}

const refusedBy = async (run: Promise<unknown>) =>
  run.then(
    () => undefined,
    (cause: unknown) => refusalOf(cause),
  )

const methodsOf = ({ gateway }: ReturnType<typeof gatewayWorld>) =>
  gateway.sent.map(({ method }) => method)

describe("what only a gateway can answer", () => {
  it("[BUILDUI-005|test|copy-place] sends where the copy goes, and tells a place that is gone from a page that is", async () => {
    const { source, gateway } = gatewayWorld()
    const url = "https://trip-sam.nessa.page"
    const bring = (place: CopyPlace) =>
      refusedBy(source.bring("press-1", { kind: "copy", url, place }))
    for (const [place, sent] of [
      [{ folderId: "team" }, { folderId: "team" }],
      [{ channelId: "trips" }, { projectId: "trips" }],
      [{}, {}],
    ] as const) {
      await bring(place)
      expect(gateway.sent.at(-1)).toMatchObject({
        method: "pages.copy",
        params: { place: sent },
      })
    }
    for (const code of [PageErrorCode.FolderNotFound, PageErrorCode.ProjectNotFound]) {
      gateway.set({ refuse: { "pages.copy": code } })
      expect(await bring({ folderId: "team" })).toEqual({ kind: "place_gone" })
    }
    gateway.set({ refuse: { "pages.copy": PageErrorCode.PageNotFound } })
    expect(await bring({})).toEqual({ kind: "gone" })
  })

  it("[CLOUDUI-012|test|refusals-told-apart] every refusal of the gateway has its own meaning, and none reads as a lost answer", async () => {
    for (const code of Object.values(PageErrorCode)) {
      const { source, pageId } = gatewayWorld("publish-live", {
        refuse: { "pages.get": code },
      })
      const refusal = await refusedBy(source.page(pageId))
      expect(refusal, code).toBeDefined()
      expect(refusal?.kind === "unanswered", code).toBe(
        code === PageErrorCode.PublishUnconfirmed,
      )
    }
  })

  it("[CLOUDUI-012|test|refusals-told-apart] a page published in another window meanwhile reads as a change, not as something forbidden", async () => {
    const { source, pageId } = gatewayWorld("publish-live", {
      refuse: { "pages.get": PageErrorCode.AlreadyPublished },
    })
    expect(await refusedBy(source.page(pageId))).toEqual({ kind: "changed_since" })
  })

  it("[CLOUDUI-012|test|stops] signed out, no username, paused and full are told before the press", async () => {
    const stoppedWith = async (over: Partial<PageGatewayAnswers>) => {
      const standing = await gatewayWorld("publish-new", over).source.standing(trip)
      return standing.kind === "no_page" ? standing.stopped : undefined
    }
    expect(await stoppedWith({})).toBeUndefined()
    expect(
      await stoppedWith({
        refuse: { "pages.findByArtifact": PageErrorCode.CloudNotConnected },
      }),
    ).toEqual({ kind: "signed_out" })
    expect(
      await stoppedWith({
        refuse: { "pages.findByArtifact": PageErrorCode.UsernameNeeded },
      }),
    ).toEqual({ kind: "username_needed" })
    expect(await stoppedWith({ usage: { ...usedLittle, publishing: "paused" } })).toEqual(
      {
        kind: "paused",
      },
    )
    expect(
      await stoppedWith({ usage: { ...usedLittle, pages: { used: 10, limit: 10 } } }),
    ).toEqual({ kind: "limit_reached", limit: "pages", most: 10, tierHelps: true })
    expect(
      await stoppedWith({
        usage: { ...usedLittle, publishesToday: { used: 50, limit: 50 } },
      }),
    ).toEqual({
      kind: "limit_reached",
      limit: "publishes_per_day",
      most: 50,
      resetsAt: 24 * 60 * 60_000,
    })
  })

  it("[CLOUDUI-015|test|says-which-limit] a refused press says which limit it is and what helps", async () => {
    const press = async (refusal: NessaRpcError) => {
      const { source, pageId } = gatewayWorld("publish-live", {
        refuse: { "pages.unpublish": refusal },
      })
      return refusedBy(source.change("press-1", { kind: "take_down", pageId, over: 1 }))
    }
    const details = {
      limit: "live_seconds_per_month",
      allowed: 3_600,
      used: 3_600,
      tierHelps: true,
      whileNew: false,
      resetsAtMs: testNow,
    }
    const limit = PageErrorCode.PageLimitReached
    expect(await press(new NessaRpcError(limit, "No.", details))).toEqual({
      kind: "limit_reached",
      limit: "live_seconds_per_month",
      most: 3_600,
      tierHelps: true,
      whileNew: false,
      resetsAt: testNow,
    })
    expect(await press(new NessaRpcError(limit, "No.", { limit: "gold" }))).toEqual({
      kind: "limit_reached",
      limit: "account",
    })
    const paused = PageErrorCode.PublishingPaused
    expect(await press(new NessaRpcError(paused, "No.", { forEveryone: true }))).toEqual({
      kind: "paused",
      forEveryone: true,
    })
    expect(await press(new NessaRpcError(paused, "No."))).toEqual({ kind: "paused" })
  })

  it("[CLOUDUI-012|test|same-press] a retry sends the same call, also after the page moved on", async () => {
    const world = gatewayWorld("build-merge", {
      refuse: { "chat.send": "internal" },
    })
    const { source, gateway, pageId } = world
    const clash = await clashIn(source, pageId)
    const merge = {
      kind: "merge",
      pageId,
      overClash: clash?.change ?? 0,
      access: "public",
    } as const
    expect((await refusedBy(source.change("press-1", merge)))?.kind).toBe("unanswered")
    const asked = gateway.sent.filter(({ method }) => method === "chat.send")
    expect(asked).toHaveLength(1)
    const other = { kind: "take_down", pageId, over: 1 } as const
    expect((await refusedBy(source.change("press-1", other)))?.kind).toBe("not_allowed")
  })

  it("[CLOUDUI-012|test|same-press] a retry goes through the connection the window has now", async () => {
    const { gateway, pageId } = gatewayWorld()
    const closed = {
      ...gateway.client,
      cloud: {
        ...gateway.client.cloud,
        unpublishPage: vi.fn(async () => {
          throw new CallFailed("pages.unpublish", "lost", "unknown")
        }),
      },
    }
    let client = closed as typeof gateway.client
    const source = gatewayPublish({
      clientOf: async () => client,
      library: gateway.library,
      chats: gateway.chats,
      now: () => testNow,
      changes: [],
    })
    const { change } = await source.page(pageId)
    const stop = { kind: "take_down", pageId, over: change } as const
    expect((await refusedBy(source.change("press-1", stop)))?.kind).toBe("unanswered")
    client = gateway.client
    await source.change("press-1", stop)
    expect(closed.cloud.unpublishPage).toHaveBeenCalledTimes(1)
    expect((await source.page(pageId)).state).toBe("down")
  })

  it("[CLOUDUI-012|test|same-press] getting an app again after a lost answer brings the same artifact, also after the page went private", async () => {
    const { gateway, pageId } = gatewayWorld()
    const { cloud } = gateway.client
    const brought = {
      requestId: "press-1",
      release: "r1",
      artifactId: "trip-here",
      version: 1,
    }
    const checkOut = vi
      .fn<typeof cloud.createPageArtifact>()
      .mockRejectedValueOnce(new CallFailed("pages.createArtifact", "lost", "unknown"))
      .mockResolvedValue(brought)
    let access: "public" | "private" = "public"
    const getPage: typeof cloud.getPage = async (params) => {
      const { page } = await cloud.getPage(params)
      return { page: { ...page, summary: { ...page.summary, access } } }
    }
    const source = gatewayPublish({
      clientOf: async () => ({
        ...gateway.client,
        cloud: { ...cloud, getPage, createPageArtifact: checkOut },
      }),
      library: gateway.library,
      chats: gateway.chats,
      now: () => testNow,
      changes: [],
    })
    const asked = { kind: "live", pageId, access } as const
    expect((await refusedBy(source.bring("press-1", asked)))?.kind).toBe("unanswered")
    access = "private"
    expect(await source.bring("press-1", asked)).toEqual({
      artifact: { gatewayId: "local", artifactId: "trip-here" },
      version: 1,
    })
    expect(checkOut.mock.calls.map(([params]) => params.access)).toEqual([
      "public",
      "public",
    ])
  })

  it("[CLOUDUI-013|test|merge-asks-the-chat] a merge lays the live version over yours and asks the app's chat once", async () => {
    const world = gatewayWorld("build-merge")
    const { source, gateway, pageId } = world
    const clash = await clashIn(source, pageId)
    await source.change("press-1", {
      kind: "merge",
      pageId,
      overClash: clash?.change ?? 0,
      access: "public",
    })
    const order = methodsOf(world).filter(
      (each) => each === "pages.createArtifact" || each === "chat.send",
    )
    expect(order).toEqual(["pages.createArtifact", "chat.send"])
    expect(gateway.said).toHaveLength(1)
    expect(gateway.said[0]?.messageId).toBe("press-1")
    expect(gateway.said[0]?.text).toContain("Don’t publish it")
    expect((await clashIn(source, pageId))?.merge.kind).toBe("merging")
  })

  it("[CLOUDUI-013|test|merge-stopped] a chat that stopped without a merged version can be asked again, without taking the live version twice", async () => {
    const world = gatewayWorld("build-merge", {
      standing: { hasLive: true, newest: 6, merging: 4 },
      chat: "idle",
    })
    const { source, gateway, pageId } = world
    const clash = await clashIn(source, pageId)
    expect(clash?.merge.kind).toBe("failed")
    const merge = {
      kind: "merge",
      pageId,
      overClash: clash?.change ?? 0,
      access: "public",
    } as const
    await source.change("press-2", merge)
    expect(methodsOf(world)).not.toContain("pages.createArtifact")
    expect(gateway.said[0]?.text).toContain("Version 6 is what people see now")
    expect(gateway.said[0]?.text).toContain("version 4 has my change")
    expect((await clashIn(source, pageId))?.merge.kind).toBe("merging")
    gateway.set({ chat: "needs-you" })
    expect((await refusedBy(source.change("press-3", merge)))?.kind).toBe("changed_since")
  })

  it("[CLOUDUI-013|test|merge-just-asked] a merge is starting from the press on, also when its answer is lost, and a refused press changes nothing about it", async () => {
    const stopped = { hasLive: true, newest: 6, merging: 4 }
    const world = gatewayWorld("build-merge", { standing: stopped, chat: "idle" })
    const { source, gateway, pageId } = world
    const stepNow = async () => (await clashIn(source, pageId))?.merge.kind
    const merge = async (press: string) => {
      const clash = await clashIn(source, pageId)
      const overClash = clash?.change ?? 0
      return source.change(press, { kind: "merge", pageId, overClash, access: "public" })
    }
    expect(await stepNow()).toBe("failed")
    let lose: (cause: Error) => void = () => {}
    const send = vi
      .spyOn(gateway.chats, "send")
      .mockImplementation(() => new Promise((_, reject) => (lose = reject)))
    const pressed = refusedBy(merge("press-1"))
    await vi.waitFor(() => expect(send).toHaveBeenCalled())
    expect(await stepNow()).toBe("merging")
    lose(new Error("lost"))
    expect((await pressed)?.kind).toBe("unanswered")
    expect(await stepNow()).toBe("merging")
    gateway.set({
      standing: { ...stopped, hasLive: false },
      refuse: { "pages.createArtifact": PageErrorCode.AlreadyPublished },
    })
    expect((await refusedBy(merge("press-2")))?.kind).toBe("changed_since")
    gateway.set({ standing: stopped })
    expect(await stepNow()).toBe("merging")
  })

  it.each([false, true])(
    "[CLOUDUI-013|test|merge-just-asked] a press refused late leaves alone a merge that another press started meanwhile, that one refused too: %s",
    async (isRefusedToo) => {
      const stopped = { hasLive: true, newest: 6, merging: 4 }
      const { source, gateway, pageId } = gatewayWorld("build-merge", {
        standing: { ...stopped, hasLive: false },
        chat: "idle",
      })
      const refusals: ((cause: unknown) => void)[] = []
      const checkOut = vi
        .spyOn(gateway.client.cloud, "createPageArtifact")
        .mockImplementation(() => new Promise((_, reject) => refusals.push(reject)))
      const merge = async (press: string) => {
        const overClash = (await clashIn(source, pageId))?.change ?? 0
        return source.change(press, {
          kind: "merge",
          pageId,
          overClash,
          access: "public",
        })
      }
      const first = refusedBy(merge("press-1"))
      await vi.waitFor(() => expect(checkOut).toHaveBeenCalledTimes(1))
      if (!isRefusedToo) gateway.set({ standing: stopped })
      const second = refusedBy(merge("press-2"))
      if (isRefusedToo) await vi.waitFor(() => expect(checkOut).toHaveBeenCalledTimes(2))
      else expect(await second).toBeUndefined()
      for (const refuse of refusals) refuse(new CloudRefused({ kind: "changed_since" }))
      expect((await first)?.kind).toBe("changed_since")
      await second
      gateway.set({ standing: stopped })
      expect((await clashIn(source, pageId))?.merge.kind).toBe(
        isRefusedToo ? "failed" : "merging",
      )
    },
  )

  it("[CLOUDUI-013|test|merge-stopped] an agent that saves and stops while the page is being read did not fail", async () => {
    const { source, gateway, pageId } = gatewayWorld("build-merge", {
      standing: { hasLive: true, newest: 6, merging: 4 },
      chat: "idle",
    })
    expect((await clashIn(source, pageId))?.merge.kind).toBe("failed")
    const index = gateway.chats.index
    vi.spyOn(gateway.chats, "index").mockImplementation(async () => {
      gateway.set({ standing: { hasLive: true, newest: 7, merging: undefined } })
      return index()
    })
    expect(await clashIn(source, pageId)).toBeNull()
  })

  it("[CLOUDUI-013|test|merge-just-asked] a merge that was refused is not starting", async () => {
    const stopped = { hasLive: true, newest: 6, merging: 4 }
    const { source, gateway, pageId } = gatewayWorld("build-merge", {
      standing: { ...stopped, hasLive: false },
      chat: "idle",
      refuse: { "pages.createArtifact": PageErrorCode.AlreadyPublished },
    })
    const overClash = (await clashIn(source, pageId))?.change ?? 0
    const merge = { kind: "merge", pageId, overClash, access: "public" } as const
    expect((await refusedBy(source.change("press-1", merge)))?.kind).toBe("changed_since")
    gateway.set({ standing: stopped })
    expect((await clashIn(source, pageId))?.merge.kind).toBe("failed")
  })

  it.each(["put away", "deleted"] as const)(
    "[CLOUDUI-013|test|merge-no-chat] nothing is taken in when the app's chat is %s",
    async (chat) => {
      const world = gatewayWorld("build-merge", { chat })
      const { source, pageId } = world
      const clash = await clashIn(source, pageId)
      const merge = {
        kind: "merge",
        pageId,
        overClash: clash?.change ?? 0,
        access: "public",
      } as const
      expect((await refusedBy(source.change("press-1", merge)))?.kind).toBe(
        "chat_put_away",
      )
      expect(methodsOf(world)).not.toContain("pages.createArtifact")
    },
  )

  it("[CLOUDUI-013|test|merge-superseded] someone publishing again during a merge needs the live version once more", async () => {
    const world = gatewayWorld("build-merge", {
      standing: { hasLive: false, newest: 6, merging: 4 },
    })
    const { source, gateway, pageId } = world
    const clash = await clashIn(source, pageId)
    expect(clash?.merge.kind).toBe("not_started")
    await source.change("press-1", {
      kind: "merge",
      pageId,
      overClash: clash?.change ?? 0,
      access: "public",
    })
    expect(methodsOf(world)).toContain("pages.createArtifact")
    expect(gateway.said[0]?.text).toContain("version 4 has my change")
  })

  it("[CLOUDUI-013|test|one-answer] the version to publish is the one the clash was compared with, also when the agent saves in between", async () => {
    const { source, gateway, pageId } = gatewayWorld("build-merge", {
      standing: { hasLive: true, newest: 7, merging: 4, published: false },
    })
    const page = await source.page(pageId)
    const merging = await source.building(page)
    expect(merging.clash).not.toBeNull()
    expect(merging.page.ready?.version).toBe(7)
    gateway.set({
      standing: { hasLive: true, newest: 8, merging: undefined, published: false },
    })
    const merged = await source.building(page)
    expect(merged).toMatchObject({
      page: { change: page.change, ready: { version: 8 } },
      clash: null,
    })
    gateway.set({
      standing: { hasLive: true, newest: 1, merging: undefined, published: true },
    })
    expect((await source.building(page)).page).not.toHaveProperty("ready")
  })

  it("[CLOUDUI-012|test|not-yet] a page still opens where the gateway cannot compare versions yet", async () => {
    const { source, pageId } = gatewayWorld("publish-live", {
      refuse: { "pages.getStanding": PageErrorCode.NotSupported },
    })
    expect(await clashIn(source, pageId)).toBeNull()
    expect((await source.page(pageId)).name).toBeTruthy()
  })

  it("[CLOUDUI-012|test|people-not-yet] a page opens before the gateway can say who is on it", async () => {
    const { source, pageId } = gatewayWorld("publish-live", {
      refuse: {
        "pages.listPeople": PageErrorCode.NotSupported,
        "pages.getStanding": PageErrorCode.NotSupported,
        "pages.listSaves": PageErrorCode.NotSupported,
      },
    })
    for (const subject of [{ pageId }, { artifact: trip }]) {
      const read = await readSharing(source, subject)
      expect(read.standing.kind).toBe("page")
      expect(read.people).toBeNull()
    }
  })

  it("[CLOUDUI-012|test|refusals-told-apart] a refusal before the page code ran did not happen", async () => {
    const kindOf = async (code: string) => {
      const { source, pageId } = gatewayWorld("publish-live", {
        refuse: { "pages.unpublish": code },
      })
      return (
        await refusedBy(source.change("press-1", { kind: "take_down", pageId, over: 1 }))
      )?.kind
    }
    expect(await kindOf("not_allowed")).toBe("not_allowed")
    expect(await kindOf("invalid_request")).toBe("not_allowed")
    expect(await kindOf("not_supported")).toBe("not_available")
    expect(await kindOf("busy")).toBe("unavailable")
    expect(await kindOf("internal")).toBe("unanswered")
  })

  it("[CLOUDUI-012|test|one-gateway-signed-out] a gateway without Nessa Cloud leaves the others' published pages known", async () => {
    const { gateway } = gatewayWorld()
    const away = gatewayWorld("publish-live", {
      refuse: { "pages.list": PageErrorCode.CloudNotConnected },
    })
    const source = gatewayPublish({
      clientOf: async (gatewayId) =>
        gatewayId === "local" ? gateway.client : away.gateway.client,
      library: gateway.library,
      chats: gateway.chats,
      now: () => testNow,
      changes: [],
    })
    const here = { ...trip, artifactId: gateway.wireArtifact(trip.artifactId) }
    const box = { gatewayId: "box", artifactId: trip.artifactId }
    expect([...(await source.publishedAmong([here, box])).keys()]).toEqual([
      artifactRefKey(here),
    ])
  })

  it("[CLOUDUI-012|test|pages-of-one-computer] lists the pages of the computer asked for, under its own ids", async () => {
    const { gateway } = gatewayWorld()
    const away = gatewayWorld("limits-reached")
    const source = gatewayPublish({
      clientOf: async (gatewayId) =>
        gatewayId === "local" ? gateway.client : away.gateway.client,
      library: gateway.library,
      chats: gateway.chats,
      now: () => testNow,
      changes: [],
    })
    const namesOn = async (gatewayId: string) =>
      (await source.pages(gatewayId)).pages.map(({ name }) => name)
    expect(await namesOn("local")).not.toContain("Quiz night")
    expect(await namesOn("box")).toContain("Quiz night")
    const [page] = (await source.pages("box")).pages
    expect(parseQualifiedId(page?.pageId ?? "").gatewayId).toBe("box")
  })

  it("[CLOUDUI-012|test|no-client] a gateway that cannot be reached or has no pages says which", async () => {
    const { gateway } = gatewayWorld()
    const sourceOver = (over: Partial<GatewayPublishPorts>) =>
      gatewayPublish({
        clientOf: async () => gateway.client,
        library: gateway.library,
        chats: gateway.chats,
        now: () => testNow,
        changes: [],
        ...over,
      })
    const lost = sourceOver({ clientOf: () => Promise.reject(new Error("closed")) })
    expect((await refusedBy(lost.standing(trip)))?.kind).toBe("offline")
    const libraryFails = (cause: Error) =>
      sourceOver({
        library: () => Promise.reject(new LibraryRefused("unavailable", { cause })),
      })
    const older = libraryFails(
      new Refusal("artifacts.list", "not_supported", "no", {
        message: "not_supported",
        listed: false,
      }),
    )
    expect((await refusedBy(older.standing(trip)))?.kind).toBe("not_available")
    const dropped = libraryFails(new CallFailed("artifacts.list", "not_connected", "no"))
    expect((await refusedBy(dropped.standing(trip)))?.kind).toBe("offline")
    const closed = libraryFails(new Error("closed"))
    expect((await refusedBy(closed.standing(trip)))?.kind).toBe("offline")
  })

  it.each([
    [PageErrorCode.VaultLocked, "locked"],
    [PageErrorCode.PageLimitReached, "limit_reached"],
  ])(
    "[CLOUDUI-012|test|same-press] a publish asked again after a reconnect and then refused as %s may still have happened",
    async (code, kind) => {
      const { gateway } = gatewayWorld("publish-new")
      let tells = 0
      const refusedOver = (repeated: boolean) => {
        const source = gatewayPublish({
          clientOf: async () => ({
            cloud: {
              ...gateway.client.cloud,
              publishPage: () =>
                Promise.reject(
                  new Refusal("pages.publish", code, "unknown", {
                    message: code,
                    listed: true,
                    repeated,
                  }),
                ),
            },
          }),
          library: gateway.library,
          chats: gateway.chats,
          now: () => testNow,
          changes: [],
        })
        source.follow(() => {
          tells += 1
        })
        return refusedBy(
          source.change("press-1", {
            kind: "publish",
            artifact: trip,
            version: 1,
            to: { access: "private" },
            rules: { options: {} as never, together: false, anyone: "view" },
          }),
        )
      }
      expect((await refusedOver(false))?.kind).toBe(kind)
      expect(tells).toBe(0)
      expect((await refusedOver(true))?.kind).toBe("unanswered")
      expect(tells).toBe(1)
    },
  )

  it("[CLOUDUI-012|test|follows] a change here and every outside sign ask for a read, until it is let go", async () => {
    const { gateway, pageId } = gatewayWorld()
    let sign: () => void = () => undefined
    let isFollowed = true
    const source = gatewayPublish({
      clientOf: async () => gateway.client,
      library: gateway.library,
      chats: gateway.chats,
      now: () => testNow,
      changes: [
        (changed) => {
          sign = changed
          return () => {
            isFollowed = false
          }
        },
      ],
    })
    let reads = 0
    const stop = source.follow(() => {
      reads += 1
    })
    sign()
    expect(reads).toBe(1)
    const { change: over } = await source.page(pageId)
    await source.change("press-1", { kind: "take_down", pageId, over })
    expect(reads).toBe(2)
    stop()
    expect(isFollowed).toBe(false)
  })

  it("populates publishedAt from the last live release when a page is taken down", async () => {
    const { source, pageId } = gatewayWorld()
    const live = await source.page(pageId)
    expect(live.publishedAt).toBeDefined()
    await source.change("press-1", { kind: "take_down", pageId, over: live.change })
    const down = await source.page(pageId)
    expect(down.state).toBe("down")
    expect(down.publishedAt).toBe(testNow)
    expect("publishedAtMs" in down).toBe(false)
  })
})
