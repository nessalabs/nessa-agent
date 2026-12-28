import { describe, expect, it } from "vitest"
import { answersTheRunnerBetweenTests } from "../../../test/answers-the-runner"
import {
  heldReducer,
  nothingHeld,
  type Held,
  type HeldEvent,
} from "../../cloud/model/held"
import {
  checkReachable,
  reachableStates,
  type Invariant,
} from "../../model/check-reachable"
import {
  buildingAwaits,
  clashStep,
  stepAfter,
  watchMerge,
  draftStep,
  mayBuild,
  nextDraft,
  peopleAwait,
  type Building,
  type MergeWatch,
  type WatchedRead,
} from "./building"
import type { PageClash } from "./clash"
import { withReady, type PublishedPage } from "./page"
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
    return clashWith(cloud, { kind: "merged", version: cloud.newest.version })
  }
  return clashWith(cloud, { kind: cloud.merging === null ? "not_started" : "merging" })
}

const clashChange = ({ change, newest, merging }: Cloud) =>
  change * 100 + newest.version * 10 + (merging === null ? 0 : 1)

function clashWith(cloud: Cloud, merge: PageClash["merge"]): PageClash {
  return {
    change: clashChange(cloud),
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
    address: { suggested: "trip", ending: "-sam.nessa.page", longest: 30 },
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
            atMs: 1,
            url: "https://draft.nessa.page",
            hasLive: draft.over === change,
          },
        }
      : {}),
    badge: false,
    serversCanRead: true,
  }
}

function builtFrom(page: Cloud, clash: Cloud): Building {
  return {
    page: withReady(pageOf(page), pageOf(clash).ready),
    clash: clashOf(clash),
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
      return isBehind(cloud) && press.overClash === clashChange(cloud)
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
    const building = page && clash ? builtFrom(page, clash) : undefined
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
      case "merge": {
        const step = building && clashStep(building)
        return step && "merge" in step ? pressed(state, step.merge) : undefined
      }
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

answersTheRunnerBetweenTests()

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

describe("whether the page still waits for a lost press", () => {
  const cloud: Cloud = { ...start.cloud, change: 3 }
  const settled: Building = { page: pageOf(cloud), clash: null }
  const { ready: _published, ...upToDate } = settled.page
  const draft = {
    releaseId: "draft-1",
    version: 2,
    by: "Sam",
    atMs: 1,
    url: "https://draft.nessa.page",
    hasLive: true,
  }
  const drafted = (releaseId: string, version = 2, hasLive = true): Building => ({
    page: { ...settled.page, draft: { ...draft, releaseId, version, hasLive } },
    clash: null,
  })
  const clashing = (merge: PageClash["merge"], change = 5): Building => ({
    ...settled,
    clash: { ...clashWith(cloud, merge), change },
  })
  const merge = { kind: "merge", pageId: "page", overClash: 5, access: "public" } as const
  const update = { kind: "update", pageId: "page", version: 7, over: 3 } as const
  const live = {
    kind: "make_live",
    pageId: "page",
    releaseId: "draft-1",
    over: 3,
    fromDraft: true,
  } as const
  const newDraft = {
    kind: "publish_draft",
    pageId: "page",
    artifact: { gatewayId: "local", artifactId: "trip" },
    version: 2,
  } as const
  const close = { kind: "close_draft", pageId: "page", releaseId: "draft-1" } as const

  it.each<[string, PageChange, Building, boolean]>([
    ["a merge that did not arrive", merge, clashing({ kind: "not_started" }), true],
    ["a second merge that did not arrive", merge, clashing({ kind: "failed" }), true],
    ["a merge that is running", merge, clashing({ kind: "merging" }, 6), false],
    ["a merge that ran and failed", merge, clashing({ kind: "failed" }, 7), false],
    ["a merge over an older clash", merge, clashing({ kind: "not_started" }, 9), false],
    ["a merge of nothing", merge, settled, false],
    [
      "a merge from before the page went private",
      merge,
      {
        ...clashing({ kind: "not_started" }),
        page: { ...settled.page, access: "private" },
      },
      false,
    ],
    ["a publish", update, clashing({ kind: "merged", version: 7 }), true],
    [
      "a publish of an older merge",
      update,
      clashing({ kind: "merged", version: 8 }),
      false,
    ],
    ["a publish that arrived", update, settled, false],
    ["a publish of a draft", live, drafted("draft-1"), true],
    [
      "a publish of a draft that arrived",
      live,
      { ...settled, page: { ...settled.page, change: 4 } },
      false,
    ],
    ["going back to a version", { ...live, releaseId: "release-1" }, settled, true],
    [
      "an update",
      { ...update, version: settled.page.ready?.version ?? 0 },
      settled,
      true,
    ],
    [
      "a press that is not about versions",
      { kind: "invite", pageId: "page", email: "ana@example.com", role: "edit" },
      settled,
      true,
    ],
    ["a publish of a draft now old", live, drafted("draft-1", 2, false), false],
    [
      "a publish of a draft over an older page",
      { ...live, over: 2 },
      drafted("draft-1"),
      false,
    ],
    ["a draft", newDraft, settled, true],
    ["a draft that arrived", newDraft, drafted("draft-1"), false],
    [
      "a draft that replaces one",
      { ...newDraft, replaces: "draft-0" },
      drafted("draft-0", 1),
      true,
    ],
    [
      "a draft of a version now published",
      newDraft,
      { page: upToDate, clash: null },
      false,
    ],
    ["closing a draft", close, drafted("draft-1"), true],
    ["closing a draft that is closed", close, settled, false],
    ["closing a draft since replaced", close, drafted("draft-2"), false],
  ])("[BUILDUI-006|test|awaits] %s", (_, press, building, waits) => {
    expect(buildingAwaits(building, press)).toBe(waits)
  })

  it("[BUILDUI-006|test|awaits] people wait for an invite until they are on the list, and for a removal until they are not", () => {
    const ana = {
      personId: "ana",
      name: "Ana",
      email: "Ana@example.com",
      role: "build",
      state: "invited",
      here: false,
      revision: 2,
    } as const
    const invite = {
      kind: "invite",
      pageId: "page",
      email: "ana@example.com",
      role: "build",
    } as const
    const remove = { kind: "remove_person", pageId: "page", personId: "ana" } as const
    expect(peopleAwait([], invite)).toBe(true)
    expect(peopleAwait([ana], invite)).toBe(false)
    expect(peopleAwait([{ ...ana, role: "comment" }], invite)).toBe(true)
    expect(peopleAwait([ana], { ...remove, overPerson: 2 })).toBe(true)
    expect(peopleAwait([ana], { ...remove, overPerson: 1 })).toBe(false)
    expect(peopleAwait([], { ...remove, overPerson: 2 })).toBe(false)
  })

  it("[BUILDUI-002|test|later-version] a version made after the merge is the one that is published", () => {
    const later = clashing({ kind: "merged", version: 7 })
    const step = clashStep({
      ...later,
      page: { ...later.page, ready: { version: 9, at: 1 } },
    })
    expect(step).toMatchObject({ version: 9, publish: { version: 9, over: 3 } })
  })

  it("[BUILDUI-002|test|merged-through-the-gateway] only a newer version on the live page that was watched merging is the merged one", () => {
    const at = (version: number, over: Partial<PublishedPage> = {}): Building => ({
      page: { ...pageOf(cloud), ready: { version, at: 1 }, ...over },
      clash: null,
    })
    const after = (merge: PageClash["merge"], ...reads: readonly Building[]) => {
      const first = { ...at(4), clash: clashWith(cloud, merge) }
      const press = { kind: "none" } as const
      let watch = watchMerge(null, { ...first, press })
      for (const read of reads) watch = watchMerge(watch, { ...read, press })
      return stepAfter(watch, reads.at(-1) ?? first)
    }
    const merging = { kind: "merging" } as const
    expect(after(merging, at(5))).toMatchObject({
      kind: "merged",
      version: 5,
      publish: { kind: "update", version: 5 },
    })
    const { ready: _published, ...upToDate } = at(5).page
    const settledReads: readonly (readonly [PageClash["merge"], ...Building[]])[] = [
      [{ kind: "not_started" }, at(5)],
      [{ kind: "failed" }, at(5)],
      [merging, at(4)],
      [merging, at(5), { page: upToDate, clash: null }],
      [merging, at(5, { state: "down" })],
      [merging, at(5, { pageId: "another" })],
    ]
    for (const [merge, ...reads] of settledReads)
      expect(after(merge, ...reads)).toEqual({ kind: "settled" })
    expect(stepAfter(null, at(5))).toEqual({ kind: "settled" })
    const again = { ...at(4), clash: clashWith(cloud, { kind: "not_started" }) }
    expect(after(merging, again)).toEqual(clashStep(again))
  })

  it("[BUILDUI-002|test|merged-through-the-gateway] a retry that got lost and is then seen failed is not a merge running", () => {
    const failed = clashWith(cloud, { kind: "failed" })
    const at = (version: number, clash: PageClash | null): Building => ({
      page: { ...pageOf(cloud), ready: { version, at: 1 } },
      clash,
    })
    const step = clashStep(at(4, failed))
    if (step.kind !== "failed") throw new Error("Nothing to merge again")
    const held = { id: "press", change: step.merge }
    const lost = { kind: "unsure", refusal: { kind: "unanswered" }, ...held } as const
    const pressed = at(4, failed)
    const seen = (building: Building, press: WatchedRead["press"]): WatchedRead => ({
      ...building,
      press,
    })
    const sending = { kind: "sending", again: false, ...held } as const
    const sent = watchMerge(null, seen(pressed, sending))
    const unsure = watchMerge(sent, seen(pressed, lost))
    expect(unsure?.isRunning).toBe(true)
    const later = [at(4, failed), at(5, null)]
    const watch = later.reduce((now, read) => watchMerge(now, seen(read, lost)), unsure)
    expect(stepAfter(watch, later[1] ?? pressed)).toEqual({ kind: "settled" })
    const refused = {
      kind: "refused",
      refusal: { kind: "changed_since" },
      ...held,
    } as const
    expect(watchMerge(sent, seen(pressed, refused))?.isRunning).toBe(false)
    const invite = { kind: "invite", pageId: "p", email: "a@b.co", role: "view" } as const
    const other = { kind: "sending", again: false, id: "press", change: invite } as const
    expect(watchMerge(null, seen(pressed, other))?.isRunning).toBe(false)
  })

  interface Bounds {
    readonly versionAndClash: "together" | "apart"
    readonly answers: "at once" | "held up"
    readonly mostMerges: number
    readonly mayCloseOrTurnBack: boolean
  }

  const everyOrder = ({
    versionAndClash,
    answers,
    mostMerges,
    mayCloseOrTurnBack,
  }: Bounds) => {
    interface Told {
      readonly version: number
      readonly merge: "not_started" | "merging" | "failed" | null
      readonly together: readonly number[]
      readonly hasHersAgain: boolean
      readonly isFromHere: boolean
      readonly isPublished?: boolean
    }
    interface Reading {
      readonly seq: number
      readonly page?: PublishedPage
      readonly answer?: Building
    }
    interface Box {
      readonly gateway: Told
      readonly held: Held<Building, PageChange>
      readonly reads: readonly Reading[]
      readonly hasArrived: boolean
      readonly merges: number
      readonly hasMergedElsewhere: boolean
      readonly watch: MergeWatch | null
    }
    type Event = HeldEvent<Building, PageChange>
    const changeAt = ({ hasHersAgain, isPublished }: Told) =>
      1 + (hasHersAgain ? 1 : 0) + (isPublished ? 1 : 0)
    const readyAt = ({ version, isPublished }: Told) =>
      isPublished ? undefined : { version, at: 1 }
    const pageAt = (gateway: Told): PublishedPage =>
      withReady({ ...pageOf(cloud), change: changeAt(gateway) }, readyAt(gateway))
    const clashAt = ({ merge, version, hasHersAgain }: Told): PageClash | null =>
      merge && {
        ...clashWith(cloud, { kind: merge }),
        change: version * 4 + (merge === "not_started" ? 0 : 2) + (hasHersAgain ? 1 : 0),
      }
    const checkedOut = (gateway: Told, isFromHere: boolean): Told => ({
      ...gateway,
      isFromHere,
      version: gateway.version + (gateway.merge === "failed" ? 0 : 1),
      merge: "merging",
    })
    const told = (box: Box, ...events: readonly Event[]): Box => {
      const held = events.reduce(heldReducer, box.held)
      const { from, shown } = held.read
      const reads = box.reads.filter(({ seq }) => seq >= from && seq > shown)
      return { ...box, held, reads }
    }
    const asks = (box: Box): Box => {
      const asked = told(box, { type: "ask" })
      return { ...asked, reads: [...asked.reads, { seq: asked.held.read.asked }] }
    }
    const without = (box: Box, seq: number): Box => ({
      ...box,
      reads: box.reads.filter((read) => read.seq !== seq),
    })
    const drawn = (box: Box): Box => {
      const { value } = box.held.read
      if (!value) return box
      const watch = watchMerge(box.watch, { ...value, press: box.held.change })
      return watch === box.watch ? box : drawn({ ...box, watch })
    }
    const look = ({ held, watch }: Box) => {
      const { value } = held.read
      if (!value) throw new Error("Nothing was read")
      return stepAfter(watch, value)
    }
    const next = (box: Box): readonly Box[] => {
      const { gateway, held, reads, hasArrived, merges } = box
      const { change } = held
      const steps: Box[] = []
      if (reads.length < 2) steps.push(asks(box))
      for (const { seq, page, answer } of reads) {
        const rest = without(box, seq)
        if (answer) {
          steps.push(told(rest, { type: "answer", seq, value: answer }))
          continue
        }
        if (page) {
          const value = {
            page:
              versionAndClash === "together" ? withReady(page, readyAt(gateway)) : page,
            clash: clashAt(gateway),
          }
          const held = { seq, page, answer: value }
          steps.push(
            answers === "at once"
              ? told(rest, { type: "answer", seq, value })
              : { ...box, reads: reads.map((read) => (read.seq === seq ? held : read)) },
          )
          continue
        }
        const seen = { seq, page: pageAt(gateway) }
        steps.push({
          ...box,
          reads: reads.map((read) => (read.seq === seq ? seen : read)),
        })
        steps.push(told(rest, { type: "fail", seq, error: "offline" }))
      }
      const step = look(box)
      const unanswered = { kind: "unanswered" } as const
      const refused = { kind: "paused" } as const
      const send = (change: PageChange): Box => ({
        ...told(box, { type: "send", id: `press-${merges}-${change.kind}`, change }),
        hasArrived: false,
        merges: change.kind === "merge" ? merges + 1 : merges,
      })
      if (change.kind === "none" || change.kind === "refused") {
        if (merges < mostMerges && "merge" in step) steps.push(send(step.merge))
        if (step.kind === "merged") steps.push(send(step.publish))
      }
      if (change.kind === "unsure") {
        steps.push(asks(told(box, { type: "dismiss" })))
        steps.push(told(box, { type: "retry" }))
      }
      if (change.kind === "sending") {
        const { id, change: asked } = change
        const fits =
          asked.kind === "merge"
            ? asked.overClash === clashAt(gateway)?.change && gateway.merge !== "merging"
            : asked.kind === "update" && asked.over === changeAt(gateway)
        if (hasArrived) steps.push(asks(told(box, { type: "done", id })))
        else if (!fits)
          steps.push(asks(told(box, { type: "refuse", id, refusal: refused })))
        else if (asked.kind === "merge") {
          steps.push({ ...box, hasArrived: true, gateway: checkedOut(gateway, true) })
        } else if (
          asked.kind !== "update" ||
          gateway.merge !== null ||
          !gateway.together.includes(asked.version)
        )
          throw new Error("A version without both changes went live")
        else
          steps.push({
            ...box,
            hasArrived: true,
            gateway: { ...gateway, isPublished: true },
          })
        if (!hasArrived)
          steps.push(asks(told(box, { type: "refuse", id, refusal: refused })))
        steps.push(asks(told(box, { type: "refuse", id, refusal: unanswered })))
      }
      if (gateway.merge === "merging") {
        const version = gateway.version + 1
        const together = [...gateway.together, version]
        steps.push({ ...box, gateway: { ...gateway, version, together, merge: null } })
        steps.push({ ...box, gateway: { ...gateway, merge: "failed" } })
      }
      const isApart = gateway.merge === "not_started" || gateway.merge === "failed"
      if (isApart && !box.hasMergedElsewhere)
        steps.push({
          ...box,
          hasMergedElsewhere: true,
          gateway: checkedOut(gateway, false),
        })
      if (!gateway.hasHersAgain && !gateway.isPublished)
        steps.push({
          ...box,
          gateway: { ...gateway, hasHersAgain: true, merge: "not_started" },
        })
      return steps.map((step) => drawn(step))
    }
    const start = (merge: "not_started" | "failed"): Box => {
      const gateway: Told = {
        version: 4,
        merge,
        together: [],
        hasHersAgain: false,
        isFromHere: false,
      }
      const value = { page: pageAt(gateway), clash: clashAt(gateway) }
      const box = asks({
        gateway,
        held: nothingHeld(),
        reads: [],
        hasArrived: false,
        merges: 0,
        hasMergedElsewhere: false,
        watch: null,
      })
      return drawn(told(without(box, 1), { type: "answer", seq: 1, value }))
    }
    const reached = new Set<string>()
    const known = new Set<string>()
    const pageName = (page?: PublishedPage) =>
      page && `${page.ready?.version ?? "none"} ${page.change}`
    const clashName = (clash?: PageClash | null) =>
      clash && `${clash.merge.kind} ${clash.change}`
    const nameOf = (box: Box) => {
      const { gateway, held, reads, hasArrived, merges, watch } = box
      const { shown, from, value, failed } = held.read
      const { change } = held
      const pressed = change.kind === "none" ? undefined : change
      return [
        `${gateway.version} ${gateway.merge} ${gateway.together.join("+")}`,
        `${gateway.hasHersAgain} ${gateway.isPublished} ${gateway.isFromHere}`,
        `${hasArrived} ${merges} ${box.hasMergedElsewhere}`,
        `${change.kind} ${change.kind === "sending" && change.again} ${pressed?.id} ${JSON.stringify(pressed?.change)}`,
        `${shown < from} ${failed !== undefined}`,
        `${pageName(value?.page)} ${clashName(value?.clash)}`,
        ...reads.map(({ page, answer }) =>
          answer
            ? `told ${pageName(answer.page)} ${clashName(answer.clash)}`
            : pageName(page),
        ),
        `watch ${watch?.isRunning} ${watch?.press?.id} ${watch?.press?.wasRunning}`,
        `${pageName(watch?.last.page)} ${clashName(watch?.last.clash)}`,
        `${watch?.last.page === value?.page}`,
      ].join("; ")
    }
    const waiting = [start("not_started"), start("failed")]
    for (let box = waiting.pop(); box; box = waiting.pop()) {
      const name = nameOf(box)
      if (known.has(name)) continue
      known.add(name)
      const step = look(box)
      reached.add(step.kind)
      const hasReady = box.held.read.value?.page.ready !== undefined
      if (
        (!mayCloseOrTurnBack &&
          step.kind === "settled" &&
          hasReady &&
          box.gateway.isFromHere) ||
        (step.kind === "merged" && !box.gateway.together.includes(step.version))
      )
        throw new Error(`The box says ${step.kind} in ${name}`)
      const following = next(box)
      if (
        !mayCloseOrTurnBack &&
        step.kind === "merged" &&
        !box.gateway.hasHersAgain &&
        following.some((each) => look(each).kind === "merging")
      )
        throw new Error(`A finished merge runs again after ${name}`)
      waiting.push(...following)
    }
    return reached
  }

  it("[BUILDUI-002|test|merged-through-the-gateway] in every order of two merges here, one in another window, another publish, overlapping reads and answers, only a version with both is called merged or goes live, and a merge asked for here is neither dropped nor running again", () => {
    const reached = everyOrder({
      versionAndClash: "together",
      answers: "at once",
      mostMerges: 2,
      mayCloseOrTurnBack: false,
    })
    expect([...reached].sort()).toEqual([
      "behind",
      "failed",
      "merged",
      "merging",
      "settled",
    ])
  }, 60_000)

  it("[BUILDUI-002|test|answers-held-up] only a version with both is called merged or goes live, also when an older answer arrives after a newer one", () => {
    const reached = everyOrder({
      versionAndClash: "together",
      answers: "held up",
      mostMerges: 1,
      mayCloseOrTurnBack: true,
    })
    expect(reached).toContain("merged")
  }, 60_000)

  it("[BUILDUI-002|test|read-apart-is-caught] calls a version merged that is not when the version and the clash come from two answers", () => {
    expect(() =>
      everyOrder({
        versionAndClash: "apart",
        answers: "at once",
        mostMerges: 2,
        mayCloseOrTurnBack: true,
      }),
    ).toThrow("The box says merged")
  }, 60_000)

  it("[BUILDUI-003|test|who-builds] only the owner and builders build", () => {
    const roles = ["owner", "build", "edit", "comment", "view"] as const
    expect(roles.filter((yourRole) => mayBuild({ ...settled.page, yourRole }))).toEqual([
      "owner",
      "build",
    ])
  })
})
