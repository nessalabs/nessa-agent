import { expect, it } from "vitest"
import { checkReachable, reachableStates } from "../../../desktop/model/check-reachable"
import { conversation, type ApprovalMode, type Conversation } from "../../model"
import { refusedPick, shownAccess, stillHeld } from "../../model/held-access"
import type { HeldAccess } from "../../model/types"
import { heldAccessDue, takesAccessPick } from "./access-pick"

const MODES: readonly ApprovalMode[] = ["ask", "auto", "full"]

interface World {
  readonly runsAt: ApprovalMode
  readonly work: "rest" | "running" | "queue"
  readonly seen: {
    readonly runsAt: ApprovalMode
    readonly atWork: boolean
    readonly unread?: true
  }
  readonly held?: HeldAccess | undefined
  readonly asked?:
    | {
        readonly pick: HeldAccess
        readonly atWork: boolean
        readonly answer?: "yes" | "no"
      }
    | undefined
  readonly wanted?: ApprovalMode | undefined
  readonly said: boolean
}

type Step =
  | { readonly kind: "pick" | "elsewhere"; readonly mode: ApprovalMode }
  | { readonly kind: "work"; readonly work: World["work"] }
  | { readonly kind: "view" | "gateway" | "answered" | "unread" | "due" }

const START: World = {
  runsAt: "ask",
  work: "rest",
  seen: { runsAt: "ask", atWork: false },
  said: false,
}

function chatOf(world: World): Conversation {
  const remote = {
    approvalMode: world.seen.runsAt,
    running: world.seen.atWork,
    pending: [],
  } as unknown as NonNullable<Conversation["remote"]>
  return {
    ...conversation("c0"),
    serverConversationId: "s0",
    remote,
    controlPending: world.asked !== undefined,
    ...(world.seen.unread ? { readError: "unavailable" as const } : {}),
    ...(world.held === undefined ? {} : { accessHeld: world.held }),
  }
}

const fresh = (world: World): World => ({
  ...world,
  seen: { runsAt: world.runsAt, atWork: world.work !== "rest" },
  held: stillHeld(world.held, world.runsAt),
})

function step(
  world: World,
  event: Step,
  judge: typeof refusedPick = refusedPick,
): World | undefined {
  const chat = chatOf(world)
  const ask = (mode: ApprovalMode): World => ({
    ...world,
    asked: { pick: { mode, from: world.seen.runsAt }, atWork: world.seen.atWork },
  })
  switch (event.kind) {
    case "pick":
      if (!takesAccessPick(chat)) return undefined
      if (event.mode === shownAccess(world.held, world.seen.runsAt)) return undefined
      if (event.mode === world.seen.runsAt)
        return { ...world, held: undefined, wanted: undefined, said: false }
      return { ...ask(event.mode), wanted: event.mode, said: false }
    case "due":
      return world.held && heldAccessDue(chat) ? ask(world.held.mode) : undefined
    case "elsewhere":
      return world.work === "queue"
        ? undefined
        : { ...world, runsAt: event.mode, wanted: undefined }
    case "work":
      return { ...world, work: event.work }
    case "view":
      return fresh(world)
    case "gateway":
      if (!world.asked || world.asked.answer) return undefined
      return world.work === "queue" && world.runsAt !== world.asked.pick.mode
        ? { ...world, asked: { ...world.asked, answer: "no" } }
        : {
            ...world,
            runsAt: world.asked.pick.mode,
            held: undefined,
            asked: { ...world.asked, answer: "yes" },
            wanted: undefined,
          }
    case "unread":
      return world.asked?.answer === "yes"
        ? { ...world, asked: undefined, seen: { ...world.seen, unread: true } }
        : undefined
    case "answered": {
      if (!world.asked?.answer) return undefined
      const now = fresh(world)
      if (world.asked.answer === "yes") return { ...now, asked: undefined }
      const { pick, atWork } = world.asked
      const end = judge(pick, {
        failure: "approval-mode-not-applied",
        atWork: atWork || now.seen.atWork,
        runsAt: now.seen.runsAt,
      })
      return {
        ...now,
        asked: undefined,
        held: end === "held" ? pick : undefined,
        wanted: end === "held" ? world.wanted : undefined,
        said: end === "said",
      }
    }
  }
}

const EVENTS: readonly Step[] = [
  ...MODES.flatMap((mode): Step[] => [
    { kind: "pick", mode },
    { kind: "elsewhere", mode },
  ]),
  ...(["rest", "running", "queue"] as const).map((work): Step => ({
    kind: "work",
    work,
  })),
  { kind: "view" },
  { kind: "gateway" },
  { kind: "answered" },
  { kind: "unread" },
  { kind: "due" },
]

const settles = (world: World, judge?: typeof refusedPick): World => {
  let now = step(world, { kind: "work", work: "rest" }, judge) ?? world
  for (let turns = 0; turns < 4; turns += 1)
    for (const kind of ["gateway", "answered", "view", "due"] as const)
      now = step(now, { kind }, judge) ?? now
  return now
}

const invariants = (judge?: typeof refusedPick) => [
  {
    name: "what is kept was picked over the mode the chat is seen to run at",
    check: ({ held, seen }: World) => held === undefined || held.from === seen.runsAt,
  },
  {
    name: "a pick ends: taken, said, or given up for another change",
    check: (world: World) => {
      const end = settles(world, judge)
      return (
        end.held === undefined &&
        end.asked === undefined &&
        (world.wanted === undefined || end.said || end.runsAt === world.wanted)
      )
    },
  },
  {
    name: "nothing is asked for while the chat is seen at work, except by a pick",
    check: (world: World) => !(world.seen.atWork && heldAccessDue(chatOf(world))),
  },
]

it("[ACCESS-008|test|every-order-ends] ends every pick, in every order of work, views and other windows", () => {
  const spec = {
    initial: START,
    actions: EVENTS,
    step: (w: World, e: Step) => step(w, e),
  }
  const found = checkReachable({ ...spec, invariants: invariants() })
  expect(found.violation).toBeUndefined()
  expect(found.truncated).toBe(false)
  const { states } = reachableStates(spec)
  expect(states.some(({ state }) => state.held !== undefined)).toBe(true)
  expect(states.some(({ state }) => state.said)).toBe(true)
  expect(
    states.some(
      ({ state }) =>
        state.held && state.asked && state.asked.pick.mode === state.held.mode,
    ),
  ).toBe(true)
})

it("finds a pick kept over another window's change, and one that is silently lost", () => {
  const overAnother: typeof refusedPick = (_pick, { atWork }) =>
    atWork ? "held" : "said"
  const lost: typeof refusedPick = () => "settled"
  for (const judge of [overAnother, lost])
    expect(
      checkReachable({
        initial: START,
        actions: EVENTS,
        step: (world: World, event: Step) => step(world, event, judge),
        invariants: invariants(judge),
      }).ok,
    ).toBe(false)
})

it("takes no pick before the chat is read, or while another change is on its way", () => {
  const ready = chatOf(START)
  expect(takesAccessPick(ready)).toBe(true)
  expect(
    takesAccessPick(chatOf({ ...START, seen: { runsAt: "ask", atWork: true } })),
  ).toBe(true)
  expect(takesAccessPick(conversation("c1"))).toBe(false)
  expect(takesAccessPick({ ...ready, controlPending: true })).toBe(false)
  expect(takesAccessPick({ ...ready, readError: "unavailable" })).toBe(false)
  expect(
    takesAccessPick({
      ...ready,
      remote: {
        ...ready.remote!,
        approvalModeChange: { requestId: "r", requestedMode: "full", status: "pending" },
      },
    }),
  ).toBe(false)
})
