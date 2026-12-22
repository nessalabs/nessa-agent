import {
  pageOf,
  standIn,
  type StandInPorts,
} from "../../../cloud/adapters/in-memory/stand-in"
import { artifactRefKey, type ArtifactRef } from "../../../cloud/model/artifact-ref"
import type { PublishSource } from "../../application/ports"
import {
  nameFault,
  type PublishedPage,
  type PublishOffer,
  type PublishStop,
} from "../../model/page"
import type { FirstPublish, PageChange } from "../../model/page-change"
import {
  changedPage,
  checkMayChange,
  liveRelease,
  mergedPage,
  readyVersion,
  refuse,
  type HeldPage,
} from "./page-world"

export interface PublishSeed {
  readonly you: string
  readonly paid: boolean
  readonly stopped?: Exclude<PublishStop, { kind: "limit_reached" }>
  readonly mostPages: number | null
  readonly pages: readonly HeldPage[]
  readonly offers: readonly PublishOffer[]
  readonly ending: string
  readonly longestName: number
}

export interface InMemoryPublish extends PublishSource {
  readonly count: () => number
}

export const mergeTakes = 4_000
const atOnce = 50

export function inMemoryPublish(seed: PublishSeed, ports: StandInPorts): InMemoryPublish {
  const pages = new Map(seed.pages.map((each) => [each.page.pageId, each]))
  const usedUrls = new Set(seed.pages.map((each) => each.page.url))
  let made = 0
  const newId = (kind: string) => {
    made += 1
    return `${kind}-made-${made}`
  }
  const count = () =>
    [...pages.values()].filter(({ page }) => page.state === "live").length
  const stopped = (): PublishStop | undefined => {
    if (seed.stopped) return seed.stopped
    return seed.mostPages !== null && count() >= seed.mostPages
      ? { kind: "limit_reached", limit: "published_pages", most: seed.mostPages }
      : undefined
  }
  const shown = (held: HeldPage): PublishedPage => {
    const { releaseId, version, at } = liveRelease(held)
    const ready = readyVersion(held)
    return {
      ...held.page,
      releaseId,
      publishedAt: at,
      ...(version === undefined ? {} : { liveVersion: version }),
      ...(ready ? { ready } : {}),
      badge: !seed.paid,
    }
  }
  const held = (pageId: string) => pages.get(pageId) ?? refuse({ kind: "gone" })
  const pageFor = (artifact: ArtifactRef) => {
    const key = artifactRefKey(artifact)
    return [...pages.values()].find(
      ({ page }) => page.artifact && artifactRefKey(page.artifact) === key,
    )
  }
  const publicUrl = (name: string) => {
    if (nameFault(name, seed.longestName)) refuse({ kind: "address_not_allowed" })
    const url = `https://${name}${seed.ending}`
    if (usedUrls.has(url)) refuse({ kind: "address_taken" })
    usedUrls.add(url)
    return url
  }
  const privateUrl = () => `https://nessa.page/p/${newId("private")}`
  const offerFor = (artifact: ArtifactRef) => {
    const key = artifactRefKey(artifact)
    return (
      seed.offers.find((each) => artifactRefKey(each.artifact) === key) ??
      refuse({ kind: "gone" })
    )
  }
  const publish = (change: FirstPublish) => {
    const offer = offerFor(change.artifact)
    if (offer.version !== change.version) refuse({ kind: "gone" })
    const stop = stopped()
    if (stop) refuse(stop)
    if (pageFor(change.artifact)) refuse({ kind: "not_allowed" })
    const url = change.to.access === "public" ? publicUrl(change.to.name) : privateUrl()
    const first = firstPage(newId("page"), url, offer, change, seed.you, ports.now())
    pages.set(first.page.pageId, first)
  }
  const checkMayPublish = ({ page }: HeldPage, change: PageChange) => {
    if (change.kind !== "update" && change.kind !== "make_live") return
    if (page.state === "stopped") refuse({ kind: "page_stopped" })
    const stop = page.state === "down" ? stopped() : seed.stopped
    if (stop) refuse(stop)
  }
  const finishMerge = (pageId: string) =>
    ports.after(mergeTakes, () => {
      const now = pages.get(pageId)
      if (!now) return
      pages.set(pageId, mergedPage(now, ports.now()))
      part.tell()
    })
  const part = standIn<PageChange>(ports, (change) => {
    if (change.kind === "publish") return publish(change)
    const now = held(change.pageId)
    checkMayChange(now, change)
    if (change.kind === "delete") {
      pages.delete(change.pageId)
      return
    }
    checkMayPublish(now, change)
    const tools = { you: seed.you, now: ports.now(), newId, publicUrl, privateUrl }
    pages.set(change.pageId, changedPage(now, change, tools))
    if (change.kind === "merge") finishMerge(change.pageId)
  })
  return {
    count,
    standing: (artifact) =>
      part.answer(() => {
        const found = pageFor(artifact)
        if (found) return { kind: "page", page: shown(found) }
        const stop = stopped()
        return {
          kind: "no_page",
          offer: offerFor(artifact),
          ...(stop ? { stopped: stop } : {}),
        }
      }),
    pages: (after) =>
      part.answer(() => {
        const { items, next } = pageOf([...pages.values()], atOnce, after)
        return { pages: items.map(shown), ...(next ? { next } : {}) }
      }),
    page: (pageId) => part.answer(() => shown(held(pageId))),
    releases: (pageId, after) =>
      part.answer(() => {
        const { releases, liveId } = held(pageId)
        const { items, next } = pageOf(releases, atOnce, after)
        return {
          releases: items.map((each) => ({ ...each, live: each.releaseId === liveId })),
          ...(next ? { next } : {}),
        }
      }),
    people: (pageId, after) =>
      part.answer(() => {
        const { items, next } = pageOf(held(pageId).people, atOnce, after)
        return { people: items, ...(next ? { next } : {}) }
      }),
    clash: (pageId) => part.answer(() => held(pageId).clash),
    visits: (pageId) => part.answer(() => ({ newestFirst: held(pageId).visits })),
    contentCopies: (pageId, after) =>
      part.answer(() => {
        const { items, next } = pageOf(held(pageId).contents, atOnce, after)
        return { copies: items, ...(next ? { next } : {}) }
      }),
    change: part.change,
    follow: part.follow,
  }
}

function firstPage(
  pageId: string,
  url: string,
  { artifact, name, kind }: PublishOffer,
  { version, to: { access }, rules }: FirstPublish,
  you: string,
  now: number,
): HeldPage {
  const isPublic = access === "public"
  const releaseId = `${pageId}-first`
  return {
    page: {
      pageId,
      artifact,
      name,
      kind,
      url,
      state: "live",
      access,
      options: { ...rules.options, searchable: isPublic && rules.options.searchable },
      together: {
        on: rules.together,
        change: 1,
        ...(isPublic ? { anyone: rules.anyone } : {}),
      },
      change: 1,
      yourRole: "owner",
      serversCanRead: isPublic,
    },
    releases: [{ releaseId, version, what: "First version", by: you, at: now }],
    liveId: releaseId,
    newest: { version, what: "First version", at: now },
    people: [
      {
        personId: "you",
        name: you,
        role: "owner",
        state: "joined",
        here: true,
        change: 1,
      },
    ],
    clash: null,
    contents: [],
    visits: [],
  }
}
