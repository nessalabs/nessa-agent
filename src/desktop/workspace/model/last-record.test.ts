import { expect, it } from "vitest"
import { homeShown, lastRecord, rememberedSession, type LastRecord } from "./last-record"

type Live = { session: string | undefined; draft: boolean; paneSession: string }

const lives: readonly Live[] = [undefined, "v1", "v2"].flatMap((session) =>
  [false, true].flatMap((draft) =>
    ["", "a"].map((paneSession) => ({ session, draft, paneSession })),
  ),
)

function* walks(length: number): Generator<readonly Live[]> {
  if (length === 0) {
    yield []
    return
  }
  for (const head of walks(length - 1)) for (const live of lives) yield [...head, live]
}

it("shows a home or a conversation, never both, and the newest record on every walk", () => {
  let checked = 0
  for (const walk of walks(4)) {
    let record: LastRecord<string> | null = null
    let newest: "draft" | string | undefined
    for (const live of walk) {
      record = lastRecord(record, "a", live)
      if (live.session !== undefined) newest = live.session
      else if (live.draft) newest = "draft"
      const session = rememberedSession(record, "a")
      const home = homeShown(record, "a", live)
      expect(home && session !== undefined).toBe(false)
      if (live.session !== undefined) expect(session).toBe(live.session)
      else if (live.draft) {
        expect(home).toBe(true)
        expect(session).toBeUndefined()
      } else if (newest === "draft") {
        expect(home).toBe(live.paneSession === "")
        expect(session).toBeUndefined()
      } else expect(session).toBe(newest)
      checked += 1
    }
  }
  expect(checked).toBeGreaterThan(20_000)
})

it("forgets the listed session once a refused first message turns it back into a draft", () => {
  const listed = lastRecord<string>(null, "a", { session: "Hey", draft: false })
  const home = lastRecord(listed, "a", { session: undefined, draft: true })
  expect(rememberedSession(home, "a")).toBeUndefined()
  expect(homeShown(home, "a", { draft: true, paneSession: "a" })).toBe(true)
  const closing = lastRecord(home, "a", { session: undefined, draft: false })
  expect(rememberedSession(closing, "a")).toBeUndefined()
  expect(homeShown(closing, "a", { draft: false, paneSession: "" })).toBe(true)
})

it("keeps the newest record of an id across another id shown in between", () => {
  const a = lastRecord<string>(null, "a", { session: undefined, draft: true })
  const b = lastRecord(a, "b", { session: undefined, draft: false })
  const back = lastRecord(b, "a", { session: undefined, draft: false })
  expect(homeShown(back, "a", { draft: false, paneSession: "" })).toBe(true)
  expect(rememberedSession(back, "a")).toBeUndefined()
})

it("reads nothing for another id", () => {
  const record = lastRecord<string>(null, "a", { session: "Hey", draft: false })
  expect(rememberedSession(record, "b")).toBeUndefined()
  expect(homeShown(record, "b", { draft: false, paneSession: "" })).toBe(false)
  expect(homeShown(null, "", { draft: false, paneSession: "" })).toBe(false)
})
