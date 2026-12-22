import { describe, expect, it } from "vitest"
import { noticeText } from "../../settings/model/linked-device-words"
import { allowShown, newlyWaiting, type IntroducedPhone } from "./introduced-phones"
import { allowAnswer, declineAnswer } from "./phone-answers"

const phone: IntroducedPhone = {
  invitationId: "aa",
  deviceKey: "bb",
  deviceName: "Kitchen iPhone",
  platform: "iPhone",
  fingerprint: "f".repeat(64),
  shortFingerprint: "FFFF FFFF FFFF FFFF",
  requestedAtMs: 10,
  expiresAtMs: 1_000,
}

describe("introduced phones", () => {
  it("names only requests not seen before", () => {
    expect(
      newlyWaiting(new Set(["aa"]), [phone, { ...phone, invitationId: "cc" }]),
    ).toEqual([{ ...phone, invitationId: "cc" }])
  })

  it("shows a request in flight until it is answered, and after that what the clock says", () => {
    expect(allowShown({ kind: "idle" }, phone, 999)).toEqual({ kind: "idle" })
    expect(allowShown({ kind: "idle" }, phone, 1_000)).toEqual({ kind: "expired" })
    expect(allowShown({ kind: "allowing" }, phone, 5_000)).toEqual({ kind: "allowing" })
    expect(allowShown({ kind: "failed", sentence: "x" }, phone, 5_000)).toEqual({
      kind: "expired",
    })
  })

  it("says an answer with the pairing sentences Settings owns", () => {
    const enrollment = { invitationId: "aa", phase: "active" as const, expiresAtMs: 0 }
    expect(allowAnswer({ ok: true, value: { enrollment } })).toEqual({ done: true })
    expect(
      allowAnswer({ ok: true, value: { enrollment, activationStopped: "retryable" } }),
    ).toEqual({ done: false, sentence: noticeText.tryAgain })
    expect(
      allowAnswer({ ok: true, value: { enrollment, activationStopped: "permanent" } }),
    ).toEqual({ done: false, sentence: noticeText.pairAgain })
    expect(allowAnswer({ ok: false, failure: { kind: "ineligible" } })).toEqual({
      done: false,
      sentence: noticeText.ineligible,
    })
    expect(declineAnswer({ ok: true, value: enrollment })).toEqual({ done: true })
    expect(declineAnswer({ ok: false, failure: { kind: "unanswered" } })).toEqual({
      done: false,
      sentence: noticeText.unanswered,
    })
  })
})
