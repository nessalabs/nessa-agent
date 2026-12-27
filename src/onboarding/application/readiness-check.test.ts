import { describe, expect, it } from "vitest"
import { createReadinessCheck } from "./readiness-check"
import type { AgentReadinessAnswer, AgentReadinessSource } from "./ports"

function heldSource(): AgentReadinessSource & {
  answer(index: number, value: AgentReadinessAnswer): void
  asked: number
} {
  const pending: ((value: AgentReadinessAnswer) => void)[] = []
  return {
    asked: 0,
    read() {
      this.asked += 1
      return new Promise<AgentReadinessAnswer>((resolve) => pending.push(resolve))
    },
    answer(index, value) {
      pending[index](value)
    },
  }
}

describe("asking the runtimes more than once", () => {
  it("keeps the newest answer when an older ask lands last", async () => {
    const source = heldSource()
    const received: AgentReadinessAnswer[] = []
    const check = createReadinessCheck(source, (answer) => received.push(answer))

    const first = check.check()
    check.abandon()
    const second = check.check()
    expect(source.asked).toBe(2)

    source.answer(1, { ok: true, agents: { claude: "ready" } })
    await second
    source.answer(0, { ok: false, reason: "unreachable" })
    await first

    expect(received).toEqual([{ ok: true, agents: { claude: "ready" } }])
  })

  it("delivers each answer while the asks do not overlap", async () => {
    const source = heldSource()
    const received: AgentReadinessAnswer[] = []
    const check = createReadinessCheck(source, (answer) => received.push(answer))

    const first = check.check()
    source.answer(0, { ok: false, reason: "unreachable" })
    await first
    const second = check.check()
    source.answer(1, { ok: true, agents: { claude: "ready" } })
    await second

    expect(received).toEqual([
      { ok: false, reason: "unreachable" },
      { ok: true, agents: { claude: "ready" } },
    ])
  })

  it("drops an abandoned ask rather than writing it to a gone surface", async () => {
    const source = heldSource()
    const received: AgentReadinessAnswer[] = []
    const check = createReadinessCheck(source, (answer) => received.push(answer))

    const asked = check.check()
    check.abandon()
    source.answer(0, { ok: true, agents: { claude: "ready" } })
    await asked

    expect(received).toEqual([])
  })

  it("asks once while an ask is in flight, however many times it is asked", async () => {
    const source = heldSource()
    const received: AgentReadinessAnswer[] = []
    const check = createReadinessCheck(source, (answer) => received.push(answer))

    const asks = [check.check(), check.check(), check.check()]
    expect(source.asked).toBe(1)

    source.answer(0, { ok: true, agents: { claude: "ready" } })
    await Promise.all(asks)

    expect(received).toEqual([{ ok: true, agents: { claude: "ready" } }])
  })
})

describe("an ask and the ask before it", () => {
  it("asks again after an abandoned ask, while that one is still pending", async () => {
    const source = heldSource()
    const received: AgentReadinessAnswer[] = []
    const busy: boolean[] = []
    const check = createReadinessCheck(
      source,
      (answer) => received.push(answer),
      (value) => busy.push(value),
    )

    const abandoned = check.check()
    check.abandon()
    const asked = check.check()

    expect(source.asked).toBe(2)
    source.answer(1, { ok: true, agents: { claude: "ready" } })
    await asked
    expect(received).toEqual([{ ok: true, agents: { claude: "ready" } }])

    source.answer(0, { ok: false, reason: "unreachable" })
    await abandoned
    expect(received).toEqual([{ ok: true, agents: { claude: "ready" } }])
    expect(busy).toEqual([true, false, true, false])
  })

  it("does not let an older ask report that the current one has finished", async () => {
    const source = heldSource()
    const busy: boolean[] = []
    const check = createReadinessCheck(
      source,
      () => undefined,
      (value) => busy.push(value),
    )

    const abandoned = check.check()
    check.abandon()
    const asked = check.check()
    expect(busy).toEqual([true, false, true])

    source.answer(0, { ok: false, reason: "unreachable" })
    await abandoned
    expect(busy).toEqual([true, false, true])
    void check.check()
    expect(source.asked).toBe(2)

    source.answer(1, { ok: true, agents: { claude: "ready" } })
    await asked
    expect(busy).toEqual([true, false, true, false])
  })

  it("reports busy for as long as the ask it started runs", async () => {
    const source = heldSource()
    const busy: boolean[] = []
    const check = createReadinessCheck(
      source,
      () => undefined,
      (value) => busy.push(value),
    )

    const asked = check.check()
    expect(busy).toEqual([true])
    void check.check()
    expect(busy).toEqual([true])

    source.answer(0, { ok: true, agents: { claude: "ready" } })
    await asked
    expect(busy).toEqual([true, false])

    check.abandon()
    expect(busy).toEqual([true, false])
  })
})
