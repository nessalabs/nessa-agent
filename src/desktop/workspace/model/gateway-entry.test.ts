import { describe, expect, it } from "vitest"
import {
  CLOUD_BOX_AUTO_WAKES,
  CLOUD_BOX_FIND_INTERVAL_MS,
  SILENT_DETAIL,
  gatewayEntryView,
  initialGatewayEntry,
  stepGatewayEntry,
  type CloudBoxRecordedState,
  type GatewayEntryAbilities,
  type GatewayEntryEvent,
  type GatewayEntryState,
} from "./gateway-entry"

const cloudBox: GatewayEntryAbilities = { canFind: true, canWake: true }

function run(
  events: readonly GatewayEntryEvent[],
  start: GatewayEntryState = initialGatewayEntry({
    hasCredential: true,
    connected: true,
  }),
  nowMs = 100_000,
) {
  let state = start
  const effects: string[] = []
  for (const event of events) {
    const step = stepGatewayEntry(state, event, cloudBox, nowMs)
    state = step.state
    effects.push(...step.effects.map((effect) => effect.kind))
  }
  return { state, effects }
}

describe("gateway entry reducer (#1531)", () => {
  it("ignores everything an older mount says", () => {
    const { state } = run([
      { kind: "pressReconnect" },
      { kind: "connected", mount: 0 },
      { kind: "authRefused", mount: 0, detail: "old" },
    ])
    expect(state.mount).toBe(1)
    expect(state.phase).toBe("connecting")
  })

  it("asks nothing on a blip that reconnects by itself", () => {
    const { state, effects } = run([{ kind: "reconnecting", mount: 0 }])
    expect(gatewayEntryView(state).status).toBe("reconnecting")
    expect(effects).toEqual([])
  })

  it("drops a lookup that went out before a wake or sleep started", () => {
    const { state, effects } = run([
      { kind: "lost", mount: 0, detail: "closed" },
      { kind: "pressSleep" },
      { kind: "sleepAnswered" },
      { kind: "lookupAnswered", ticket: 0, state: "running" },
    ])
    expect(effects).toEqual(["lookup", "sleep", "closeMount"])
    expect(state.phase).toBe("asleep")
  })

  it("asks again on the mount's next failure after an unknown answer", () => {
    const later = 100_000 + CLOUD_BOX_FIND_INTERVAL_MS
    let { state } = run([
      { kind: "lost", mount: 0, detail: "closed" },
      { kind: "lookupAnswered", ticket: 0, state: "provisioning" },
    ])
    const step = stepGatewayEntry(
      state,
      { kind: "lost", mount: 0, detail: "closed" },
      cloudBox,
      later,
    )
    state = step.state
    expect(step.effects).toEqual([{ kind: "lookup", ticket: 0 }])
    expect(state.phase).toBe("lost")
  })

  it("holds the entry while a wake is carried out", () => {
    const { state } = run([{ kind: "pressWake" }])
    for (const kind of [
      "pressSleep",
      "pressDelete",
      "pressReconnect",
      "pressRemove",
      "pressWake",
    ] as const) {
      expect(stepGatewayEntry(state, { kind }, cloudBox, 0).refused).toBe("busy")
    }
  })

  it("keeps credentials refused during a wake or sleep refused once the cloud answers", () => {
    for (const [press, answer] of [
      ["pressSleep", "sleepFailed"],
      ["pressSleep", "sleepAnswered"],
      ["pressWake", "wakeAnswered"],
      ["pressWake", "wakeFailed"],
    ] as const) {
      const { state, effects } = run([
        { kind: press },
        { kind: "authRefused", mount: 0, detail: "rejected" },
        answer === "sleepFailed" || answer === "wakeFailed"
          ? { kind: answer, detail: "no" }
          : { kind: answer },
      ])
      expect(state.phase).toBe("refused")
      expect(state.detail).toBe("rejected")
      expect(effects).not.toContain("mount")
      expect(effects).toContain("closeMount")
    }
  })

  it("keeps refused credentials refused, and offers neither Wake nor Reconnect", () => {
    const { state } = run([
      { kind: "authRefused", mount: 0, detail: "rejected" },
      { kind: "connected", mount: 0 },
      { kind: "lookupAnswered", ticket: 0, state: "running" },
    ])
    expect(state.phase).toBe("refused")
    expect(stepGatewayEntry(state, { kind: "pressWake" }, cloudBox, 0).refused).toBe(
      "auth-refused",
    )
    expect(stepGatewayEntry(state, { kind: "pressReconnect" }, cloudBox, 0).refused).toBe(
      "auth-refused",
    )
  })

  it("shows a box that woke but never answered as Silent, and a late open still connects", () => {
    let state = initialGatewayEntry({ hasCredential: true, connected: true })
    let nowMs = 0
    for (let wake = 0; wake < CLOUD_BOX_AUTO_WAKES; wake += 1) {
      nowMs += CLOUD_BOX_FIND_INTERVAL_MS
      state = stepGatewayEntry(
        state,
        { kind: "lost", mount: state.mount, detail: "x" },
        cloudBox,
        nowMs,
      ).state
      state = stepGatewayEntry(
        state,
        { kind: "lookupAnswered", ticket: state.ticket, state: "running" },
        cloudBox,
        nowMs,
      ).state
      state = stepGatewayEntry(state, { kind: "wakeAnswered" }, cloudBox, nowMs).state
    }
    nowMs += CLOUD_BOX_FIND_INTERVAL_MS
    state = stepGatewayEntry(
      state,
      { kind: "lost", mount: state.mount, detail: "x" },
      cloudBox,
      nowMs,
    ).state
    expect(state.phase).toBe("silent")
    expect(state.detail).toBe(SILENT_DETAIL)
    state = stepGatewayEntry(
      state,
      { kind: "connected", mount: state.mount },
      cloudBox,
      nowMs,
    ).state
    expect(state.phase).toBe("connected")
    expect(state.autoWakes).toBe(0)
  })
})

/**
 * Random-order check of the reducer against the rules of the two models
 * (`GatewayEntry.tla`, `CloudBoxFind.tla`): a small world answers every job
 * from the box as it is when answered, delivers answers in any order,
 * lets every mount the entry ever made speak, and lets the cloud end the box.
 */
describe("gateway entry reducer against the models' rules", () => {
  type Box = "running" | "sleeping" | "gone"
  interface Job {
    readonly kind: "lookup" | "wake" | "sleep" | "delete"
    readonly ticket: number
    answer?: GatewayEntryEvent
  }

  /** mulberry32: a small seeded generator whose low bits are usable. */
  function random(seed: number) {
    let value = seed >>> 0
    return (n: number) => {
      value = (value + 0x6d2b79f5) >>> 0
      let t = value
      t = Math.imul(t ^ (t >>> 15), t | 1)
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      return ((t ^ (t >>> 14)) >>> 0) % n
    }
  }

  function world(seed: number) {
    const pick = random(seed)
    let state = initialGatewayEntry({ hasCredential: true, connected: false })
    let box: Box = "running"
    let nowMs = 0
    let mounts = 1
    const jobs: Job[] = []
    // Ghosts for the rules.
    // In some worlds the box runs but its gateway never answers.
    const silent = pick(3) === 0
    let shownMount = -1
    let authRefused = false
    let sleptByPerson = false

    const take = (event: GatewayEntryEvent, from?: number) => {
      const before = state
      const step = stepGatewayEntry(state, event, cloudBox, nowMs)
      state = step.state
      // The connection the row may show: the last one the current mount
      // opened and has not since dropped. The world knows every mount's
      // words; the reducer is not asked which it took.
      if (from === before.mount) {
        if (event.kind === "connected") shownMount = from
        else if ("mount" in event) shownMount = -1
      }
      // Refused credentials from the current mount, in any phase the mount
      // still speaks in, are final.
      if (
        event.kind === "authRefused" &&
        from === before.mount &&
        (state.phase === "refused" || state.refusedWhileHeld !== undefined)
      ) {
        authRefused = true
      }
      if (
        event.kind === "sleepAnswered" &&
        state.phase === "asleep" &&
        before.phase === "stopping"
      ) {
        sleptByPerson = true
      }
      if (event.kind === "pressWake" && !step.refused) sleptByPerson = false
      for (const effect of step.effects) {
        switch (effect.kind) {
          case "mount":
            mounts += 1
            break
          case "lookup":
            jobs.push({ kind: "lookup", ticket: effect.ticket })
            break
          case "wake":
          case "sleep":
          case "delete":
            jobs.push({ kind: effect.kind, ticket: -1 })
            break
          case "remove":
          case "closeMount":
            break
        }
      }
    }

    const answer = (job: Job): GatewayEntryEvent => {
      switch (job.kind) {
        case "lookup": {
          const states: (CloudBoxRecordedState | undefined)[] =
            box === "gone" ? ["deleted", "refused", undefined] : [box, "provisioning"]
          return pick(5) === 0
            ? { kind: "lookupFailed", ticket: job.ticket, detail: "no answer" }
            : {
                kind: "lookupAnswered",
                ticket: job.ticket,
                state: states[pick(states.length)],
              }
        }
        case "wake":
          if (box === "gone") return { kind: "wakeFailed", detail: "gone" }
          // A reply can be lost: the box may wake even when the answer says no.
          if (pick(2) === 0) box = "running"
          return box === "running" && pick(3) > 0
            ? { kind: "wakeAnswered" }
            : { kind: "wakeFailed", detail: "no" }
        case "sleep":
          if (box === "gone") return { kind: "sleepFailed", detail: "gone" }
          if (pick(2) === 0) box = "sleeping"
          return box === "sleeping" && pick(3) > 0
            ? { kind: "sleepAnswered" }
            : { kind: "sleepFailed", detail: "no" }
        case "delete":
          if (pick(2) === 0) box = "gone"
          return box === "gone" && pick(3) > 0
            ? { kind: "deleteAnswered" }
            : { kind: "deleteFailed", detail: "no" }
      }
    }

    const act = () => {
      nowMs += pick(3) === 0 ? CLOUD_BOX_FIND_INTERVAL_MS : 1_000
      const choice = pick(10)
      if (choice <= 3 && jobs.length > 0) {
        const job = jobs[pick(jobs.length)]!
        if (!job.answer) job.answer = answer(job)
        else {
          jobs.splice(jobs.indexOf(job), 1)
          take(job.answer)
        }
        return
      }
      if (choice <= 7) {
        const from = pick(3) === 0 ? pick(mounts) : mounts - 1
        const said =
          box === "running" && !silent
            ? (
                [
                  "connected",
                  "reconnecting",
                  "lost",
                  "lost",
                  "authRefused",
                  "wrong_gateway",
                ] as const
              )[pick(pick(20) === 0 ? 6 : 4)]!
            : "lost"
        take(
          said === "connected" || said === "reconnecting"
            ? { kind: said, mount: from }
            : { kind: said, mount: from, detail: said },
          from,
        )
        return
      }
      if (choice === 8) {
        if (box !== "gone" && pick(15) === 0) box = "gone"
        return
      }
      const press = (
        ["pressWake", "pressSleep", "pressReconnect", "pressDelete"] as const
      )[pick(pick(10) === 0 ? 4 : 3)]!
      take({ kind: press })
    }

    const check = () => {
      const broke = (rule: string) => {
        throw new Error(`${rule} broke (seed ${seed}, phase ${state.phase}, box ${box})`)
      }
      const out = jobs.filter((job) => !job.answer)
      if (out.filter((job) => job.kind !== "lookup").length > 1) broke("OneEffect")
      if (jobs.filter((job) => job.kind === "lookup").length > 1) broke("TwoAtMost")
      if (state.phase === "asleep" && box === "running") broke("AsleepMeansAsleep")
      if (sleptByPerson && box === "running") broke("SleepHolds")
      if (state.autoWakes > CLOUD_BOX_AUTO_WAKES) broke("AutoWakesBounded")
      if (state.phase === "connected" && shownMount !== state.mount) broke("ShowsNewest")
      if (
        authRefused &&
        !["refused", "removed", "deleting", "waking", "stopping"].includes(state.phase)
      ) {
        broke("RefusalHolds")
      }
    }

    return {
      steps(count: number) {
        for (let step = 0; step < count && state.phase !== "removed"; step += 1) {
          act()
          check()
        }
      },
    }
  }

  it("holds every rule over many random orders", () => {
    for (let seed = 1; seed <= 3_000; seed += 1) {
      world(seed).steps(120)
    }
    expect(true).toBe(true)
  })
})
