import { describe, expect, it } from "vitest"
import type {
  AccountKeyChange,
  AccountKeyStanding,
  CloudRefusal,
  HeldChange,
  KeyRequest,
  ServerAccess,
} from "../../cloud"
import {
  approvingReducer,
  noneApproving,
  type Approving,
  type ApprovingEvent,
} from "./approving"
import { refusalText } from "./refusals"
import { newSession, openingView, sawStanding } from "./opening"
import { onlyMeText, whoCanUnlock } from "./who-can-unlock"

const request = (requestId: string, number = "418207"): KeyRequest => ({
  requestId,
  name: `Computer ${requestId}`,
  number,
  at: 0,
  until: 1,
})
const open = (
  servers: ServerAccess,
  requests: readonly KeyRequest[] = [],
): Extract<AccountKeyStanding, { kind: "open" }> => ({ kind: "open", servers, requests })
const waiting = {
  kind: "waiting",
  version: 1,
  requestId: "r",
  devices: ["MacBook Pro"],
  confirmed: false,
  until: 1,
} as const

const standings: readonly (AccountKeyStanding | undefined)[] = [
  undefined,
  { kind: "none" },
  { kind: "locked", version: 1, devices: [] },
  { kind: "locked", version: 1, devices: ["MacBook Pro"] },
  waiting,
  { ...waiting, number: "418207" },
  { ...waiting, number: "418207", confirmed: true },
  open("only_me"),
  open("servers"),
  open("changing", [request("a")]),
  { ...open("only_me"), nessaHelps: false },
  { ...open("only_me"), nessaHelps: true },
  { ...open("changing"), nessaHelps: true },
  { kind: "locked", version: 1, devices: [], nessaHelps: true },
]
const wanted: readonly AccountKeyChange[] = [
  { kind: "let_servers_unlock", understood: true },
  { kind: "stop_servers" },
  { kind: "let_nessa_help", understood: true },
  { kind: "stop_nessa_help" },
  { kind: "open_with_nessa" },
  { kind: "ask_devices" },
  { kind: "stop_asking" },
  { kind: "use_recovery_code", code: "x" },
  { kind: "confirm", requestId: "r", number: "1" },
]
const refusals: readonly CloudRefusal[] = [
  { kind: "offline" },
  { kind: "unanswered" },
  { kind: "gone" },
  { kind: "wrong_code" },
  { kind: "locked" },
]
const changes: readonly HeldChange<AccountKeyChange>[] = [
  { kind: "none" },
  ...wanted.flatMap((change) => [
    { kind: "sending" as const, id: "1", change, again: false },
    { kind: "confirming" as const, id: "1", change },
    ...refusals.flatMap((refusal) => [
      { kind: "unsure" as const, id: "1", change, refusal },
      { kind: "refused" as const, id: "1", change, refusal },
    ]),
  ]),
]

describe("who can unlock my things", () => {
  it("ACCOUNTKEY-002 every-standing: only says that Nessa can't read them when that is known", () => {
    let promised = 0
    for (const value of standings)
      for (const refusal of [undefined, ...refusals])
        for (const change of changes) {
          const view = whoCanUnlock({ value, refusal }, change)
          if (
            view.kind === "choice" &&
            value?.kind === "open" &&
            value.servers === "changing" &&
            !view.text.startsWith("Letting Nessa")
          )
            expect(view.text).toMatch(/can still unlock|may (still )?be able to unlock/)
          if (!("text" in view) || !view.text.includes(onlyMeText)) continue
          promised += 1
          expect(refusal).toBeUndefined()
          expect(value).toMatchObject({ kind: "open", servers: "only_me" })
          expect(value).not.toMatchObject({ nessaHelps: true })
          expect(["unsure", "refused"]).not.toContain(change.kind)
          if (change.kind !== "none")
            expect([
              "let_servers_unlock",
              "stop_servers",
              "let_nessa_help",
              "stop_nessa_help",
            ]).not.toContain(change.change.kind)
        }
    expect(promised).toBeGreaterThan(0)
  })

  it("ACCOUNTKEY-002 still-locking-out: says that the servers can still unlock things until they are out", () => {
    expect(
      whoCanUnlock({ value: open("changing"), refusal: undefined }, { kind: "none" }),
    ).toMatchObject({
      value: "only_me",
      text: expect.stringContaining("may still be able to unlock"),
    })
  })
})

describe("ending Nessa's access", () => {
  it.each([
    [{ ...open("only_me"), nessaHelps: true }, "stop_nessa_help"],
    [{ ...open("servers"), nessaHelps: true }, "stop_servers"],
    [{ ...open("servers"), nessaHelps: false }, "stop_servers"],
  ] as const)(
    "ACCOUNTKEY-021 settings: one Only me ends all of it (%#)",
    (value, stops) => {
      const view = whoCanUnlock({ value, refusal: undefined }, { kind: "none" })
      expect(view).toMatchObject({ value: "servers", stops: { kind: stops } })
    },
  )
})

describe("opening things on a new computer", () => {
  it("always offers a way on, and never two answers at once", () => {
    for (const standing of standings)
      for (const change of changes)
        for (const [step, refusal] of [
          ["ask", undefined],
          ["code", undefined],
          ["lost", undefined],
          ["ask", refusals[0]],
        ] as const) {
          const view = openingView(
            { value: standing, refusal },
            change,
            step,
            newSession,
            false,
          )
          expect(view.kind === "reading").toBe(
            standing === undefined && refusal === undefined,
          )
          if (!("devices" in view)) continue
          if (change.kind === "confirming" && refusal)
            expect(view).toMatchObject({
              busy: false,
              again: "read",
              alert: refusalText(refusal),
            })
          expect(view.busy && view.again !== undefined).toBe(false)
          if (change.kind === "unsure" || change.kind === "refused")
            expect(view.alert).toBeDefined()
          if (standing?.kind === "locked" && step === "ask") expect(view.kind).toBe("ask")
        }
  })

  it("ACCOUNTKEY-004 nobody-answered: tells an ask that ended from one the person stopped", () => {
    const none = { kind: "none" } as const
    const stop = { id: "1", change: { kind: "stop_asking" } } as const
    const asked = sawStanding(sawStanding(newSession, "locked", none), "waiting", none)
    expect(sawStanding(asked, "locked", none).ended).toBe(true)
    const stopping = sawStanding(asked, "waiting", { ...stop, kind: "confirming" })
    expect(sawStanding(stopping, "locked", none).ended).toBe(false)
    const refused = sawStanding(stopping, "waiting", {
      ...stop,
      kind: "refused",
      refusal: { kind: "offline" },
    })
    const over = sawStanding(refused, "locked", none)
    expect(over.ended).toBe(true)
    const lateStop = { ...stop, kind: "refused", refusal: { kind: "offline" } } as const
    expect(
      openingView(
        {
          value: { kind: "locked", version: 1, devices: ["MacBook Pro"] },
          refusal: undefined,
        },
        lateStop,
        "ask",
        over,
        true,
      ),
    ).toMatchObject({ alert: expect.stringContaining("None of your devices") })
    expect(sawStanding(sawStanding(asked, "locked", none), "waiting", none).ended).toBe(
      false,
    )
    expect(sawStanding(asked, undefined, none)).toBe(asked)
  })
})

describe("ACCOUNTKEY-005 approving a computer", () => {
  it("never swaps the request on the screen, and closes it only when it ended", () => {
    const known = [request("a"), request("b"), request("a", "999999")]
    const lists = [[], [known[0]], [known[1]], [known[0], known[1]], [known[2]]].map(
      (each) => each.filter((one) => one !== undefined),
    )
    const events: readonly ApprovingEvent[] = [
      ...lists.flatMap((requests) =>
        [true, false].map((answering) => ({
          type: "requests" as const,
          requests,
          answering,
        })),
      ),
      { type: "close" },
    ]
    const seen = new Map<string, Approving>([
      [JSON.stringify(noneApproving), noneApproving],
      ...known.map((shown): [string, Approving] => {
        const reviewed = { ...noneApproving, shown }
        return [JSON.stringify(reviewed), reviewed]
      }),
    ])
    for (const [, state] of seen)
      for (const event of events) {
        const next = approvingReducer(state, event)
        if (state.shown && next.shown !== state.shown)
          expect(
            event.type === "close" ||
              (event.type === "requests" &&
                !event.answering &&
                !event.requests.some(
                  ({ requestId }) => requestId === state.shown?.requestId,
                )),
          ).toBe(true)
        if (event.type === "requests" && !state.shown && next.shown)
          expect(state.putOff).not.toContain(next.shown.requestId)
        if (event.type === "close" && state.shown)
          expect(next.putOff).toContain(state.shown.requestId)
        seen.set(JSON.stringify(next), next)
      }
    expect(seen.size).toBeGreaterThan(8)
  })
})
