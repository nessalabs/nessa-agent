import { describe, expect, it } from "vitest"
import type { CopiesChange, CopiesStanding } from "../../cloud/model/copies"
import type { HeldChange } from "../../cloud/model/held"
import { inRun, mayHaveHappened, type CloudRefusal } from "../../cloud/model/refusal"
import type { CloudUsage } from "../../cloud/model/usage"
import { accountCloudView, accountRefused, type Heard } from "./account-cloud"

const numbers: CloudUsage = {
  tier: "free",
  publishing: "on",
  publishedPages: { used: 7, most: 10 },
  liveSeconds: { used: 0, most: 72_000 },
  storedBytes: { used: 0, most: 262_144_000 },
  readAt: 0,
}
const standing = (state: CopiesStanding["state"]): CopiesStanding => ({
  state,
  waiting: 0,
  copied: 0,
  onlyHere: 0,
  failed: 0,
  computers: [],
})
const readRefusals: readonly CloudRefusal[] = [
  { kind: "offline" },
  { kind: "unanswered" },
  { kind: "unavailable" },
  { kind: "locked" },
  { kind: "signed_out" },
  { kind: "not_your_account" },
]
const refusals: readonly CloudRefusal[] = [
  ...readRefusals,
  { kind: "limit_reached", limit: "stored_bytes", most: 1 },
]
const press = { kind: "keep_all", on: false } as const
const changes: readonly HeldChange<CopiesChange>[] = [
  { kind: "none" },
  { kind: "sending", id: "a", change: press, again: false },
  { kind: "confirming", id: "a", change: press },
  ...refusals.map(
    (refusal) => ({ kind: "refused", id: "a", change: press, refusal }) as const,
  ),
  ...refusals.map(
    (refusal) => ({ kind: "unsure", id: "a", change: press, refusal }) as const,
  ),
]
function heards<T>(values: readonly T[]): Heard<T>[] {
  return [undefined, ...values].flatMap((value) => [
    { value, refusal: undefined, asking: false },
    ...readRefusals.flatMap((refusal) =>
      [true, false].map((asking) => ({ value, refusal, asking })),
    ),
  ])
}

function* everyState() {
  for (const usage of [undefined, ...heards([numbers])])
    for (const at of heards([standing("up_to_date"), standing("off"), standing("full")]))
      for (const change of changes)
        for (const opening of [false, true]) {
          const { usage: figures, sync } = accountCloudView({
            usage,
            standing: at,
            change,
            opening,
          })
          if (!sync) throw new Error("the sync row is always drawn with a copies source")
          yield { usage, at, change, opening, figures, sync }
        }
}

const ranIn = (refusal: CloudRefusal | undefined, run: string | undefined) =>
  refusal && inRun(refusal, run)

const unsureOf = (change: HeldChange<CopiesChange>) =>
  change.kind === "unsure" ? change.refusal : undefined

const sentences = (text: string | undefined) => text?.split(/(?<=\.) /) ?? []

const lost = "This may not have changed."
const kept = "Syncing didn’t change."

describe("what the account's cloud group says and offers", () => {
  const all = [...everyState()]
  type State = (typeof all)[number]
  const never = (broken: (state: State) => boolean) =>
    expect(all.find(broken)).toBeUndefined()

  it("[CLOUDPLAN-004|property|said-once] never says one sentence twice", () => {
    never(({ figures, sync }) => {
      const said = [...sentences(figures?.line), ...sentences(sync.text)]
      return new Set(said).size !== said.length
    })
  })

  it("[DEVRUN-008|property|account-cloud] tells the code of the outage it says, and no other", () => {
    let codes = 0
    for (const usageRun of [undefined, "USAGE"])
      for (const { usage, at, change, opening } of all) {
        if (change.kind === "refused" && mayHaveHappened(change.refusal)) continue
        const { usage: figures, sync } = accountCloudView({
          usage: usage && { ...usage, refusal: ranIn(usage.refusal, usageRun) },
          standing: { ...at, refusal: ranIn(at.refusal, "SYNC") },
          change:
            "refusal" in change
              ? { ...change, refusal: inRun(change.refusal, "CHANGE") }
              : change,
          opening,
        })
        const lost = (refusal: CloudRefusal | undefined) =>
          refusal !== undefined && mayHaveHappened(refusal)
        expect(figures?.runId).toBe(
          figures?.line && !accountRefused(at.refusal) && lost(usage?.refusal)
            ? usageRun
            : undefined,
        )
        const said = sync?.again === "read" ? at.refusal : unsureOf(change)
        expect(sync?.runId).toBe(
          lost(said) ? (sync?.again === "read" ? "SYNC" : "CHANGE") : undefined,
        )
        if (sync?.runId === undefined) continue
        codes += 1
        expect(sync.text).toBeDefined()
      }
    expect(codes).toBeGreaterThan(0)
  })

  it("[CLOUDPLAN-004|property|failed-read] says every failure that is not being asked again", () => {
    never(
      ({ usage, figures, sync }) =>
        Boolean(usage?.refusal && !usage.asking) && !figures?.line && !sync.text,
    )
    never(
      ({ at, change, figures, sync }) =>
        Boolean(at.refusal && !at.asking) &&
        at.refusal?.kind !== "not_your_account" &&
        change.kind !== "unsure" &&
        !figures?.line &&
        sync.again !== "read",
    )
  })

  it("[COPY-025|property|only-the-person] says who can sync and doesn't offer to try again", () => {
    const theirs = all.filter(
      ({ at, change, figures }) =>
        at.refusal?.kind === "not_your_account" &&
        !at.asking &&
        change.kind === "none" &&
        !figures?.line,
    )
    expect(theirs.length).toBeGreaterThan(0)
    for (const { sync } of theirs) {
      expect(sync.text).toBe("Only the person who signed in here can sync.")
      expect(sync.again).toBeUndefined()
    }
  })

  it("[CLOUDPLAN-004|property|failed-reread] says a press and a read that fail alike in the row that was pressed", () => {
    const alike = all.filter(
      ({ usage, change, figures }) =>
        figures?.usage !== undefined &&
        change.kind === "unsure" &&
        change.refusal.kind !== "not_your_account" &&
        usage?.refusal?.kind === change.refusal.kind,
    )
    expect(alike.length).toBeGreaterThan(0)
    expect(
      alike.find(({ figures, sync }) => figures?.line || sentences(sync.text).length < 2),
    ).toBeUndefined()
  })

  it("[CLOUDPLAN-003|property|vault-locked] shows no numbers after either read is refused for the account", () => {
    never(
      ({ usage, at, figures }) =>
        figures?.usage !== undefined &&
        (accountRefused(usage?.refusal) || accountRefused(at.refusal)),
    )
  })

  it("[CLOUDPLAN-003|property|vault-locked] says why instead of reading forever", () => {
    never(
      ({ usage, at, figures }) =>
        usage !== undefined &&
        (accountRefused(usage.refusal) || accountRefused(at.refusal)) &&
        (figures?.reading !== false || figures.line === undefined),
    )
  })

  it("[CLOUDPLAN-004|property|session-ended] offers Sign in exactly when the said reason is an ended session", () => {
    never(
      ({ figures }) =>
        figures?.line !== undefined &&
        figures.signIn !== figures.line.includes("session expired."),
    )
  })

  it("[CLOUDPLAN-005|property|unread] draws a switch only for a known state, or the one asked for", () => {
    never(({ at, change, sync }) => {
      const moving = change.kind === "sending" || change.kind === "confirming"
      const real = at.value && at.value.state !== "off"
      return (
        sync.on !== (moving ? false : real) ||
        ((moving || at.refusal !== undefined) && !sync.resting)
      )
    })
  })

  it("[CLOUDPLAN-005|property|lost-answer] says a lost answer may have changed it, whatever refused the retry, and offers it again", () => {
    never(({ change, sync }) => {
      const says = sentences(sync.text)
      const unsure = change.kind === "unsure"
      return (
        says.includes(lost) !== unsure ||
        (sync.again === "change") !== unsure ||
        (unsure && says.includes(kept))
      )
    })
  })

  it("[CLOUDPLAN-005|property|refused] says a refused change did not happen, whatever the read after it says", () => {
    never(
      ({ change, sync }) =>
        change.kind === "refused" && !sentences(sync.text).includes(kept),
    )
  })
})
