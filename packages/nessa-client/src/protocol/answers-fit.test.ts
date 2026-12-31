import "./product-shapes-at-once.js"
import { expect, it } from "vitest"
import { productMethodResults } from "../generated/product-shapes.js"
import { checkedAnswer } from "./answer-rules.js"
import { fittingAnswer } from "./product-shape.js"

it("[MODEL-070|test|client-decodes-switch-result-and-mutation-users] checks the mode only for switch receipts", () => {
  const read = (answer: object) =>
    fittingAnswer("sessions.setAgent", { requestId: "switch", ...answer })
  expect(read({ applied: true, approvalMode: "ask" })).toMatchObject({ applied: true })
  expect(read({ applied: false })).toMatchObject({ applied: false })
  for (const answer of [
    { applied: true },
    { applied: false, approvalMode: "ask" },
    { applied: true, approvalMode: "invented" },
  ])
    expect(() => read(answer), JSON.stringify(answer)).toThrow()
  const mutations = Object.entries(productMethodResults).filter(([, results]) =>
    results?.includes("SessionMutationResult"),
  )
  expect(mutations.length).toBeGreaterThan(0)
  for (const [method] of mutations)
    for (const applied of [true, false]) {
      const answer = { requestId: "action", applied }
      expect(fittingAnswer(method, answer)).toEqual(answer)
    }
})

it("[IDP-006|test|membership-says-whether-people-are-managed-here] reads a membership only when it says so", () => {
  for (const answer of [{ source: "listing", managed: true }, { managed: false }])
    expect(fittingAnswer("organization.getMembershipSource", answer)).toEqual(answer)
  for (const answer of [{ source: "listing" }, {}, { managed: "yes" }])
    expect(() => fittingAnswer("organization.getMembershipSource", answer)).toThrow()
  const kept = { inviteId: "sub_3f1c2d4e-0000-4000-8000-000000000001" }
  const invite = {
    ...kept,
    email: "grace@example.com",
    role: "admin",
    invitedAtSeconds: 100,
  }
  const page = { items: [invite], next: kept.inviteId }
  expect(fittingAnswer("invites.create", kept)).toEqual(kept)
  expect(fittingAnswer("invites.list", page)).toEqual(page)
})

it("[FOLLOW-025|test|sub-tasks-in-the-client] refuses a page of sub-tasks without a way on", () => {
  const read = (answer: { items: []; complete: boolean; next?: { number: number } }) =>
    checkedAnswer("issues.listChildren", answer, { issue: "1" })
  const page = { items: [] as [], complete: false, next: { number: 2 } }
  expect(read(page)).toEqual(page)
  expect(() => read({ items: [], complete: false })).toThrow()
})
