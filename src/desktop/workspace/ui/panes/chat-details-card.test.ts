import { expect, it } from "vitest"
import { cardPlace } from "./chat-details-card"

const rect = (top: number, bottom: number) =>
  ({ top, bottom, height: bottom - top }) as DOMRect

it("ends the card 12px above the composer however little room there is", () => {
  const pane = rect(40, 260)
  const roomy = cardPlace(pane, rect(40, 80), rect(200, 250))
  expect(roomy.top + roomy.maxHeight).toBe(200 - 40 - 12)
  const tight = cardPlace(pane, rect(40, 40), rect(130, 250))
  expect(tight.top + tight.maxHeight).toBe(130 - 40 - 12)
  const none = cardPlace(pane, rect(40, 80), rect(60, 250))
  expect(none.maxHeight).toBe(0)
})
