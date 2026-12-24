import assert from "node:assert/strict"
import { describe, test } from "node:test"
import type { RecordRow, RecordSnapshot } from "./api.ts"
import {
  ANSWER_RECORDS,
  AUTHORITY_RECORDS,
  type Answer,
  type AnswerRow,
  type AuthorityRow,
  answersMatchAudit,
  authoritySpec,
  committedRevisionsInAudit,
  MalformedAnswer,
  oneWinnerPerRevision,
  readAnswer,
  revisionIsCommitCount,
  tally,
} from "./enterprise.ts"

const BOOT = "boot-a"

function served(
  audit: AuthorityRow["audit"],
  overrides: Partial<AuthorityRow> = {},
): RecordRow {
  const commits = audit.filter((entry) => entry.outcome === "committed").length
  const value: AuthorityRow = {
    enterprise: "ent-eval",
    revision: 1 + commits,
    orgs: [],
    audit: [{ outcome: "founded", revision: 1 }, ...audit],
    boot: BOOT,
    refusals: ["not_allowed", "not_member"],
    ...overrides,
  }
  return { record: AUTHORITY_RECORDS, key: [value.enterprise], value }
}

function answered(
  seq: number,
  answer: Answer,
  extra: Partial<Omit<AnswerRow, "seq" | "answer">> = {},
): RecordRow {
  const value: AnswerRow = {
    seq,
    boot: BOOT,
    method: "enterprise.publish",
    answer,
    ...extra,
  }
  return { record: ANSWER_RECORDS, key: [seq], value }
}

function snapshot(
  authority: readonly RecordRow[],
  answers: readonly RecordRow[],
): RecordSnapshot {
  return { [AUTHORITY_RECORDS]: authority, [ANSWER_RECORDS]: answers }
}

const commit = (revision: number): Answer => ({ kind: "committed", revision })
const refuse = (code: string): Answer => ({ kind: "error", code, message: code })
const lost: Answer = { kind: "unreachable", reason: "timed out" }

describe("enterprise authority records", () => {
  test("an answered commit with its audit entry holds", () => {
    const seen = snapshot(
      [served([{ outcome: "committed", revision: 2 }])],
      [answered(1, commit(2))],
    )
    assert.deepEqual(answersMatchAudit.check(seen, []), { holds: true })
    assert.deepEqual(revisionIsCommitCount.check(seen, []), { holds: true })
  })

  test("a commit answered without its audit entry fails", () => {
    const seen = snapshot([served([])], [answered(1, commit(2))])
    assert.equal(answersMatchAudit.check(seen, []).holds, false)
  })

  test("an audit commit with no answer fails unless a call went unanswered", () => {
    const audit = [{ outcome: "committed" as const, revision: 2 }]
    assert.equal(answersMatchAudit.check(snapshot([served(audit)], []), []).holds, false)
    const unanswered = answered(1, lost, { boot: null, lostIn: BOOT })
    assert.deepEqual(
      answersMatchAudit.check(snapshot([served(audit)], [unanswered]), []),
      { holds: true },
    )
  })

  test("a call lost in an earlier boot or a lost view excuses nothing", () => {
    const audit = [{ outcome: "committed" as const, revision: 2 }]
    const earlier = answered(1, lost, { boot: null, lostIn: "boot-old" })
    assert.equal(
      answersMatchAudit.check(snapshot([served(audit)], [earlier]), []).holds,
      false,
    )
    const view = answered(1, lost, {
      boot: null,
      lostIn: BOOT,
      method: "enterprise.view",
    })
    assert.equal(
      answersMatchAudit.check(snapshot([served(audit)], [view]), []).holds,
      false,
    )
  })

  test("one lost call excuses one extra outcome, not a commit and a refusal", () => {
    const audit = [
      { outcome: "committed" as const, revision: 2 },
      { outcome: "refused" as const, refusal: "not_allowed" },
    ]
    const unanswered = answered(1, lost, { boot: null, lostIn: BOOT })
    assert.equal(
      answersMatchAudit.check(snapshot([served(audit)], [unanswered]), []).holds,
      false,
    )
  })

  test("refusals count only for codes the authority names, never for views", () => {
    const seen = snapshot(
      [served([{ outcome: "refused", refusal: "not_allowed" }])],
      [
        answered(1, refuse("not_allowed")),
        answered(2, refuse("conflict")),
        answered(3, refuse("busy")),
        answered(4, refuse("unavailable")),
        answered(5, refuse("not_member"), { method: "enterprise.view" }),
      ],
    )
    assert.equal(tally(seen).refusedSeen, 1)
    assert.deepEqual(answersMatchAudit.check(seen, []), { holds: true })
  })

  test("answers from an earlier boot are not counted against the current audit", () => {
    const seen = snapshot([served([])], [answered(1, commit(2), { boot: "boot-old" })])
    assert.equal(tally(seen).committedSeen, 0)
    assert.deepEqual(answersMatchAudit.check(seen, []), { holds: true })
  })

  test("a commit answered at a revision the audit never reached fails", () => {
    const audit = [{ outcome: "committed" as const, revision: 2 }]
    assert.deepEqual(
      committedRevisionsInAudit.check(
        snapshot([served(audit)], [answered(1, commit(2))]),
        [],
      ),
      { holds: true },
    )
    const wrong = snapshot([served(audit)], [answered(1, commit(999))])
    assert.equal(committedRevisionsInAudit.check(wrong, []).holds, false)
    assert.deepEqual(answersMatchAudit.check(wrong, []), { holds: true })
    const twice = snapshot(
      [served(audit)],
      [
        answered(1, commit(2)),
        answered(2, commit(2)),
        answered(3, lost, { boot: null, lostIn: BOOT }),
      ],
    )
    assert.equal(committedRevisionsInAudit.check(twice, []).holds, false)
  })

  test("audit commits out of revision order fail", () => {
    const seen = snapshot([served([{ outcome: "committed", revision: 5 }])], [])
    assert.equal(revisionIsCommitCount.check(seen, []).holds, false)
  })

  test("a revision ahead of its audit commits fails", () => {
    const seen = snapshot([served([], { revision: 3 })], [])
    assert.equal(revisionIsCommitCount.check(seen, []).holds, false)
  })

  test("a retired enterprise has no revision to compare", () => {
    const seen = snapshot([served([{ outcome: "retiredInto" }], { revision: null })], [])
    assert.deepEqual(revisionIsCommitCount.check(seen, []), { holds: true })
  })

  test("two writers of one race committing fails, one winner holds", () => {
    const one = snapshot(
      [],
      [answered(1, commit(2), { race: 1 }), answered(2, refuse("conflict"), { race: 1 })],
    )
    assert.deepEqual(oneWinnerPerRevision.check(one, []), { holds: true })
    const two = snapshot(
      [],
      [answered(1, commit(2), { race: 1 }), answered(2, commit(2), { race: 1 })],
    )
    assert.equal(oneWinnerPerRevision.check(two, []).holds, false)
  })

  test("every planted control is caught", () => {
    for (const invariant of [
      answersMatchAudit,
      oneWinnerPerRevision,
      revisionIsCommitCount,
    ]) {
      const control = invariant.control
      assert.ok(control, invariant.name)
      assert.equal(invariant.check(control.plant({}), []).holds, false, invariant.name)
    }
  })

  test("readAnswer reads each answer kind and refuses unknown ones", () => {
    assert.deepEqual(
      readAnswer({ result: { kind: "committed", revision: 4 } }),
      commit(4),
    )
    assert.deepEqual(
      readAnswer({
        result: { kind: "invited", revision: 5, invite: "ref-1", token: "tok-1" },
      }),
      { kind: "invited", revision: 5, invite: "ref-1", token: "tok-1" },
    )
    assert.throws(
      () => readAnswer({ result: { kind: "invited", revision: 5 } }),
      MalformedAnswer,
    )
    assert.deepEqual(readAnswer({ result: { kind: "unchanged" } }), { kind: "unchanged" })
    assert.deepEqual(
      readAnswer({ result: { kind: "bound", person: "p1", revision: 4 } }),
      {
        kind: "bound",
        person: "p1",
        revision: 4,
      },
    )
    assert.deepEqual(readAnswer({ error: { code: "busy", message: "try again" } }), {
      kind: "error",
      code: "busy",
      message: "try again",
    })
    assert.throws(() => readAnswer({ result: { kind: "committed" } }), MalformedAnswer)
    assert.throws(() => readAnswer({ result: { kind: "surprise" } }), MalformedAnswer)
  })
})

test("a warp or a fault waits for the authority too, when it reads the control folder", () => {
  const authority = { executable: "nessa", baseEnv: {} } as unknown as Parameters<
    typeof authoritySpec
  >[0]
  assert.equal(authoritySpec(authority, "eval").acknowledges, true)
  assert.equal(authoritySpec(authority, "stress").acknowledges, false)
})
