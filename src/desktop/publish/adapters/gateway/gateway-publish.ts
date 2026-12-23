import { PageErrorCode, type NessaCloudUsage, type Page } from "@nessa/client/internal"
import { artifactRefKey, type ArtifactRef } from "../../../cloud/model/artifact-ref"
import {
  CloudRefused,
  mayHaveHappened,
  type CloudRefusalKind,
} from "../../../cloud/model/refusal"
import {
  LOCAL_GATEWAY_ID,
  parseQualifiedId,
  qualifyEntityId,
} from "../../../workspace/model/gateway-id"
import { everyRow } from "../../application/every-row"
import type { ArtifactSource } from "../../../workspace/application/ports"
import type { PublishSource } from "../../application/ports"
import type { BringFrom } from "../../model/bring"
import type {
  PageLink,
  PublishedPage,
  PublishStanding,
  PublishStop,
} from "../../model/page"
import type { PageChange } from "../../model/page-change"
import { heldPresses } from "./held-presses"
import { artifactHere, type ArtifactHere } from "./artifact-here"
import { isChatAtWork, type AppChats } from "./merge-chat"
import {
  gatewayOf,
  pageCall,
  type PageCall,
  type PageCalls,
  type PublishClient,
} from "./page-calls"
import { dayLimit, firstPublishLimit, isRefusedAs, refusalFrom } from "./page-refusals"
import {
  addressFor,
  clashOf,
  firstRules,
  lastLiveOf,
  pageAt,
  pageKindOf,
  pageOf,
  releaseOf,
  summaryOf,
  visitDays,
} from "./page-views"

export interface GatewayPublishPorts {
  readonly clientOf: (gatewayId: string) => Promise<Pick<PublishClient, "cloud">>
  readonly library: ArtifactSource["library"]
  readonly chats: AppChats
  readonly now: () => number
  readonly changes: readonly PublishSource["follow"][]
}

const publishesNothing: ReadonlySet<CloudRefusalKind> = new Set([
  "not_available",
  "signed_out",
  "username_needed",
])
const chatStartsWithinMs = 10_000

const from = (cursor: string | undefined) => (cursor === undefined ? {} : { cursor })

export function gatewayPublish({
  clientOf,
  library,
  chats,
  now,
  changes,
}: GatewayPublishPorts): PublishSource {
  const changesAsked = heldPresses<PageCall>()
  const mergesAsked = new Map<string, Map<string, number>>()
  const askedOn = (pageId: string) => {
    const asked = mergesAsked.get(pageId) ?? new Map<string, number>()
    mergesAsked.set(pageId, asked)
    return asked
  }
  const listeners = new Set<() => void>()
  const tell = () => {
    for (const listener of [...listeners]) listener()
  }
  const on = async <T>(
    gatewayId: string,
    ask: (client: PublishClient) => Promise<T>,
  ): Promise<T> => {
    let cloud: PageCalls
    try {
      ;({ cloud } = await clientOf(gatewayId))
    } catch (cause) {
      throw cause instanceof CloudRefused ? cause : new CloudRefused({ kind: "offline" })
    }
    try {
      return await ask({ cloud, library: (asked) => library(gatewayId, asked) })
    } catch (cause) {
      throw new CloudRefused(refusalFrom(cause))
    }
  }
  const onPage = <T>(
    pageId: string,
    ask: (client: PublishClient, rawId: string) => Promise<T>,
  ): Promise<T> => {
    const { gatewayId, rawId } = parseQualifiedId(pageId)
    return on(gatewayId, (client) => ask(client, rawId))
  }
  const told = async <T>(run: () => Promise<T>): Promise<T> => {
    try {
      const done = await run()
      tell()
      return done
    } catch (cause) {
      if (mayHaveHappened(refusalFrom(cause))) tell()
      throw cause
    }
  }
  return {
    standing: (artifact) =>
      on(artifact.gatewayId, (client) => standingOf(client, artifact)),
    publishedAmong: async (artifacts) => {
      const gateways = [...new Set(artifacts.map((each) => each.gatewayId))]
      const wanted = new Set(artifacts.map(artifactRefKey))
      const links = await Promise.all(
        gateways.map((gatewayId) =>
          on(gatewayId, ({ cloud }) => liveLinks(cloud, gatewayId, wanted)).catch(
            (cause: unknown) => {
              if (publishesNothing.has(refusalFrom(cause).kind)) return []
              throw cause
            },
          ),
        ),
      )
      return new Map(links.flat())
    },
    pages: (gatewayId, after) =>
      on(gatewayId, async ({ cloud }) => {
        const listed = await cloud.listPages(from(after))
        return {
          pages: listed.pages.map((each) => summaryOf(gatewayId, each)),
          ...(listed.next === undefined ? {} : { next: listed.next }),
        }
      }),
    page: (pageId) =>
      onPage(pageId, async (client, rawId) => {
        const { page } = await client.cloud.getPage({ pageId: rawId })
        return wholePage(client, parseQualifiedId(pageId).gatewayId, page)
      }),
    releases: (pageId, after) =>
      onPage(pageId, async ({ cloud }, rawId) => {
        const { releases, next } = await cloud.listPageReleases({
          pageId: rawId,
          ...from(after),
        })
        return {
          releases: releases.map(releaseOf),
          ...(next === undefined ? {} : { next }),
        }
      }),
    people: (pageId, after) =>
      onPage(pageId, ({ cloud }, rawId) =>
        cloud.listPagePeople({ pageId: rawId, ...from(after) }),
      ),
    building: (page) =>
      onPage(page.pageId, async ({ cloud, library }, rawId) => {
        const { pageId } = page
        const standing = await standingHere(cloud, rawId)
        if (!standing || standing.artifactId === undefined) return { page, clash: null }
        const { artifactId, live } = standing
        const [here, lastLive] = await Promise.all([
          artifactHere(library, artifactId),
          live && live.at === undefined ? lastLiveRelease(cloud, rawId) : undefined,
        ])
        const isAsked = here !== undefined && standing.merging !== undefined
        const isMerging =
          isAsked &&
          (now() - Math.max(...askedOn(pageId).values()) < chatStartsWithinMs ||
            (await isChatAtWork(chats, parseQualifiedId(pageId).gatewayId, here)))
        const latest = isAsked && !isMerging ? await standingHere(cloud, rawId) : standing
        return latest
          ? {
              page: pageAt(page, here, latest),
              clash: clashOf(latest, { here, lastLive, isMerging }),
            }
          : { page, clash: null }
      }),
    visits: (pageId, span) =>
      onPage(pageId, async ({ cloud }, rawId) => {
        const days = await everyRow(async (after) => {
          const answer = await cloud.listPageVisits({ pageId: rawId, ...from(after) })
          return { rows: answer.days, next: answer.next }
        })
        return visitDays(days, span, now())
      }),
    contentCopies: (pageId, after) =>
      onPage(pageId, async ({ cloud }, rawId) => {
        const { saves, next } = await cloud.listPageSaves({
          pageId: rawId,
          ...from(after),
        })
        return {
          copies: saves.map(({ saveId, ...save }) => ({ copyId: saveId, ...save })),
          ...(next === undefined ? {} : { next }),
        }
      }),
    bring: (requestId, asked) =>
      told(() =>
        on(broughtBy(asked), async ({ cloud }) => {
          const { artifactId, version } = await brought(cloud, requestId, asked)
          return { artifact: { gatewayId: broughtBy(asked), artifactId }, version }
        }),
      ),
    change: (requestId, change) =>
      told(() =>
        on(gatewayOf(change), async (client) => {
          const call = await changesAsked(requestId, change, () =>
            pageCall(client, chats, change),
          )
          const asked = change.kind === "merge" ? askedOn(change.pageId) : undefined
          const before = asked?.get(requestId)
          asked?.set(requestId, now())
          try {
            await call(client.cloud, requestId)
            asked?.set(requestId, now())
          } catch (cause) {
            if (mayHaveHappened(refusalFrom(cause))) asked?.set(requestId, now())
            else if (before === undefined) asked?.delete(requestId)
            else asked?.set(requestId, before)
            throw await sharper(client, change, cause)
          }
        }),
      ),
    follow: (changed) => {
      const own = () => changed()
      listeners.add(own)
      const stops = changes.map((follow) => follow(changed))
      return () => {
        listeners.delete(own)
        for (const stop of stops) stop()
      }
    },
  }
}

function brought(cloud: PageCalls, requestId: string, asked: BringFrom) {
  if (asked.kind === "copy") {
    const { url, place } = asked
    return cloud.copyPage({ url, place }, { requestId })
  }
  const { rawId: pageId } = parseQualifiedId(asked.pageId)
  return cloud.createPageArtifact({ pageId, access: asked.access }, { requestId })
}

function broughtBy(asked: BringFrom): string {
  return asked.kind === "copy"
    ? LOCAL_GATEWAY_ID
    : parseQualifiedId(asked.pageId).gatewayId
}

async function sharper(
  { cloud }: PublishClient,
  change: PageChange,
  cause: unknown,
): Promise<unknown> {
  const isAddress = change.kind === "publish" || change.kind === "make_public"
  if (isAddress && isRefusedAs(cause, PageErrorCode.InvalidRequest))
    return new CloudRefused({ kind: "address_not_allowed" })
  if (!isRefusedAs(cause, PageErrorCode.PageLimitReached)) return cause
  const usage = await cloud.getUsage().catch(() => undefined)
  const limit =
    usage && (change.kind === "publish" ? firstPublishLimit(usage) : dayLimit(usage))
  return limit ? new CloudRefused(limit) : cause
}

async function standingOf(
  client: PublishClient,
  artifact: ArtifactRef,
): Promise<PublishStanding> {
  const { gatewayId, artifactId } = artifact
  const here = await artifactHere(client.library, artifactId)
  if (here && pageKindOf(here) === undefined)
    throw new CloudRefused({ kind: "not_publishable" })
  const found = await foundPage(client.cloud, artifactId)
  if (found.page)
    return { kind: "page", page: await wholePage(client, gatewayId, found.page, here) }
  return offerOf(client, artifact, here, found.stop)
}

async function foundPage(
  cloud: PageCalls,
  artifactId: string,
): Promise<{ readonly page?: Page; readonly stop?: PublishStop }> {
  try {
    const { page } = await cloud.findPageByArtifact({ artifactId })
    return page ? { page } : {}
  } catch (cause) {
    if (isRefusedAs(cause, PageErrorCode.NessaCloudNotConnected))
      return { stop: { kind: "signed_out" } }
    if (isRefusedAs(cause, PageErrorCode.UsernameNeeded))
      return { stop: { kind: "username_needed" } }
    throw cause
  }
}

async function offerOf(
  { cloud }: PublishClient,
  artifact: ArtifactRef,
  here: ArtifactHere | undefined,
  known: PublishStop | undefined,
): Promise<PublishStanding> {
  const kind = here && pageKindOf(here)
  if (!here || !kind) throw new CloudRefused({ kind: "gone" })
  const usage = await cloud.getUsage().catch(() => undefined)
  const stopped = known ?? stopFor(usage)
  return {
    kind: "no_page",
    offer: {
      artifact,
      name: here.name,
      kind,
      version: here.version,
      address: addressFor(here.name, usage?.username),
      rules: firstRules(kind),
    },
    ...(stopped ? { stopped } : {}),
  }
}

function stopFor(usage: NessaCloudUsage | undefined): PublishStop | undefined {
  if (!usage) return undefined
  if (usage.needsUsername) return { kind: "username_needed" }
  return usage.publishing === "paused" ? { kind: "paused" } : firstPublishLimit(usage)
}

async function lastLiveRelease(cloud: PageCalls, pageId: string) {
  return lastLiveOf(
    await everyRow(async (after) => {
      const { releases, next } = await cloud.listPageReleases({ pageId, ...from(after) })
      return { rows: releases, next }
    }),
  )
}

async function standingHere(cloud: PageCalls, pageId: string) {
  try {
    return await cloud.getPageStanding({ pageId })
  } catch (cause) {
    if (refusalFrom(cause).kind === "not_available") return undefined
    throw cause
  }
}

async function wholePage(
  { cloud, library }: PublishClient,
  gatewayId: string,
  page: Page,
  known?: ArtifactHere,
): Promise<PublishedPage> {
  const { pageId, artifactId, state, artifactVersion } = page.summary
  const [here, lastLive, usage] = await Promise.all([
    known ?? (artifactId === undefined ? undefined : artifactHere(library, artifactId)),
    state === "live" ? undefined : lastLiveRelease(cloud, pageId),
    cloud.getUsage().catch(() => undefined),
  ])
  const isFromHere = (artifactVersion ?? lastLive?.artifactVersion) !== undefined
  const standing =
    artifactId === undefined || isFromHere ? undefined : await standingHere(cloud, pageId)
  return pageOf(gatewayId, page, { here, standing, lastLive, username: usage?.username })
}

async function liveLinks(
  cloud: PageCalls,
  gatewayId: string,
  wanted: ReadonlySet<string>,
): Promise<readonly (readonly [string, PageLink])[]> {
  const every = await everyRow(async (after) => {
    const listed = await cloud.listPages(from(after))
    return { rows: listed.pages, next: listed.next }
  })
  return every.flatMap(({ artifactId, state, pageId, url }) => {
    if (artifactId === undefined || state !== "live") return []
    const key = artifactRefKey({ gatewayId, artifactId })
    return wanted.has(key)
      ? [[key, { pageId: qualifyEntityId(gatewayId, pageId), url }] as const]
      : []
  })
}
