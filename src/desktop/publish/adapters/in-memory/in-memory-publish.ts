import {
  pageOf,
  standIn,
  type StandInPorts,
} from "../../../cloud/adapters/in-memory/stand-in"
import { artifactRefKey, type ArtifactRef } from "../../../cloud/model/artifact-ref"
import { LOCAL_GATEWAY_ID } from "../../../workspace/model/gateway-id"
import type { PublishSource } from "../../application/ports"
import {
  nameFault,
  pageLink,
  tidyAddressName,
  type PageSummary,
  type PageTogether,
  type PublishedPage,
  type PublishOffer,
  type PublishStop,
  withReady,
} from "../../model/page"
import type { BringFrom, Brought, CopyPlace } from "../../model/bring"
import type { FirstPublish, PageChange } from "../../model/page-change"
import {
  changedPage,
  checkAccessSeen,
  checkMayChange,
  draftOf,
  hasSharedContent,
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
  readonly mergesQuietly: boolean
  readonly keepCopy?: (from: ArtifactRef, to: ArtifactRef, place: CopyPlace) => void
}

export interface InMemoryPublish extends PublishSource {
  readonly count: () => number
}

export const mergeTakes = 4_000
const atOnce = 50
const publishes: readonly PageChange["kind"][] = [
  "update",
  "make_live",
  "publish_draft",
  "make_public",
  "make_link_only",
  "make_private",
]
const dayLasts = 24 * 60 * 60_000

export const dayAt = (at: number) => new Date(at).toISOString().slice(0, 10)

export function inMemoryPublish(seed: PublishSeed, ports: StandInPorts): InMemoryPublish {
  const pages = new Map(seed.pages.map((each) => [each.page.pageId, each]))
  const usedUrls = new Map(seed.pages.map(({ page }) => [page.url, page.pageId]))
  let made = 0
  const newId = (kind: string) => {
    made += 1
    return `${kind}-made-${made}`
  }
  const count = () => pages.size
  const stopped = (): PublishStop | undefined => {
    if (seed.stopped) return seed.stopped
    return seed.mostPages !== null && count() >= seed.mostPages
      ? { kind: "limit_reached", limit: "pages", most: seed.mostPages, tierHelps: true }
      : undefined
  }
  const shown = (held: HeldPage): PublishedPage => {
    const { releaseId, version, at } = liveRelease(held)
    const ready = held.page.artifact ? readyVersion(held) : undefined
    const { draft: _held, ...page } = held.page
    const draft = draftOf(held)
    return {
      ...page,
      together: followed(page),
      ...(draft ? { draft } : {}),
      releaseId,
      publishedAt: at,
      ...(version === undefined ? {} : { liveVersion: version }),
      ...(ready ? { ready } : {}),
      badge: !seed.paid,
      ...(hasSharedContent(held) ? { accessFixed: "shared_content" as const } : {}),
      address: {
        suggested: freeName(trimmedName(held.page.name)),
        ending: seed.ending,
        longest: seed.longestName,
      },
    }
  }
  const held = (pageId: string) => pages.get(pageId) ?? refuse({ kind: "gone" })
  const pageFor = (artifact: ArtifactRef) => {
    const key = artifactRefKey(artifact)
    return [...pages.values()].find(
      ({ page }) => page.artifact && artifactRefKey(page.artifact) === key,
    )
  }
  const urlOf = (name: string) => `https://${name}${seed.ending}`
  const publicUrl = (name: string, pageId: string) => {
    if (nameFault(name, seed.longestName)) refuse({ kind: "address_not_allowed" })
    const url = urlOf(name)
    const usedBy = usedUrls.get(url)
    if (usedBy !== undefined && usedBy !== pageId) refuse({ kind: "address_taken" })
    usedUrls.set(url, pageId)
    return url
  }
  const privateUrl = () => `https://nessa.page/p/${newId("private")}`
  const linkAt = (url: string) => `${url}/_nessa/link/${newId("link")}`
  const newAddress = () => {
    const url = `https://${newId("page")}.nessa.page`
    return { url, link: linkAt(url) }
  }
  const trimmedName = (name: string) => tidyAddressName(name).replace(/^-|-$/g, "")
  const freeName = (suggested: string) => {
    let name = suggested
    for (let next = 2; usedUrls.has(urlOf(name)); next += 1) name = `${suggested}-${next}`
    return name
  }
  const offerFor = (artifact: ArtifactRef): PublishOffer => {
    const key = artifactRefKey(artifact)
    const offer =
      seed.offers.find((each) => artifactRefKey(each.artifact) === key) ??
      refuse({ kind: "gone" })
    const suggested = freeName(offer.address.suggested)
    return { ...offer, address: { ...offer.address, suggested } }
  }
  const publish = (change: FirstPublish) => {
    const offer = offerFor(change.artifact)
    if (offer.version !== change.version) refuse({ kind: "gone" })
    const stop = stopped()
    if (stop) refuse(stop)
    if (pageFor(change.artifact)) refuse({ kind: "not_allowed" })
    const pageId = newId("page")
    const at =
      change.to.access === "public"
        ? { url: publicUrl(change.to.name, pageId) }
        : change.to.access === "link"
          ? newAddress()
          : { url: privateUrl() }
    const first = firstPage(pageId, at, offer, change, seed.you, ports.now())
    pages.set(first.page.pageId, first)
  }
  const checkMayPublish = ({ page }: HeldPage, change: PageChange) => {
    if (!publishes.includes(change.kind)) return
    if (page.state === "stopped") refuse({ kind: "page_stopped" })
    if (seed.stopped) refuse(seed.stopped)
  }
  const finishMerge = (pageId: string) =>
    ports.after(mergeTakes, () => {
      const now = pages.get(pageId)
      if (!now) return
      const merged = mergedPage(now, ports.now())
      const isQuiet = seed.mergesQuietly && merged !== now
      pages.set(pageId, isQuiet ? { ...merged, clash: null } : merged)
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
    const tools = {
      you: seed.you,
      now: ports.now(),
      newId,
      publicUrl: (name: string) => publicUrl(name, change.pageId),
      privateUrl,
      newAddress,
      linkAt,
    }
    pages.set(change.pageId, changedPage(now, change, tools))
    if (change.kind === "merge") finishMerge(change.pageId)
  })
  const copied = ({ url, place }: Extract<BringFrom, { kind: "copy" }>): Brought => {
    const found = [...pages.values()].find(({ page }) => page.url === url)
    if (!found || found.page.access !== "public" || found.page.state !== "live")
      return refuse({ kind: "gone" })
    if (!found.page.options.copies) refuse({ kind: "copies_off" })
    const made = newArtifact()
    if (found.page.artifact) seed.keepCopy?.(found.page.artifact, made, place)
    return { artifact: made, version: 1 }
  }
  const liveHere = ({
    pageId,
    access,
  }: Extract<BringFrom, { kind: "live" }>): Brought => {
    const now = held(pageId)
    const { artifact, yourRole } = now.page
    if (yourRole !== "owner" && yourRole !== "build") refuse({ kind: "not_allowed" })
    checkAccessSeen(now, access)
    if (!artifact) {
      const made = newArtifact()
      const { what, at } = liveRelease(now)
      const newest = { version: 1, at, ...(what === undefined ? {} : { what }) }
      pages.set(pageId, {
        ...now,
        page: { ...now.page, artifact: made },
        releases: now.releases.map((each) =>
          each.releaseId === now.liveId ? { ...each, version: 1 } : each,
        ),
        newest,
      })
      return { artifact: made, version: 1 }
    }
    if (readyVersion(now)) refuse({ kind: "unpublished_versions" })
    return { artifact, version: now.newest.version }
  }
  const newArtifact = (): ArtifactRef => ({
    gatewayId: LOCAL_GATEWAY_ID,
    artifactId: newId("artifact"),
  })
  const brought = (from: BringFrom) =>
    from.kind === "copy" ? copied(from) : liveHere(from)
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
    publishedAmong: (artifacts) =>
      part.answer(
        () =>
          new Map(
            artifacts.flatMap((artifact) => {
              const page = pageFor(artifact)?.page
              return page?.state === "live"
                ? [[artifactRefKey(artifact), pageLink(page)]]
                : []
            }),
          ),
      ),
    pages: (gatewayId, after) =>
      part.answer(() => {
        const there = [...pages.values()].filter(
          ({ page }) => (page.artifact?.gatewayId ?? LOCAL_GATEWAY_ID) === gatewayId,
        )
        const { items, next } = pageOf(there, atOnce, after)
        return {
          pages: items.map((each) => summaryOf(shown(each))),
          ...(next ? { next } : {}),
        }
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
        return { items: items, ...(next ? { next } : {}) }
      }),
    building: (page) =>
      part.answer(() => {
        const now = held(page.pageId)
        return { page: withReady(page, shown(now).ready), clash: now.clash }
      }),
    visits: (pageId, span) =>
      part.answer(() => {
        const opens = new Map(held(pageId).visits.map((each) => [each.day, each.opens]))
        return Array.from({ length: span }, (_, ago) => {
          const day = dayAt(ports.now() - ago * dayLasts)
          return { day, opens: opens.get(day) ?? 0 }
        })
      }),
    contentCopies: (pageId, after) =>
      part.answer(() => {
        const { items, next } = pageOf(held(pageId).contents, atOnce, after)
        return { copies: items, ...(next ? { next } : {}) }
      }),
    bring: (requestId, from) => part.once(requestId, from, () => brought(from)),
    change: part.change,
    follow: part.follow,
  }
}

function followed({ kind, state, together }: HeldPage["page"]): PageTogether {
  const isCarried = kind === "doc" && state === "live" && together.on
  return isCarried ? { follows: "following", ...together } : together
}

function summaryOf(page: PublishedPage): PageSummary {
  const { options, together, ready, draft, badge, address, accessFixed, ...summary } =
    page
  void [options, together, ready, draft, badge, address, accessFixed]
  return summary
}

function firstPage(
  pageId: string,
  at: Pick<PublishedPage, "url" | "link">,
  { artifact, name, kind }: PublishOffer,
  { version, to: { access }, rules }: FirstPublish,
  you: string,
  now: number,
): HeldPage {
  const isPublic = access === "public"
  const isOpen = access !== "private"
  const releaseId = `${pageId}-first`
  return {
    page: {
      pageId,
      artifact,
      name,
      kind,
      ...at,
      state: "live",
      access,
      options: {
        ...rules.options,
        copies: access !== "link" && rules.options.copies,
        searchable: isPublic && rules.options.searchable,
      },
      together: {
        on: rules.together,
        change: 1,
        ...(isOpen ? { anyone: rules.anyone } : {}),
      },
      change: 1,
      yourRole: "owner",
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
        revision: 1,
      },
    ],
    clash: null,
    contents: [],
    visits: [],
    refuses: [],
  }
}
