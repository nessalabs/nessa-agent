import { describe, expect, it } from "vitest"
import type { HeldChange } from "../../cloud/model/held"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import type { PublishedPage, PublishStanding, PublishStop } from "./page"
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
  serversCanRead: true,
  address: { suggested: "trip", ending: "-sam.nessa.page", longest: 30 },
}
const person = (personId: string, role: PagePerson["role"] = "edit"): PagePerson => ({
  personId,
  name: personId,
  role,
  state: "joined",
  here: false,
  change: 1,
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
const of = (standing: PublishStanding, clash = false) =>
  shareScreen({
    standing,
    people: [],
    clash: clash
      ? {
          theirs: { by: "Maya", at: 1 },
          yours: { at: 2 },
          merge: { kind: "not_started" },
        }
      : null,
  }).kind

describe("which screen the Share box shows", () => {
  it("[SHARE-001|test|every-standing] shows one screen for every standing", () => {
    const stops: readonly PublishStop[] = [
      { kind: "signed_out" },
      { kind: "username_needed" },
      { kind: "paused" },
      { kind: "limit_reached", limit: "published_pages", most: 10 },
    ]
    for (const stopped of stops)
      expect(of({ kind: "no_page", offer, stopped })).toBe("stop")
    expect(of({ kind: "no_page", offer })).toBe("first")
    expect(of({ kind: "page", page })).toBe("live")
    expect(of({ kind: "page", page }, true)).toBe("clash")
    expect(of({ kind: "page", page: { ...page, state: "down" } }, true)).toBe("down")
    expect(of({ kind: "page", page: { ...page, state: "unpublished" } })).toBe("down")
    expect(of({ kind: "page", page: { ...page, state: "stopped" } })).toBe("stopped")
  })

  it("[SHARE-001|test|toolbar-label] names the toolbar button after what it would do", () => {
    const ready = { version: 4, at: 1 }
    expect(shareLabel({ kind: "no_page", offer })).toBe("publish")
    expect(shareLabel({ kind: "page", page })).toBe("share")
    expect(shareLabel({ kind: "page", page: { ...page, ready } })).toBe("update")
    expect(shareLabel({ kind: "page", page: { ...page, ready, state: "down" } })).toBe(
      "publish",
    )
  })

  it("[SHARE-002|test|first-access] starts an app public and a doc private", () => {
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

  it("[SHARE-005|test|pressed-value] shows what was pressed until it is settled or refused", () => {
    const held = { id: "c1", change: setOptions }
    expect(pressed({ kind: "sending", ...held, again: false })).toBe(true)
    expect(pressed({ kind: "unsure", ...held, refusal })).toBe(true)
    expect(pressed({ kind: "confirming", ...held })).toBe(true)
    expect(pressed({ kind: "refused", ...held, refusal })).toBe(false)
    expect(pressed({ kind: "none" })).toBe(false)
  })

  it("[SHARE-005|test|pressed-parts] shows a pressed role, shared use and who can unlock", () => {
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
    const servers = { kind: "let_servers_read", pageId: "page", understood: true }
    expect(
      pageAsPressed(page, { ...servers, on: false } as PageChange).serversCanRead,
    ).toBe(false)
  })
})

interface Server {
  readonly isPrivate: boolean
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
}

type Step =
  | "press"
  | "done"
  | "done-unheard"
  | "lost"
  | "refused"
  | "retry"
  | "put-aside"
  | "read"
  | "others-invite"
  | "others-change-page"
  | "others-change-maya"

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
  "read",
  "others-invite",
  "others-change-page",
  "others-change-maya",
]
const leftOut = ["maya", "tom"]
const server: Server = {
  isPrivate: false,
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
}
const pageOf = ({ isPrivate, change }: Server): PublishedPage => ({
  ...page,
  access: isPrivate ? "private" : "public",
  change,
})

function perform(state: Server, step: PrivateStep): Server | undefined {
  if (step.kind === "make_private")
    return step.over === state.change && !state.isPrivate
      ? { ...state, isPrivate: true, change: state.change + 1 }
      : undefined
  const found = state.people.find((each) => each.personId === step.personId)
  return found?.change === step.overPerson
    ? {
        ...state,
        people: state.people.filter((each) => each.personId !== step.personId),
      }
    : undefined
}

function worldWith(rule: Rule, putAsideStops = true) {
  const send = (state: World, change: PrivateStep): World => ({
    ...state,
    open: "sending",
    sent: change,
    reached: false,
  })
  const settle = (state: World): World => {
    if (!state.going) return state
    const next = rule(state.going, pageOf(state.seen), state.seen.people, state.open)
    if (next.kind === "wait") return state
    return next.kind === "send" ? send(state, next.change) : { ...state, going: null }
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
        const going = { leftOut }
        const change = nextStepToPrivate(pageOf(state.seen), state.seen.people, leftOut)
        if (!change) return undefined
        const pressed = { ...state, going, aside: false, presses: state.presses + 1 }
        const first = rule(going, pageOf(state.seen), state.seen.people, "none")
        return send(pressed, first.kind === "send" ? first.change : change)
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
        return open === "sending" ? { ...state, open: "unsure" } : undefined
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
            each.personId === "maya" ? { ...each, change: each.change + 1 } : each,
          ),
        })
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
  name: "a person left out is never on a private page",
  check: (state) =>
    !state.server.isPrivate || leftOut.every((id) => !has(state.server, id)),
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
const invariants = [nobodyLetIn, othersKept, onlyWhilePressed]
const check = (rule: Rule, putAsideStops = true) =>
  checkReachable<World, Step>({
    initial: start,
    actions: steps,
    step: worldWith(rule, putAsideStops),
    invariants,
    maxStates: 200_000,
  })

describe("making a page private", () => {
  it("[SHARE-003|test|every-order-to-private] keeps out the people left out in every order", () => {
    const result = check(afterGoingPrivate)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    const finishes: Invariant<World, Step> = {
      name: "never finishes",
      check: (state) =>
        !(state.server.isPrivate && state.going === null && state.open === "none"),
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

  it("[SHARE-003|test|private-first-is-caught] fails when the page goes private first", () => {
    const privateFirst: Rule = (_, seen, people, open) => {
      if (open === "refused") return { kind: "stop" }
      if (open !== "none") return { kind: "wait" }
      if (seen.access === "public")
        return {
          kind: "send",
          change: { kind: "make_private", pageId: "page", over: seen.change },
        }
      const next = nextStepToPrivate({ ...seen, access: "public" }, people, leftOut)
      return next?.kind === "remove_person"
        ? { kind: "send", change: next }
        : { kind: "stop" }
    }
    expect(check(privateFirst).violation?.invariant).toBe(nobodyLetIn.name)
  })

  it("[SHARE-003|test|going-on-after-a-refusal-is-caught] fails when a refused removal is skipped", () => {
    const goesOn: Rule = (going, seen, people, open) =>
      open === "refused"
        ? {
            kind: "send",
            change: { kind: "make_private", pageId: "page", over: seen.change },
          }
        : afterGoingPrivate(going, seen, people, open)
    expect(check(goesOn).violation?.invariant).toBe(nobodyLetIn.name)
  })

  it("[SHARE-003|test|going-on-after-put-aside-is-caught] fails when putting it aside does not stop it", () => {
    expect(check(afterGoingPrivate, false).violation?.invariant).toBe(
      onlyWhilePressed.name,
    )
  })
})
