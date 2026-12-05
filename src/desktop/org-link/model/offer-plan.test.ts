import { describe, expect, it } from "vitest"
import { offerPlan, type SentOffer } from "./offer-plan"

const mac = "a".repeat(64)
const other = "b".repeat(64)
const kai = { kind: "person", id: "kai" } as const
const design = { kind: "group", id: "design" } as const

const sent = (
  offerId: string,
  subject: SentOffer["subject"],
  offeredAtMs: number,
  gatewayKey = mac,
): SentOffer => ({ offerId, subject, offeredAtMs, gatewayKey })

describe("offerPlan", () => {
  it("posts each wanted subject that has no offer from this Mac, once", () => {
    expect(offerPlan([kai, design, kai], [], mac)).toEqual({
      post: [kai, design],
      withdraw: [],
    })
  })

  it("withdraws offers for subjects no longer shared with and keeps the oldest of duplicates", () => {
    expect(
      offerPlan(
        [kai],
        [
          sent("o3", kai, 5),
          sent("o1", kai, 5),
          sent("o2", design, 1),
          sent("o0", kai, 9),
        ],
        mac,
      ),
    ).toEqual({ post: [], withdraw: ["o2", "o3", "o0"] })
  })

  it("leaves offers from another gateway alone", () => {
    expect(offerPlan([], [sent("o1", kai, 1, other)], mac)).toEqual({
      post: [],
      withdraw: [],
    })
    expect(offerPlan([kai], [sent("o1", kai, 1, other)], mac)).toEqual({
      post: [kai],
      withdraw: [],
    })
  })

  it("wants nothing once unlinked: everything from this Mac is withdrawn", () => {
    expect(offerPlan([], [sent("o1", kai, 1), sent("o2", design, 2)], mac)).toEqual({
      post: [],
      withdraw: ["o1", "o2"],
    })
  })

  it("withdraws only duplicates when the Mac's list of who it shares with is cut short", () => {
    expect(
      offerPlan(
        [kai],
        [sent("o1", kai, 1), sent("o2", design, 2), sent("o3", design, 3)],
        mac,
        false,
      ),
    ).toEqual({ post: [], withdraw: ["o3"] })
  })
})
