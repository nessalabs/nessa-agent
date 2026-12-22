import { describe, expect, it } from "vitest"
import {
  checkReachable,
  reachableStates,
  type Invariant,
} from "../../model/check-reachable"
import { clashStep, draftStep, nextDraft, type Building } from "./building"
import type { PageClash } from "./clash"
import type { PublishedPage } from "./page"
import type { PageChange } from "./page-change"

const mine = 1
const hers = [2, 4] as const

interface Release {
  readonly has: number
  readonly over: number
}

interface Cloud {
  readonly has: number
  readonly change: number
  readonly seen: number
  readonly draft: Release | null
  readonly newest: Release & { readonly version: number }
  readonly merging: Release | null
}

interface World {
  readonly cloud: Cloud
  readonly page: Cloud | null
  readonly clash: Cloud | null
  readonly press: PageChange | null
  readonly drafted: boolean
}

type Step =
  | "she publishes"
  | "look at the page"
  | "look at the clash"
  | "merge"
  | "the agent saves"
  | "publish the merge"
  | "publish the draft"
  | "make a draft"
  | "the cloud answers"

const steps: readonly Step[] = [
  "she publishes",
  "look at the page",
  "look at the clash",
  "merge",
  "the agent saves",
  "publish the merge",
  "publish the draft",
  "make a draft",
  "the cloud answers",
]

const start: World = {
  cloud: {
    has: 0,
    change: 1,
    seen: 0,
    draft: null,
    newest: { has: mine, over: 1, version: 2 },
    merging: null,
  },
  page: null,
  clash: null,
  press: null,
  drafted: false,
}

const isBehind = ({ newest, change }: Cloud) => newest.over !== change
const hasMerged = ({ newest }: Cloud) => newest.version > 2

function clashOf(cloud: Cloud): PageClash | null {
  if (cloud.newest.has === cloud.has) return null
  if (!isBehind(cloud)) {
    if (!hasMerged(cloud)) return null
    return clashWith({ kind: "merged", version: cloud.newest.version })
  }
  return clashWith({ kind: cloud.merging === null ? "not_started" : "merging" })
}

function clashWith(merge: PageClash["merge"]): PageClash {
  return {
    theirs: { personId: "maya", by: "Maya", at: 1 },
    yours: { personId: "you", at: 2 },
    merge,
  }
}

function pageOf({ change, newest, draft }: Cloud): PublishedPage {
  return {
    pageId: "page",
    artifact: { gatewayId: "local", artifactId: "trip" },
    name: "Trip planner",
    kind: "app",
    url: "https://trip.nessa.page",
    state: "live",
    access: "public",
    change,
    yourRole: "owner",
    options: { copies: true, searchable: false },
    together: { on: true, change: 1 },
    ready: { version: newest.version, at: 1 },
    ...(draft
      ? {
          draft: {
            releaseId: `${draft.has}`,
            by: "Sam",
            at: 1,
            url: "https://draft.nessa.page",
            hasLive: draft.over === change,
          },
        }
      : {}),
    badge: false,
    serversCanRead: true,
  }
}

interface Screen {
  readonly pageFirst: boolean
  readonly mergeOffer: (building: Building) => PageChange | undefined
  readonly draftOffer: (page: PublishedPage) => PageChange | undefined
}

const built: Screen = {
  pageFirst: true,
  mergeOffer: (building) => {
    const step = clashStep(building)
    return step.kind === "merged" ? step.publish : undefined
  },
  draftOffer: (page) => {
    const step = draftStep(page)
    return step.kind === "open" ? step.publish : undefined
  },
}

function goLive(cloud: Cloud, has: number): Cloud {
  const change = cloud.change + 1
  const wasNewest = cloud.newest.has === has
  return {
    ...cloud,
    has,
    change,
    seen: cloud.seen | has,
    newest: wasNewest ? { ...cloud.newest, over: change } : cloud.newest,
  }
}

function answered(cloud: Cloud, press: PageChange): Cloud {
  switch (press.kind) {
    case "update":
      return press.over === cloud.change ? goLive(cloud, cloud.newest.has) : cloud
    case "make_live": {
      const { draft } = cloud
      if (press.over !== cloud.change || press.releaseId !== `${draft?.has}`) return cloud
      return draft ? { ...goLive(cloud, draft.has), draft: null } : cloud
    }
    case "publish_draft": {
      const { has, over } = cloud.newest
      return { ...cloud, draft: { has, over } }
    }
    case "merge":
      return isBehind(cloud)
        ? { ...cloud, merging: { has: cloud.has, over: cloud.change } }
        : cloud
    default:
      return cloud
  }
}

function world({ pageFirst, mergeOffer, draftOffer }: Screen) {
  const pressed = (state: World, press: PageChange | undefined) =>
    press && !state.press ? { ...state, press } : undefined
  return (state: World, step: Step): World | undefined => {
    const { cloud, page, clash, press } = state
    const building =
      page && clash ? { page: pageOf(page), clash: clashOf(clash) } : undefined
    switch (step) {
      case "she publishes": {
        const hersNext = hers.find((bit) => !(cloud.seen & bit))
        return hersNext
          ? { ...state, cloud: goLive(cloud, cloud.has | hersNext) }
          : undefined
      }
      case "look at the page":
        return pageFirst
          ? { ...state, page: cloud, clash: null }
          : clash && !page
            ? { ...state, page: cloud }
            : undefined
      case "look at the clash":
        return pageFirst
          ? page && !clash
            ? { ...state, clash: cloud }
            : undefined
          : { ...state, clash: cloud, page: null }
      case "merge":
        return building && clashStep(building).kind === "behind"
          ? pressed(state, { kind: "merge", pageId: "page" })
          : undefined
      case "the agent saves": {
        const { merging, newest } = cloud
        if (merging === null) return undefined
        const has = newest.has | merging.has
        const { over } = merging
        const version = newest.version + 1
        return version > 5
          ? undefined
          : {
              ...state,
              cloud: { ...cloud, newest: { has, over, version }, merging: null },
            }
      }
      case "publish the merge":
        return building ? pressed(state, mergeOffer(building)) : undefined
      case "publish the draft":
        return page ? pressed(state, draftOffer(pageOf(page))) : undefined
      case "make a draft": {
        const next = page ? nextDraft(pageOf(page)) : undefined
        const drafted = pressed(state, next)
        return drafted && !state.drafted ? { ...drafted, drafted: true } : undefined
      }
      case "the cloud answers":
        return press
          ? {
              ...state,
              cloud: answered(cloud, press),
              press: null,
              page: null,
              clash: null,
            }
          : undefined
    }
  }
}

const nothingLost: Invariant<World, Step> = {
  name: "what people saw is still there",
  check: ({ cloud }) => (cloud.has & cloud.seen) === cloud.seen,
}

const check = (screen: Partial<Screen>) =>
  checkReachable<World, Step>({
    initial: start,
    actions: steps,
    step: world({ ...built, ...screen }),
    invariants: [nothingLost],
    maxStates: 500_000,
  })

describe("two people build one app", () => {
  it("[BUILDUI-001|test|two-builders] no order of publishes, looks and merges loses a change", () => {
    const result = check({})
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
  })

  it("[BUILDUI-001|test|both-changes-go-live] both changes can go live by a merge and by a draft", () => {
    const { states, truncated } = reachableStates<World, Step>({
      initial: start,
      actions: steps,
      step: world(built),
      maxStates: 500_000,
    })
    expect(truncated).toBe(false)
    const together = states.filter(({ state }) => state.cloud.has === (mine | 2 | 4))
    for (const step of ["publish the merge", "publish the draft"] as const)
      expect(together.some(({ path }) => path.includes(step))).toBe(true)
  })

  it("[BUILDUI-001|test|clash-read-first-is-caught] fails when the clash is read before the page", () => {
    expect(check({ pageFirst: false }).violation?.invariant).toBe(nothingLost.name)
  })

  it("[BUILDUI-001|test|unmerged-is-caught] fails when a version is published before it is merged", () => {
    const ignoresTheClash = ({ page }: Building): PageChange => ({
      kind: "update",
      pageId: page.pageId,
      version: page.ready?.version ?? 0,
      over: page.change,
    })
    expect(check({ mergeOffer: ignoresTheClash }).violation?.invariant).toBe(
      nothingLost.name,
    )
  })

  it("[BUILDUI-001|test|old-draft-is-caught] fails when a draft without the live version is offered", () => {
    const ignoresItsAge = (page: PublishedPage) => {
      if (!page.draft) return undefined
      const step = draftStep({ ...page, draft: { ...page.draft, hasLive: true } })
      return step.kind === "open" ? step.publish : undefined
    }
    expect(check({ draftOffer: ignoresItsAge }).violation?.invariant).toBe(
      nothingLost.name,
    )
  })
})
