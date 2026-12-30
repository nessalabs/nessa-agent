import { expect, it } from "vitest"
import { keepsUnsent } from "./unsent-tab"

const chat = { id: "c1", draft: [], turns: [], error: "It went wrong." }

it("[PANELSEND-003|test|marks-what-was-not-sent] marks a kept prompt and one nobody knows arrived", () => {
  const kept = { ...chat, draft: ["look"] }
  const lost = { ...chat, turns: [{ from: "user", receipt: "unknown" }] }
  for (const item of [kept, lost]) {
    expect(keepsUnsent(item, "c0")).toBe(true)
    expect(keepsUnsent(item, "c1")).toBe(false)
    expect(keepsUnsent({ ...item, error: undefined }, "c0")).toBe(false)
  }
  const sent = { ...chat, turns: [{ from: "user", receipt: "delivered" }] }
  expect(keepsUnsent(sent, "c0")).toBe(false)
})
