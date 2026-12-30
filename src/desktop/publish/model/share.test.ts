import { describe, expect, it } from "vitest"
import type { HeldChange } from "../../cloud/model/held"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import { updateStep } from "./building"
import type { PageClash } from "./clash"
import {
  keepsUp,
  type PageFollows,
  type PageState,
  type PublishedPage,
  type PublishStanding,
  type PublishStop,
} from "./page"
import type { PageChange } from "./page-change"
import type { PagePerson } from "./people"
import {
  afterGoingPrivate,
  firstAccess,
  nextStepToPrivate,
  openChange,
  pageAsPressed,
  peopleAsPressed,
  shareLabel,
  shareScreen,
  type AfterGoing,
  type GoingPrivate,
  type PrivateStep,
} from "./share"

const artifact = { gatewayId: "here", artifactId: "trip" }
const page: PublishedPage = {
  pageId: "page",
  artifact,
  name: "Trip planner",
  kind: "app",
  url: "https://trip-sam.nessa.page",
  state: "live",
  access: "public",
  change: 1,
  yourRole: "owner",
  options: { copies: false, searchable: false },
  together: { on: true, anyone: "view", change: 1 },
  badge: true,
  address: { suggested: "trip", ending: "-sam.nessa.page", longest: 30 },
}
const person = (personId: string, role: PagePerson["role"] = "edit"): PagePerson => ({
  personId,
  name: personId,
  role,
  state: "joined",
  here: false,
  revision: 1,
})
const offer = {
  artifact,
  name: "Trip planner",
  kind: "app",
  version: 1,
  address: { suggested: "trip", ending: "-sam.nessa.page", longest: 30 },
  rules: {
    options: { copies: false, searchable: false },
    together: true,
    anyone: "view",
  },
} as const
const of = (standing: PublishStanding) => shareScreen({ standing }).kind

describe("which version the Share box offers", () => {
  const ready = { version: 4, what: "Costs", at: 1 }
  const clash = (merge: PageClash["merge"]): PageClash => ({
    change: 1,
    theirs: { personId: "maya", by: "Maya", at: 1 },
    yours: { personId: "you", at: 2 },
    merge,
  })

  it("[PAGEUI-006|test|merged-over-stale-ready] never offers the version from before the merge", () => {
    const seen = { ...page, change: 6, ready }
    expect(updateStep({ page: seen, clash: null })).toMatchObject({
      version: 4,
      what: "Costs",
      publish: { kind: "update", version: 4, over: 6 },
    })
    const merged = updateStep({
      page: seen,
      clash: clash({ kind: "merged", version: 5 }),
    })
    expect(merged).toMatchObject({ version: 5, publish: { version: 5, over: 6 } })
    expect(merged).not.toHaveProperty("what")
    for (const kind of ["not_started", "merging", "failed"] as const)
      expect(updateStep({ page: seen, clash: clash({ kind }) }).kind).toBe("merge")
    expect(updateStep({ page, clash: null }).kind).toBe("none")
  })
})

describe("a page that keeps up with its document", () => {
  const ready = { version: 4, at: 1 }
  const states: readonly PageState[] = ["unpublished", "live", "down", "stopped"]
  const ways: readonly (PageFollows | undefined)[] = [
    undefined,
    "following",
    "waiting",
    "stopped",
  ]
  const every = (["app", "doc"] as const).flatMap((kind) =>
    states.flatMap((state) =>
      [true, false].flatMap((on) =>
        ways.map((follows) => ({
          ...page,
          kind,
          state,
          ready,
          together: { on, change: 1, ...(follows ? { follows } : {}) },
        })),
      ),
    ),
  )

  it("[PAGEUI-014|test|no-update-while-it-follows] asks for no Update exactly while a live document follows", () => {
    const quiet = every.filter((each) => keepsUp(each))
    expect(quiet.map(({ together }) => together.follows)).toEqual([
      "following",
      "waiting",
    ])
    for (const each of every) {
      const isQuiet =
        each.kind === "doc" &&
        each.state === "live" &&
        each.together.on &&
        (each.together.follows === "following" || each.together.follows === "waiting")
      expect(updateStep({ page: each, clash: null }).kind).toBe(
        isQuiet ? "none" : "ready",
      )
      if (each.state === "live")
        expect(shareLabel({ kind: "page", page: each })).toBe(
          isQuiet ? "share" : "update",
        )
    }
  })
})

describe("which screen the Share box shows", () => {
  it("[PAGEUI-001|test|every-standing] shows one screen for every standing", () => {
    const stops: readonly PublishStop[] = [
      { kind: "signed_out" },
      { kind: "username_needed" },
      { kind: "paused" },
      { kind: "limit_reached", limit: "pages", most: 10 },
    ]
    for (const stopped of stops)
      expect(of({ kind: "no_page", offer, stopped })).toBe("stop")
    expect(of({ kind: "no_page", offer })).toBe("first")
    expect(of({ kind: "page", page })).toBe("live")
    expect(of({ kind: "page", page: { ...page, state: "down" } })).toBe("down")
    expect(of({ kind: "page", page: { ...page, state: "unpublished" } })).toBe("down")
    expect(of({ kind: "page", page: { ...page, state: "stopped" } })).toBe("stopped")
  })

  it("[PAGEUI-001|test|toolbar-label] names the toolbar button after what it would do", () => {
    const ready = { version: 4, at: 1 }
    expect(shareLabel({ kind: "no_page", offer })).toBe("publish")
    expect(shareLabel({ kind: "page", page })).toBe("share")
    expect(shareLabel({ kind: "page", page: { ...page, ready } })).toBe("update")
    expect(shareLabel({ kind: "page", page: { ...page, ready, state: "down" } })).toBe(
      "publish",
    )
  })

  it("[PAGEUI-002|test|first-access] starts an app public and a doc private", () => {
    expect(firstAccess(offer)).toBe("public")
    expect(firstAccess({ ...offer, kind: "doc" })).toBe("private")
  })
})

describe("what a control shows while a change is open", () => {
  const options = { copies: true, searchable: false }
  const setOptions = { kind: "set_options", pageId: "page", options, over: 1 } as const
  const refusal = { kind: "paused" } as const
  const pressed = (change: HeldChange<PageChange>) =>
    pageAsPressed(page, openChange(change)).options.copies

  it("[PAGEUI-005|test|pressed-value] shows what was pressed until it is settled or refused", () => {
    const held = { id: "c1", change: setOptions }
    expect(pressed({ kind: "sending", ...held, again: false })).toBe(true)
    expect(pressed({ kind: "unsure", ...held, refusal })).toBe(true)
    expect(pressed({ kind: "confirming", ...held })).toBe(true)
    expect(pressed({ kind: "refused", ...held, refusal })).toBe(false)
    expect(pressed({ kind: "none" })).toBe(false)
  })

  it("[PAGEUI-005|test|pressed-parts] shows a pressed role, shared use and who can unlock", () => {
    const people = [person("maya"), person("tom")]
    const role = {
      kind: "set_role",
      pageId: "page",
      personId: "tom",
      role: "view",
      overPerson: 1,
    } as const
    expect(peopleAsPressed(people, role).map((each) => each.role)).toEqual([
      "edit",
      "view",
    ])
    const alone = { kind: "set_together", pageId: "page", on: false, overTogether: 1 }
    expect(pageAsPressed(page, alone as PageChange).together).toEqual({
      ...page.together,
      on: false,
    })
  })
})

interface Server {
  readonly isPrivate: boolean
  readonly fixed: boolean
  readonly change: number
  readonly people: readonly PagePerson[]
}

type Open = "none" | "sending" | "unsure" | "confirming" | "refused"

interface World {
  readonly server: Server
  readonly seen: Server
  readonly going: GoingPrivate | null
  readonly open: Open
  readonly sent: PrivateStep | null
  readonly reached: boolean
  readonly others: number
  readonly presses: number
  readonly invited: boolean
  readonly aside: boolean
  readonly closed: boolean
  readonly stopped: boolean
  readonly byOthers: boolean
  readonly finished: Server | null
  readonly forNothing: boolean
}

type Step =
  | "press"
  | "done"
  | "done-unheard"
  | "lost"
  | "refused"
  | "retry"
  | "put-aside"
  | "close"
  | "read"
  | "others-invite"
  | "others-change-page"
  | "others-change-maya"
  | "others-make-private"
  | "others-add-content"

type Rule = (
  going: GoingPrivate,
  seen: PublishedPage,
  people: readonly PagePerson[],
  open: Open,
) => AfterGoing

const steps: readonly Step[] = [
  "press",
  "done",
  "done-unheard",
  "lost",
  "refused",
  "retry",
  "put-aside",
  "close",
  "read",
  "others-invite",
  "others-change-page",
  "others-change-maya",
  "others-make-private",
  "others-add-content",
]
const leftOut = ["maya", "tom"]
const server: Server = {
  isPrivate: false,
  fixed: false,
  change: 1,
  people: [person("you", "owner"), person("maya"), person("tom"), person("ana")],
}
const start: World = {
  server,
  seen: server,
  going: null,
  open: "none",
  sent: null,
  reached: false,
  others: 0,
  presses: 0,
  invited: false,
  aside: false,
  closed: false,
  stopped: false,
  byOthers: false,
  finished: null,
  forNothing: false,
}
const pageOf = ({ isPrivate, fixed, change }: Server): PublishedPage => ({
  ...page,
  access: isPrivate ? "private" : "public",
  ...(fixed ? { accessFixed: "shared_content" as const } : {}),
  change,
})

function perform(state: Server, step: PrivateStep): Server | undefined {
  if (step.kind === "make_private")
    return step.over === state.change && !state.isPrivate && !state.fixed
      ? { ...state, isPrivate: true, change: state.change + 1 }
      : undefined
  const found = state.people.find((each) => each.personId === step.personId)
  return found?.revision === step.overPerson
    ? {
        ...state,
        people: state.people.filter((each) => each.personId !== step.personId),
      }
    : undefined
}

function worldWith(rule: Rule, putAsideStops = true, closingStops = false) {
  const send = (state: World, change: PrivateStep): World => ({
    ...state,
    open: "sending",
    sent: change,
    reached: false,
    forNothing: state.seen.fixed && !state.seen.isPrivate,
  })
  const settle = (state: World): World => {
    if (!state.going) return state
    const next = rule(state.going, pageOf(state.seen), state.seen.people, state.open)
    if (next.kind === "wait") return state
    if (next.kind === "send") return send(state, next.change)
    return {
      ...state,
      going: null,
      finished: next.kind === "done" ? state.seen : null,
    }
  }
  const step = (state: World, action: Step): World | undefined => {
    const next = moved(state, action)
    return next && settle(next)
  }
  const moved = (state: World, action: Step): World | undefined => {
    const { open, sent } = state
    switch (action) {
      case "press": {
        if (state.presses === 2 || (open !== "none" && open !== "refused"))
          return undefined
        const going = { pageId: "page", leftOut }
        const change = nextStepToPrivate(pageOf(state.seen), state.seen.people, leftOut)
        if (change.kind !== "send") return undefined
        const pressed = {
          ...state,
          going,
          aside: false,
          closed: false,
          stopped: false,
          finished: null,
          presses: state.presses + 1,
        }
        const first = rule(going, pageOf(state.seen), state.seen.people, "none")
        return send(pressed, first.kind === "send" ? first.change : change.change)
      }
      case "done":
      case "done-unheard": {
        if (open !== "sending" || !sent) return undefined
        const after = state.reached ? state.server : perform(state.server, sent)
        if (!after) return { ...state, open: "refused" }
        return {
          ...state,
          server: after,
          reached: true,
          open: action === "done" ? "confirming" : "unsure",
        }
      }
      case "lost":
        return open === "sending"
          ? { ...state, open: "unsure", going: state.closed ? null : state.going }
          : undefined
      case "refused":
        if (open !== "sending") return undefined
        return { ...state, open: state.reached ? "unsure" : "refused" }
      case "retry":
        return open === "unsure" ? { ...state, open: "sending" } : undefined
      case "put-aside":
        if (open !== "unsure" && open !== "refused") return undefined
        return {
          ...state,
          open: "none",
          aside: true,
          seen: state.server,
          going: putAsideStops ? null : state.going,
        }
      case "close":
        if (state.closed || !state.going) return undefined
        if (open === "unsure" || open === "refused")
          return { ...state, closed: true, going: null }
        return closingStops
          ? { ...state, closed: true, going: null, stopped: true }
          : { ...state, closed: true }
      case "read":
        return {
          ...state,
          seen: state.server,
          open: open === "confirming" ? "none" : open,
        }
      case "others-invite":
        if (state.others === 2 || state.invited) return undefined
        return others(
          { ...state, invited: true },
          { people: [...state.server.people, person("new")] },
        )
      case "others-change-page":
        if (state.others === 2) return undefined
        return others(state, { change: state.server.change + 1 })
      case "others-change-maya":
        if (state.others === 2) return undefined
        return others(state, {
          people: state.server.people.map((each) =>
            each.personId === "maya" ? { ...each, revision: each.revision + 1 } : each,
          ),
        })
      case "others-make-private":
        if (state.others === 2 || state.server.isPrivate || state.server.fixed)
          return undefined
        return others(
          { ...state, byOthers: true },
          { isPrivate: true, change: state.server.change + 1 },
        )
      case "others-add-content":
        if (state.others === 2 || state.server.fixed) return undefined
        return others(state, { fixed: true })
    }
  }
  return step
}

function others(state: World, change: Partial<Server>): World {
  return {
    ...state,
    others: state.others + 1,
    server: { ...state.server, ...change },
  }
}

const has = (state: Server, id: string) =>
  state.people.some(({ personId }) => personId === id)
const nobodyLetIn: Invariant<World, Step> = {
  name: "the owner's own press never lets in a person left out",
  check: (state) =>
    !state.server.isPrivate ||
    state.byOthers ||
    leftOut.every((id) => !has(state.server, id)),
}
const othersKept: Invariant<World, Step> = {
  name: "everyone else keeps access",
  check: (state) =>
    has(state.server, "you") &&
    has(state.server, "ana") &&
    (!state.invited || has(state.server, "new")),
}
const onlyWhilePressed: Invariant<World, Step> = {
  name: "nothing is sent after the person puts it aside",
  check: (state) => !state.aside || state.open === "none",
}
const doneIsDone: Invariant<World, Step> = {
  name: "it only finishes once the page is private and nobody left out is on it",
  check: ({ finished }) =>
    !finished || (finished.isPrivate && leftOut.every((id) => !has(finished, id))),
}
const nobodyRemovedForNothing: Invariant<World, Step> = {
  name: "nobody is removed from a page known to stay public",
  check: (state) => !state.forNothing,
}
const closingStopsNothing: Invariant<World, Step> = {
  name: "closing the question stops nothing that is on its way",
  check: (state) => !state.stopped,
}
const invariants = [
  closingStopsNothing,
  nobodyLetIn,
  othersKept,
  onlyWhilePressed,
  doneIsDone,
  nobodyRemovedForNothing,
]
const check = (rule: Rule, putAsideStops = true, closingStops = false) =>
  checkReachable<World, Step>({
    initial: start,
    actions: steps,
    step: worldWith(rule, putAsideStops, closingStops),
    invariants,
    maxStates: 200_000,
  })

describe("making a page private", () => {
  it("[PAGEUI-003|test|every-order-to-private] keeps out the people left out in every order", () => {
    const result = check(afterGoingPrivate)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    const finishes: Invariant<World, Step> = {
      name: "never finishes",
      check: (state) => state.finished === null,
    }
    const reached = checkReachable<World, Step>({
      initial: start,
      actions: steps,
      step: worldWith(afterGoingPrivate),
      invariants: [finishes],
      maxStates: 200_000,
    })
    expect(reached.violation?.path).toContain("press")
  })

  it("[PAGEUI-003|test|closing-that-stops-is-caught] fails when closing the question leaves it halfway", () => {
    expect(check(afterGoingPrivate, true, true).violation?.invariant).toBe(
      closingStopsNothing.name,
    )
  })

  it("[PAGEUI-003|test|private-first-is-caught] fails when the page goes private first", () => {
    const privateFirst: Rule = (_, seen, people, open) => {
      if (open === "refused") return { kind: "stop" }
      if (open !== "none") return { kind: "wait" }
      if (seen.access === "public")
        return {
          kind: "send",
          change: { kind: "make_private", pageId: "page", over: seen.change },
        }
      const next = nextStepToPrivate({ ...seen, access: "public" }, people, leftOut)
      return next.kind === "send" && next.change.kind === "remove_person"
        ? next
        : { kind: "stop" }
    }
    expect(check(privateFirst).violation?.invariant).toBe(nobodyLetIn.name)
  })

  it("[PAGEUI-003|test|going-on-after-a-refusal-is-caught] fails when a refused removal is skipped", () => {
    const goesOn: Rule = (going, seen, people, open) =>
      open === "refused"
        ? {
            kind: "send",
            change: { kind: "make_private", pageId: "page", over: seen.change },
          }
        : afterGoingPrivate(going, seen, people, open)
    expect(check(goesOn).violation?.invariant).toBe(nobodyLetIn.name)
  })

  it("[PAGEUI-003|test|private-elsewhere-is-caught] fails when a page made private elsewhere counts as done", () => {
    const privateIsDone: Rule = (going, seen, people, open) =>
      open === "none" && seen.access === "private"
        ? { kind: "done" }
        : afterGoingPrivate(going, seen, people, open)
    expect(check(privateIsDone).violation?.invariant).toBe(doneIsDone.name)
  })

  it("[PAGEUI-003|test|removing-for-nothing-is-caught] fails when people are removed though the page stays public", () => {
    const unaware: Rule = (going, seen, people, open) =>
      afterGoingPrivate(
        going,
        { ...seen, accessFixed: undefined } as PublishedPage,
        people,
        open,
      )
    expect(check(unaware).violation?.invariant).toBe(nobodyRemovedForNothing.name)
  })

  it("[PAGEUI-003|test|going-on-after-put-aside-is-caught] fails when putting it aside does not stop it", () => {
    expect(check(afterGoingPrivate, false).violation?.invariant).toBe(
      onlyWhilePressed.name,
    )
  })
})
