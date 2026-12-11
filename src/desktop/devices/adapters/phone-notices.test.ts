import { expect, it } from "vitest"
import type { IntroducedPhone } from "../model/introduced-phones"
import { phoneNoticeText, waitingPhoneNotices } from "./phone-notices"

const phone = (invitationId: string, deviceName: string): IntroducedPhone => ({
  invitationId,
  deviceKey: "bb",
  deviceName,
  platform: "iPhone",
  fingerprint: "f".repeat(64),
  shortFingerprint: "FFFF FFFF FFFF FFFF",
  requestedAtMs: 0,
  expiresAtMs: 1,
})

it("[NINTRO-007|test|notice-only-for-new-requests] announces each request once, the first time a snapshot holds it", () => {
  const said: string[] = []
  const apply = waitingPhoneNotices((each) => said.push(phoneNoticeText(each)))
  apply([phone("a", "Kitchen iPhone")])
  apply([phone("a", "Kitchen iPhone")])
  apply([])
  apply([phone("a", "Kitchen iPhone"), phone("b", "Saurav’s iPhone")])
  expect(said).toEqual([
    "“Kitchen iPhone” wants to use this Mac",
    "“Saurav’s iPhone” wants to use this Mac",
  ])
})
