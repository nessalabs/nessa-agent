import { describe, expect, it } from "vitest"
import {
  emptyInvite,
  initialInvites,
  inviteDetail,
  inviteToSend,
  invitesReducer,
  lapseWords,
  type InviteDraft,
  type InvitesEvent,
  type InvitesState,
} from "./team-invites"

const ready: InviteDraft = { email: " Priya@Nessa.dev ", name: " Priya ", role: "admin" }
const unready: InviteDraft = { email: "priya", name: "", role: "member" }

const states: readonly InvitesState[] = [
  { kind: "idle", seq: 4 },
  { kind: "idle", seq: 4, refusal: { code: "invite_not_found", change: "withdraw" } },
  { kind: "drafting", seq: 4, draft: emptyInvite },
  { kind: "drafting", seq: 4, draft: unready },
  { kind: "drafting", seq: 4, draft: ready },
  {
    kind: "drafting",
    seq: 4,
    draft: ready,
    refusal: { code: "person_capacity", change: "invite" },
  },
  {
    kind: "sending",
    seq: 4,
    change: {
      kind: "invite",
      draft: ready,
      invite: { email: "Priya@Nessa.dev", role: "admin", name: "Priya" },
    },
  },
  { kind: "sending", seq: 4, change: { kind: "withdraw", id: "inv_2" } },
]

const events: readonly InvitesEvent[] = [
  { type: "open" },
  { type: "draft", draft: unready },
  { type: "draft", draft: ready },
  { type: "cancel" },
  { type: "send" },
  { type: "withdraw", id: "inv_9" },
  { type: "settled", seq: 4 },
  { type: "settled", seq: 3 },
  { type: "settled", seq: 5 },
  { type: "refused", seq: 4, code: "person_capacity" },
  { type: "refused", seq: 3, code: "person_capacity" },
  { type: "refused", seq: 4, code: undefined },
]

const every = states.flatMap((state) =>
  events.map((event) => ({ state, event, next: invitesReducer(state, event) })),
)

describe("[IDP-012|test|every-state-against-every-event] invites reducer", () => {
  it("counts a new send and nothing else", () => {
    for (const { state, next } of every) {
      const sent = next.kind === "sending" && next !== state
      expect(next.seq).toBe(sent ? state.seq + 1 : state.seq)
    }
  })

  it("leaves a send only by its own answer", () => {
    for (const { state, event, next } of every) {
      if (state.kind !== "sending") continue
      const own =
        (event.type === "settled" || event.type === "refused") && event.seq === state.seq
      if (own) expect(next.kind).not.toBe("sending")
      else expect(next).toBe(state)
    }
  })

  it("ignores an answer when nothing is out", () => {
    for (const { state, event, next } of every) {
      if (state.kind === "sending") continue
      if (event.type === "settled" || event.type === "refused") expect(next).toBe(state)
    }
  })

  it("sends an invite only from a draft that can be sent", () => {
    for (const { state, event, next } of every) {
      if (next === state || next.kind !== "sending") continue
      if (next.change.kind === "invite") {
        expect(event.type).toBe("send")
        expect(state.kind).toBe("drafting")
        expect(next.change.invite).toEqual(inviteToSend(next.change.draft))
      } else {
        expect(event.type).toBe("withdraw")
        expect(state.kind).toBe("idle")
      }
    }
  })

  it("keeps the draft and says why when an invite is refused", () => {
    for (const { state, event, next } of every) {
      if (state.kind !== "sending" || event.type !== "refused") continue
      if (event.seq !== state.seq) continue
      if (state.change.kind === "invite")
        expect(next).toEqual({
          kind: "drafting",
          seq: state.seq,
          draft: state.change.draft,
          refusal: { code: event.code, change: "invite" },
        })
      else
        expect(next).toEqual({
          kind: "idle",
          seq: state.seq,
          refusal: { code: event.code, change: "withdraw" },
        })
    }
  })

  it("drops an old refusal once the person acts again", () => {
    for (const { state, event, next } of every) {
      if (next === state || next.kind === "sending") continue
      if (event.type === "refused") continue
      expect("refusal" in next ? next.refusal : undefined).toBeUndefined()
    }
  })

  it("opens only from rest and closes only a draft", () => {
    for (const { state, event, next } of every) {
      if (event.type === "open")
        expect(next.kind).toBe(state.kind === "idle" ? "drafting" : state.kind)
      if (event.type === "cancel")
        expect(next.kind).toBe(state.kind === "drafting" ? "idle" : state.kind)
    }
  })

  it("starts at rest", () => {
    expect(initialInvites).toEqual({ kind: "idle", seq: 0 })
  })
})

describe("[IDP-012|test|one-press-sends-one-invite-and-a-refusal-keeps-the-draft] what an invite sends", () => {
  it("trims the address and the name and leaves an empty name out", () => {
    expect(inviteToSend(ready)).toEqual({
      email: "Priya@Nessa.dev",
      role: "admin",
      name: "Priya",
    })
    expect(inviteToSend({ email: "a@b", name: "  ", role: "member" })).toEqual({
      email: "a@b",
      role: "member",
    })
  })

  it("holds back what is not one local part and one domain", () => {
    for (const email of ["", "priya", "@b.dev", "a@", "a@b@c", "a b@c.dev"])
      expect(inviteToSend({ email, name: "", role: "member" })).toBeUndefined()
    const long = `${"a".repeat(250)}@b.dev`
    expect(inviteToSend({ email: long, name: "", role: "member" })).toBeUndefined()
  })
})

describe("[IDP-012|test|an-invite-waits-with-its-role-and-days] how long an invite has", () => {
  const now = 1_000_000
  it("counts days begun, then today, then lapsed", () => {
    expect(lapseWords(now + 14 * 86_400, now)).toBe("14 days left")
    expect(lapseWords(now + 14 * 86_400 - 5, now)).toBe("14 days left")
    expect(lapseWords(now + 86_400 + 5, now)).toBe("2 days left")
    expect(lapseWords(now + 86_400, now)).toBe("1 day left")
    expect(lapseWords(now + 86_399, now)).toBe("lapses today")
    expect(lapseWords(now, now)).toBe("lapsed")
  })

  it("says only the role for an invite the provider keeps", () => {
    expect(inviteDetail({ id: "i", email: "a@b", role: "admin" }, now)).toBe("Admin")
    expect(
      inviteDetail(
        { id: "i", email: "a@b", role: "member", expiresAt: now + 2 * 86_400 },
        now,
      ),
    ).toBe("Member · 2 days left")
  })
})
