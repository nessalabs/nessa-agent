/**
 * Settings › Linked devices, one test at least per ordering row L1–L25.
 * L1 (no gateway) is the tab's. L8's "cancel does not create" and L20's
 * credential filter are the adapter's; the rows they share with the reducer
 * are here.
 */
import { describe, expect, it } from "vitest"
import {
  approvable,
  canPair,
  canPoll,
  canStartPairing,
  canToggle,
  initialLinkedDevicesState,
  linkedDevicesReducer,
  linkingShown,
  type Enrollment,
  type LinkedDevicesEvent,
  type LinkedDevicesState,
  type NoticeKind,
  type Outcome,
} from "./linked-devices"
import { linkingNoticeText, noticeText, sentences } from "./linked-device-words"

const invitation = "00112233445566778899aabbccddeeff"
const other = "ffeeddccbbaa99887766554433221100"
const key = "11".repeat(32)
const fingerprint = "182ff9da701fd144e2fd2cd41da8ddba979eb01b2bf7fcc3376f4b1b2ecee4e7"
const later = 1_900_000_000_000

function enrollment(patch: Partial<Enrollment> & Pick<Enrollment, "phase">): Enrollment {
  return { invitationId: invitation, expiresAtMs: later, ...patch }
}

function reduce(state: LinkedDevicesState, ...events: LinkedDevicesEvent[]) {
  return events.reduce(linkedDevicesReducer, state)
}

function connected(
  value: Outcome<unknown> = {
    ok: true,
    value: { kind: "on", enrollments: [], devices: [] },
  },
) {
  return reduce(
    initialLinkedDevicesState(),
    { type: "connected" },
    { type: "answered", seq: 1, outcome: value },
  )
}

const on = () => connected()

const wireCodes = [
  "pairing_not_configured",
  "pairing_not_found",
  "pairing_busy",
  "pairing_unavailable",
  "pairing_address_in_use",
  "pairing_slot_occupied",
  "pairing_capacity",
  "pairing_conflict",
  "pairing_ineligible",
  "forbidden",
  "unauthorized",
  "invalid_request",
  "temporarily_unavailable",
  "credential_not_found",
  "credential_conflict",
  "credential_capacity",
]

describe("linked devices", () => {
  it("L2: linking off offers Pair, which turns linking on before it opens a code", () => {
    const state = connected({ ok: true, value: { kind: "off" } })
    expect(state.linking).toBe("off")
    expect(state.pending).toBeNull()
    expect(canPair(state)).toBe(false)
    expect(canStartPairing(state)).toBe(true)
    expect(canToggle(state)).toBe(true)
    expect(linkingShown(state)).toBe(false)
    const asked = reduce(state, { type: "pair" })
    expect(asked.pending).toEqual({ kind: "setLinking", enabled: true, seq: 2 })
    expect(asked.pairAfterLinking).toBe(true)
    expect(canStartPairing(asked)).toBe(false)
  })

  it("L3: a refused owner is said in plain words, with no devices", () => {
    const state = connected({ ok: true, value: { kind: "refused" } })
    expect(state.linking).toBe("refused")
    expect(state.devices).toEqual([])
    expect(canPair(state)).toBe(false)
    expect(sentences.refused).toContain("auth recover-owner")
  })

  it("L4: linking on and nothing open offers Pair a device", () => {
    const state = on()
    expect(state.linking).toBe("on")
    expect(canPair(state)).toBe(true)
  })

  it("L5: a created code is kept, and the read that follows does not drop it", () => {
    const opened = reduce(
      on(),
      { type: "pair" },
      {
        type: "answered",
        seq: 2,
        outcome: {
          ok: true,
          value: {
            code: "ABCD-2345",
            enrollment: enrollment({ phase: "available" }),
          },
        },
      },
    )
    expect(opened.code).toMatchObject({ code: "ABCD-2345", state: "open" })
    expect(opened.pending).toMatchObject({ kind: "read", seq: 3 })
    const read = reduce(opened, {
      type: "answered",
      seq: 3,
      outcome: {
        ok: true,
        value: {
          kind: "on",
          enrollments: [enrollment({ phase: "available" })],
          devices: [],
        },
      },
    })
    expect(read.code).toMatchObject({ code: "ABCD-2345", state: "open" })
    expect(read.hiddenInvitation).toBeNull()
    expect(read.pending).toBeNull()
  })

  it("L6: a slot already open creates no code", () => {
    const state = reduce(
      on(),
      { type: "pair" },
      {
        type: "answered",
        seq: 2,
        outcome: { ok: false, failure: { kind: "slotOccupied" } },
      },
    )
    expect(state.code).toBeNull()
    expect(state.notice).toEqual({ kind: "slotOccupied", from: "action" })
    expect(state.pending).toMatchObject({ kind: "read" })
  })

  it("L7: cancel clears the code", () => {
    const held = reduce(
      on(),
      { type: "pair" },
      {
        type: "answered",
        seq: 2,
        outcome: {
          ok: true,
          value: { code: "ABCD-2345", enrollment: enrollment({ phase: "available" }) },
        },
      },
    )
    const cancelled = reduce(
      { ...held, pending: null },
      { type: "cancel", invitationId: invitation },
      {
        type: "answered",
        seq: held.seq + 1,
        outcome: {
          ok: true,
          value: enrollment({ phase: "terminal", terminal: "cancelled" }),
        },
      },
    )
    expect(cancelled.code).toBeNull()
  })

  it("L8: a refresh whose cancel failed keeps the code; one whose create failed clears it", () => {
    const held = {
      ...on(),
      code: {
        invitationId: invitation,
        code: "ABCD-2345",
        expiresAtMs: later,
        state: "open" as const,
      },
    }
    const kept = reduce(
      held,
      { type: "refresh" },
      {
        type: "answered",
        seq: held.seq + 1,
        outcome: { ok: false, failure: { kind: "busy" } },
      },
    )
    expect(kept.code?.code).toBe("ABCD-2345")
    const cleared = reduce(
      held,
      { type: "refresh" },
      {
        type: "answered",
        seq: held.seq + 1,
        outcome: { ok: false, failure: { kind: "unavailable" }, cancelled: true },
      },
    )
    expect(cleared.code).toBeNull()
  })

  it("L9: a create that was not answered shows no code, and a later open invitation says so", () => {
    const lost = reduce(
      on(),
      { type: "pair" },
      {
        type: "answered",
        seq: 2,
        outcome: { ok: false, failure: { kind: "unanswered" } },
      },
    )
    expect(lost.code).toBeNull()
    expect(lost.pending?.kind).toBe("read")
    expect(sentences.unanswered).toBe(
      "No answer. The list is read again to show where it stands.",
    )
    const found = reduce(lost, {
      type: "answered",
      seq: lost.seq,
      outcome: {
        ok: true,
        value: {
          kind: "on",
          enrollments: [enrollment({ phase: "available" })],
          devices: [],
        },
      },
    })
    expect(found.code).toBeNull()
    expect(found.hiddenInvitation).toBe(invitation)
    expect(found.notice?.kind).toBe("codeHidden")
  })

  it("L10: a claimed device shows its fingerprint and can be approved", () => {
    const state = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [enrollment({ phase: "claimed", deviceKey: key, fingerprint })],
        devices: [],
      },
    })
    expect(state.waiting).toEqual([
      expect.objectContaining({ invitationId: invitation, fingerprint, deviceKey: key }),
    ])
    expect(approvable(state.waiting[0])).toBe(true)
    const asked = reduce(state, { type: "approve", invitationId: invitation })
    expect(asked.pending).toMatchObject({ kind: "approve", deviceKey: key })
  })

  it("L11: a retryable activation stop keeps Approve and says to try again", () => {
    const waiting = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [enrollment({ phase: "claimed", deviceKey: key, fingerprint })],
        devices: [],
      },
    })
    const stopped = reduce(
      waiting,
      { type: "approve", invitationId: invitation },
      {
        type: "answered",
        seq: waiting.seq + 1,
        outcome: {
          ok: true,
          value: {
            enrollment: enrollment({ phase: "approved", deviceKey: key, fingerprint }),
            activationStopped: "retryable",
          },
        },
      },
    )
    expect(stopped.notice).toEqual({ kind: "tryAgain", from: "action" })
    expect(stopped.waiting[0]?.activation).toBe("retryable")
    const read = reduce(stopped, {
      type: "answered",
      seq: stopped.seq,
      outcome: {
        ok: true,
        value: {
          kind: "on",
          enrollments: [enrollment({ phase: "approved", deviceKey: key, fingerprint })],
          devices: [],
        },
      },
    })
    expect(read.notice?.kind).toBe("tryAgain")
    expect(approvable(read.waiting[0])).toBe(true)
  })

  it("L12: a permanent activation stop says to cancel and pair again", () => {
    const waiting = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [enrollment({ phase: "claimed", deviceKey: key, fingerprint })],
        devices: [],
      },
    })
    const stopped = reduce(
      waiting,
      { type: "approve", invitationId: invitation },
      {
        type: "answered",
        seq: waiting.seq + 1,
        outcome: {
          ok: true,
          value: {
            enrollment: enrollment({ phase: "approved", deviceKey: key, fingerprint }),
            activationStopped: "permanent",
          },
        },
      },
    )
    expect(stopped.notice?.kind).toBe("pairAgain")
    expect(noticeText.pairAgain).toMatch(/Cancel this request and pair again/)
  })

  it("L13: an active approval followed by the list shows the device", () => {
    const waiting = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [enrollment({ phase: "claimed", deviceKey: key, fingerprint })],
        devices: [],
      },
    })
    const approved = reduce(
      waiting,
      { type: "approve", invitationId: invitation },
      {
        type: "answered",
        seq: waiting.seq + 1,
        outcome: {
          ok: true,
          value: {
            enrollment: enrollment({ phase: "active", credentialId: "device-1" }),
          },
        },
      },
    )
    const listed = reduce(approved, {
      type: "answered",
      seq: approved.seq,
      outcome: {
        ok: true,
        value: {
          kind: "on",
          enrollments: [],
          devices: [{ credentialId: "device-1", issuedAt: 1_700_000_000 }],
        },
      },
    })
    expect(listed.waiting).toEqual([])
    expect(listed.devices).toEqual([
      { credentialId: "device-1", issuedAt: 1_700_000_000 },
    ])
    expect(listed.code).toBeNull()
  })

  it("L14: deny drops the waiting device", () => {
    const waiting = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [enrollment({ phase: "claimed", deviceKey: key, fingerprint })],
        devices: [],
      },
    })
    const denied = reduce(
      waiting,
      { type: "deny", invitationId: invitation },
      {
        type: "answered",
        seq: waiting.seq + 1,
        outcome: {
          ok: true,
          value: enrollment({ phase: "terminal", terminal: "denied" }),
        },
      },
    )
    expect(denied.waiting).toEqual([])
  })

  it("L15: revoke says access ends on the next read, and the next list drops the device", () => {
    const listed = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [],
        devices: [{ credentialId: "device-1", issuedAt: 10 }],
      },
    })
    const revoked = reduce(
      listed,
      { type: "askRevoke", credentialId: "device-1" },
      { type: "confirmRevoke" },
      {
        type: "answered",
        seq: listed.seq + 1,
        outcome: { ok: true, value: { credentialId: "device-1" } },
      },
    )
    expect(revoked.notice?.kind).toBe("revoked")
    expect(noticeText.revoked).toMatch(/next time it reads/)
    const after = reduce(revoked, {
      type: "answered",
      seq: revoked.seq,
      outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
    })
    expect(after.devices).toEqual([])
    expect(after.notice?.kind).toBe("revoked")
    // The next quiet poll has read the list without it: the line is spent,
    // instead of staying under the page while the tab is open.
    const polled = reduce(
      after,
      { type: "poll" },
      {
        type: "answered",
        seq: after.seq + 1,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      },
    )
    expect(polled.notice).toBeNull()
  })

  it("L16: a revoke that was not answered says it may or may not have happened", () => {
    const listed = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [],
        devices: [{ credentialId: "device-1", issuedAt: 10 }],
      },
    })
    const uncertain = reduce(
      listed,
      { type: "askRevoke", credentialId: "device-1" },
      { type: "confirmRevoke" },
      {
        type: "answered",
        seq: listed.seq + 1,
        outcome: { ok: false, failure: { kind: "unanswered" } },
      },
    )
    expect(uncertain.notice?.kind).toBe("revokeUncertain")
    expect(uncertain.pending?.kind).toBe("read")
  })

  it("L17: a status that says expired puts the code in the past", () => {
    const held = {
      ...on(),
      code: {
        invitationId: invitation,
        code: "ABCD-2345",
        expiresAtMs: later,
        state: "open" as const,
      },
    }
    const expired = reduce(
      held,
      { type: "expired" },
      {
        type: "answered",
        seq: held.seq + 1,
        outcome: {
          ok: true,
          value: enrollment({
            phase: "terminal",
            terminal: "expired",
            expiresAtMs: later,
          }),
        },
      },
    )
    expect(expired.code).toMatchObject({ state: "open", expiresAtMs: 0 })
  })

  it("L18: every refusal has a sentence, and none of them is a wire code", () => {
    const kinds = Object.keys(noticeText) as NoticeKind[]
    expect(kinds.length).toBeGreaterThan(0)
    const text = [
      ...Object.values(noticeText),
      ...Object.values(linkingNoticeText),
      ...Object.values(sentences),
    ].join("\n")
    for (const code of wireCodes) expect(text).not.toContain(code)
  })

  it("L19: an answer for a request since replaced changes nothing", () => {
    const pairing = reduce(on(), { type: "pair" })
    const stale = reduce(pairing, {
      type: "answered",
      seq: pairing.seq - 1,
      outcome: { ok: false, failure: { kind: "busy" } },
    })
    expect(stale).toBe(pairing)
  })

  it("a failed first read is asked again, and a settled off is not", () => {
    const failed = connected({ ok: false, failure: { kind: "unavailable" } })
    expect(failed.linking).toBe("unknown")
    expect(failed.notice?.kind).toBe("unavailable")
    expect(canPoll(failed)).toBe(true)
    const retry = reduce(failed, { type: "poll" })
    expect(retry.pending).toEqual({ kind: "read", seq: failed.seq + 1 })
    const back = reduce(retry, {
      type: "answered",
      seq: retry.seq,
      outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
    })
    expect(back.linking).toBe("on")
    expect(back.notice).toBeNull()
    const off = connected({ ok: true, value: { kind: "off" } })
    expect(canPoll(off)).toBe(false)
    expect(reduce(off, { type: "poll" })).toBe(off)
  })

  it("L21: unreachable is said, and an action's notice is kept", () => {
    const quiet = reduce(on(), { type: "unreachable" })
    expect(quiet.connection).toBe("unreachable")
    expect(quiet.notice?.kind).toBe("unreachable")
    expect(canPair(quiet)).toBe(false)
    const said = {
      ...on(),
      notice: { kind: "tryAgain" as const, from: "action" as const },
    }
    expect(reduce(said, { type: "unreachable" }).notice?.kind).toBe("tryAgain")
  })

  it("a poll read does not clear what an action said", () => {
    const said = {
      ...on(),
      notice: { kind: "tryAgain" as const, from: "action" as const },
    }
    const polled = reduce(
      said,
      { type: "poll" },
      {
        type: "answered",
        seq: said.seq + 1,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      },
    )
    expect(polled.notice?.kind).toBe("tryAgain")
  })

  it("a quiet poll in flight leaves Pair a device, Approve and the switch offered", () => {
    const polling = reduce(on(), { type: "poll" })
    expect(polling.pending).toMatchObject({ kind: "read", poll: true })
    expect(canPair(polling)).toBe(true)
    expect(canToggle(polling)).toBe(true)
    // Pairing during the poll replaces it; the poll's late answer is dropped.
    const paired = reduce(polling, { type: "pair" })
    expect(paired.pending?.kind).toBe("create")
    const late = reduce(paired, {
      type: "answered",
      seq: polling.seq,
      outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
    })
    expect(late).toBe(paired)
    // A read the person is waiting on still holds the controls.
    const reading = reduce(paired, {
      type: "answered",
      seq: paired.seq,
      outcome: { ok: false, failure: { kind: "busy" } },
    })
    expect(reading.pending).toMatchObject({ kind: "read" })
    expect(reading.pending).not.toHaveProperty("poll")
    expect(canPair(reading)).toBe(false)
  })

  it("a later poll clears a read error, and drops codeHidden once nothing is open", () => {
    const listed = on()
    const failed = reduce(
      listed,
      { type: "poll" },
      {
        type: "answered",
        seq: listed.seq + 1,
        outcome: { ok: false, failure: { kind: "unavailable" } },
      },
    )
    expect(failed.notice).toEqual({ kind: "unavailable", from: "read" })
    const recovered = reduce(
      failed,
      { type: "poll" },
      {
        type: "answered",
        seq: failed.seq + 1,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      },
    )
    expect(recovered.notice).toBeNull()
    const hidden = {
      ...on(),
      hiddenInvitation: other,
      notice: { kind: "codeHidden" as const, from: "read" as const },
    }
    const cleared = reduce(
      hidden,
      { type: "poll" },
      {
        type: "answered",
        seq: hidden.seq + 1,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      },
    )
    expect(cleared.hiddenInvitation).toBeNull()
    expect(cleared.notice).toBeNull()
  })

  it("does not approve a claimed device whose fingerprint was not computed", () => {
    const state = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [enrollment({ phase: "claimed", deviceKey: key })],
        devices: [],
      },
    })
    expect(approvable(state.waiting[0])).toBe(false)
    expect(
      reduce(state, { type: "approve", invitationId: invitation }).pending,
    ).toBeNull()
    expect(reduce(state, { type: "deny", invitationId: invitation }).pending?.kind).toBe(
      "deny",
    )
  })

  it("joins a fingerprint from an enrollment onto the device it issued", () => {
    const state = connected({
      ok: true,
      value: {
        kind: "on",
        enrollments: [
          enrollment({
            phase: "staging",
            credentialId: "device-1",
            fingerprint,
            deviceKey: key,
          }),
        ],
        devices: [{ credentialId: "device-1", issuedAt: 10 }],
      },
    })
    expect(state.devices[0]?.fingerprint).toBe(fingerprint)
  })

  it("ignores a second pair while one request is in flight", () => {
    const pairing = reduce(on(), { type: "pair" })
    expect(reduce(pairing, { type: "pair" })).toBe(pairing)
  })

  it("a hidden invitation can be cancelled", () => {
    const hidden = {
      ...on(),
      hiddenInvitation: other,
      notice: { kind: "codeHidden" as const, from: "read" as const },
    }
    const cancelling = reduce(hidden, { type: "cancel", invitationId: other })
    expect(cancelling.pending).toMatchObject({ kind: "cancel", invitationId: other })
  })

  describe("the Phone linking switch", () => {
    const off = () => connected({ ok: true, value: { kind: "off" } })

    it("L23: restarting holds the new value until a read after the drop", () => {
      const asked = reduce(off(), { type: "setLinking", enabled: true })
      expect(asked.pending).toEqual({ kind: "setLinking", enabled: true, seq: 2 })
      expect(canToggle(asked)).toBe(false)
      const restarting = reduce(asked, {
        type: "answered",
        seq: 2,
        outcome: { ok: true, value: { enabled: true, applies: "restarting" } },
      })
      expect(restarting.switching).toEqual({
        enabled: true,
        dropped: false,
        confirmed: true,
      })
      expect(restarting.linkingNotice).toBe("restarting")
      expect(linkingShown(restarting)).toBe(true)
      expect(canToggle(restarting)).toBe(false)
      expect(canPoll({ ...restarting, linking: "on" })).toBe(false)
      // The connection drops, then comes back to the restarted gateway.
      const back = reduce(restarting, { type: "unreachable" }, { type: "connected" })
      expect(back.switching).toEqual({ enabled: true, dropped: true, confirmed: true })
      expect(back.pending).toEqual({ kind: "read", seq: 3 })
      const read = reduce(back, {
        type: "answered",
        seq: 3,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      })
      expect(read.linking).toBe("on")
      expect(read.switching).toBeNull()
      expect(read.linkingNotice).toBeNull()
      expect(canPair(read)).toBe(true)
      expect(canToggle(read)).toBe(true)
    })

    const restartingToPair = () =>
      reduce(
        off(),
        { type: "pair" },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: true, value: { enabled: true, applies: "restarting" } },
        },
      )
    const onAgain = {
      ok: true,
      value: { kind: "on", enrollments: [], devices: [] },
    } as const

    it("L34: Pair while off opens a code once the restarted gateway reads on", () => {
      const restarting = restartingToPair()
      expect(restarting.pairAfterLinking).toBe(true)
      expect(restarting.switching).toEqual({
        enabled: true,
        dropped: false,
        confirmed: true,
      })
      const back = reduce(restarting, { type: "unreachable" }, { type: "connected" })
      expect(back.pending).toEqual({ kind: "read", seq: 3 })
      const read = reduce(back, { type: "answered", seq: 3, outcome: onAgain })
      expect(read.linking).toBe("on")
      expect(read.switching).toBeNull()
      expect(read.pairAfterLinking).toBe(false)
      expect(read.pending).toEqual({ kind: "create", seq: 4 })
    })

    it("L34: a read before the drop keeps waiting, and opens nothing", () => {
      const restarting = restartingToPair()
      const early = linkedDevicesReducer(
        { ...restarting, pending: { kind: "read", seq: 3 }, seq: 3 },
        { type: "answered", seq: 3, outcome: onAgain },
      )
      expect(early.pairAfterLinking).toBe(true)
      expect(early.pending).toBeNull()
    })

    it("L34: a gateway that comes back off, or a code already open, ends the wait without a create", () => {
      const back = reduce(
        restartingToPair(),
        { type: "unreachable" },
        { type: "connected" },
      )
      const off = reduce(back, {
        type: "answered",
        seq: 3,
        outcome: { ok: true, value: { kind: "off" } },
      })
      expect(off.pairAfterLinking).toBe(false)
      expect(off.pending).toBeNull()
      const open = reduce(back, {
        type: "answered",
        seq: 3,
        outcome: {
          ok: true,
          value: {
            kind: "on",
            enrollments: [enrollment({ phase: "available", invitationId: invitation })],
            devices: [],
          },
        },
      })
      expect(open.pairAfterLinking).toBe(false)
      expect(open.hiddenInvitation).toBe(invitation)
      expect(open.pending).toBeNull()
    })

    it("L34: a refused change or a stalled restart ends the wait", () => {
      const refused = reduce(
        off(),
        { type: "pair" },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: false, failure: { kind: "addressInUse" } },
        },
        { type: "answered", seq: 3, outcome: { ok: true, value: { kind: "off" } } },
      )
      expect(refused.pairAfterLinking).toBe(false)
      expect(refused.linkingNotice).toBe("addressInUse")
      expect(refused.pending).toBeNull()
      const stalled = reduce(restartingToPair(), { type: "switchStalled" })
      expect(stalled.pairAfterLinking).toBe(false)
      const late = reduce(stalled, { type: "answered", seq: 3, outcome: onAgain })
      expect(late.pending).toBeNull()
    })

    it("L34: an answer lost to the restart still opens a code after it", () => {
      const lost = reduce(
        off(),
        { type: "pair" },
        { type: "unreachable" },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: false, failure: { kind: "unanswered" } },
        },
        { type: "connected" },
        { type: "answered", seq: 3, outcome: onAgain },
      )
      expect(lost.pending).toEqual({ kind: "create", seq: 4 })
      expect(lost.pairAfterLinking).toBe(false)
    })

    it("L23: a read before the drop does not end the restart", () => {
      const restarting = reduce(
        off(),
        { type: "setLinking", enabled: true },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: true, value: { enabled: true, applies: "restarting" } },
        },
      )
      const early = linkedDevicesReducer(
        { ...restarting, pending: { kind: "read", seq: 3 }, seq: 3 },
        { type: "answered", seq: 3, outcome: { ok: true, value: { kind: "off" } } },
      )
      expect(early.switching).toEqual({ enabled: true, dropped: false, confirmed: true })
      expect(linkingShown(early)).toBe(true)
    })

    it("L24: an answer lost to the restart holds the switch like restarting", () => {
      const asked = reduce(on(), { type: "setLinking", enabled: false })
      const lost = reduce(
        asked,
        { type: "unreachable" },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: false, failure: { kind: "unanswered" } },
        },
      )
      expect(lost.switching).toEqual({ enabled: false, dropped: true, confirmed: false })
      expect(lost.linkingNotice).toBeNull()
      expect(linkingShown(lost)).toBe(false)
      const back = reduce(lost, { type: "connected" })
      const read = reduce(back, {
        type: "answered",
        seq: 3,
        outcome: { ok: true, value: { kind: "off" } },
      })
      expect(read.switching).toBeNull()
      expect(read.linking).toBe("off")
      expect(read.linkingNotice).toBeNull()
    })

    it("L24: a restart not seen through within its wait lets go and says so", () => {
      const restarting = reduce(
        off(),
        { type: "setLinking", enabled: true },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: true, value: { enabled: true, applies: "restarting" } },
        },
        { type: "unreachable" },
      )
      const stalled = reduce(restarting, { type: "switchStalled" })
      expect(stalled.switching).toBeNull()
      expect(stalled.linkingNotice).toBe("stalled")
      expect(linkingShown(stalled)).toBe(false)
      expect(stalled.pending).toBeNull()
      expect(linkingNoticeText.stalled).toMatch(/saved/)
      // The gateway comes back after all: its read speaks, not the stall.
      const back = reduce(stalled, { type: "connected" })
      expect(back.linkingNotice).toBeNull()
      expect(back.pending).toEqual({ kind: "read", seq: 3 })
      // Still connected when the wait ends: it reads at once.
      const connectedStall = reduce(
        off(),
        { type: "setLinking", enabled: true },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: true, value: { enabled: true, applies: "restarting" } },
        },
        { type: "switchStalled" },
      )
      expect(connectedStall.pending).toEqual({ kind: "read", seq: 3 })
      expect(reduce(off(), { type: "switchStalled" })).toEqual(off())
    })

    it("L24: the wait ending while the returned gateway's read is out leaves that read to answer", () => {
      const reading = reduce(
        off(),
        { type: "setLinking", enabled: true },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: true, value: { enabled: true, applies: "restarting" } },
        },
        { type: "unreachable" },
        { type: "connected" },
      )
      expect(reading.pending).toEqual({ kind: "read", seq: 3 })
      expect(reduce(reading, { type: "switchStalled" })).toBe(reading)
      const read = reduce(reading, {
        type: "answered",
        seq: 3,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      })
      expect(read.switching).toBeNull()
      expect(read.linkingNotice).toBeNull()
    })

    it("L24: a lost answer past the wait does not claim the change was saved", () => {
      const lost = reduce(
        on(),
        { type: "setLinking", enabled: false },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: false, failure: { kind: "unanswered" } },
        },
        { type: "switchStalled" },
      )
      expect(lost.linkingNotice).toBe("unconfirmed")
      expect(linkingNoticeText.unconfirmed).not.toMatch(/saved/)
      // Still connected: the wait's read answers, and the notice goes.
      expect(lost.pending).toEqual({ kind: "read", seq: 3 })
      const read = reduce(lost, {
        type: "answered",
        seq: 3,
        outcome: { ok: true, value: { kind: "on", enrollments: [], devices: [] } },
      })
      expect(read.linkingNotice).toBeNull()
    })

    it("L25: a refusal is said under the switch, which shows the gateway's state", () => {
      const refused = reduce(
        off(),
        { type: "setLinking", enabled: true },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: false, failure: { kind: "addressInUse" } },
        },
      )
      expect(refused.linkingNotice).toBe("addressInUse")
      expect(refused.linking).toBe("off")
      expect(linkingShown(refused)).toBe(false)
      expect(refused.pending).toEqual({ kind: "read", seq: 3 })
      expect(linkingNoticeText.addressInUse).toMatch(/port/)
    })

    it("L25: busy is said as another change, not another pairing", () => {
      const busy = reduce(
        off(),
        { type: "setLinking", enabled: true },
        { type: "answered", seq: 2, outcome: { ok: false, failure: { kind: "busy" } } },
      )
      expect(busy.linkingNotice).toBe("linkingBusy")
      expect(linkingNoticeText.linkingBusy).not.toMatch(/pairing/)
      const audit = reduce(
        off(),
        { type: "setLinking", enabled: true },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: false, failure: { kind: "auditUnavailable" } },
        },
      )
      expect(audit.linkingNotice).toBe("auditUnavailable")
      expect(audit.pending).toEqual({ kind: "read", seq: 3 })
    })

    it("L25: unchanged says nothing more and reads again", () => {
      const same = reduce(
        on(),
        { type: "setLinking", enabled: false },
        {
          type: "answered",
          seq: 2,
          outcome: { ok: true, value: { enabled: false, applies: "unchanged" } },
        },
      )
      expect(same.linkingNotice).toBeNull()
      expect(same.switching).toBeNull()
      expect(same.pending).toEqual({ kind: "read", seq: 3 })
    })

    it("the switch is not offered while unknown, refused, unreachable or busy", () => {
      expect(canToggle(initialLinkedDevicesState())).toBe(false)
      expect(canToggle(connected({ ok: true, value: { kind: "refused" } }))).toBe(false)
      expect(canToggle(reduce(off(), { type: "unreachable" }))).toBe(false)
      const busy = reduce(on(), { type: "pair" })
      expect(canToggle(busy)).toBe(false)
      expect(reduce(busy, { type: "setLinking", enabled: false })).toBe(busy)
      // Flipping to the value it already has sends nothing.
      const same = on()
      expect(reduce(same, { type: "setLinking", enabled: true })).toBe(same)
    })
  })
})
