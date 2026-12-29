import { expect, it } from "vitest"
import { refusedAccess } from "./access"

it("refuses only what the chat, or before it starts its model, does not offer (ACCESS-002)", () => {
  const asksOnly = { mode: "ask", modes: ["ask"] } as const
  expect(refusedAccess(asksOnly, ["ask", "auto", "full"])).toEqual(["auto", "full"])
  expect(refusedAccess(undefined, ["ask", "full"])).toEqual(["auto"])
  expect(refusedAccess({ mode: "ask", modes: [] }, ["ask"])).toEqual([])
  expect(refusedAccess(undefined, undefined)).toEqual([])
})
