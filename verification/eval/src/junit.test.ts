import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { describe, test } from "node:test"
import type { ReceiptCase } from "./api.ts"
import { sampleCases } from "../fixtures/receipts/cases.ts"
import {
  caseName,
  checkRule,
  checkScenario,
  junit,
  passedOnRetry,
  SPEC_TEST_TAG,
} from "./junit.ts"

const fixture = new URL("../fixtures/receipts/junit.xml", import.meta.url)

const SPEC_TEST =
  /\[([A-Z][A-Z0-9]*-\d+)\|(test|property)(?:\|([a-z][a-z0-9]*(?:-[a-z0-9]+)*))?\]/g

function tags(text: string) {
  return [...text.matchAll(SPEC_TEST)].map((match) => [match[1], match[2], match[3]])
}

function names(xml: string) {
  return [...xml.matchAll(/<testcase [^>]*name="([^"]*)"/g)].map((match) => match[1])
}

describe("JUnit receipts", () => {
  test("the tag pattern is spec-test's", () => {
    assert.equal(SPEC_TEST_TAG.source, SPEC_TEST.source)
  })

  test("the fixture is what the writer writes for the sample cases", () => {
    assert.equal(
      readFileSync(fixture, "utf8").replaceAll("\r\n", "\n"),
      junit(sampleCases),
    )
  })

  test("each eval case carries exactly one tag spec-test reads, and legacy cases carry none", () => {
    const xml = junit(sampleCases)
    const read = names(xml).map(tags)
    assert.deepEqual(read, [
      [["EVAL-001", "test", "local-gateway-answers-health"]],
      [["TTOKEN-012", "test", "budget-refusal-shows-on-turn"]],
      [["STEER-003", "test", "steer-lands-in-running-turn"]],
      [["SWARM-001", "property", "reply-after-restart"]],
      [["SWARM-001", "property", "no-lost-message"]],
      [["SWARM-004", "property", "at-most-one-live-delivery"]],
      [],
      [],
    ])
  })

  test("not reached is skipped and a retried pass is a flaky pass, as the contract says", () => {
    const xml = junit(sampleCases)
    assert.match(xml, /<skipped message="not reached: agent\.modelClient"\/>/)
    assert.match(xml, /<flakyFailure message="passed on retry"\/>/)
    assert.match(
      xml,
      /<testsuites name="nessa-eval" tests="8" failures="2" errors="0" skipped="1"/,
    )
  })

  test("a pass that needed a retry carries a flakyFailure, which spec-test reads as passed only after a retry", () => {
    const xml = junit([{ ...sampleCases[0], result: passedOnRetry() }])
    assert.match(
      xml,
      /time="1\.250"><flakyFailure message="passed on retry"\/><\/testcase>/,
    )
    assert.match(xml, /tests="1" failures="0" errors="0" skipped="0"/)
    const plain = junit([{ ...sampleCases[0], result: { status: "passed" } }])
    assert.doesNotMatch(plain, /flakyFailure/)
  })

  test("rule and scenario checks use the same patterns as the tag", () => {
    for (const rule of ["EVAL-001", "A1-22"]) {
      assert.equal(checkRule(rule), rule)
      assert.equal([...`[${rule}|test]`.matchAll(SPEC_TEST_TAG)].length, 1)
    }
    for (const bad of ["eval-1", "EVAL-", "1A-2"]) {
      assert.throws(() => checkRule(bad), /not a rule ID/)
      assert.equal([...`[${bad}|test]`.matchAll(SPEC_TEST_TAG)].length, 0)
    }
    assert.equal(checkScenario("step-1000"), "step-1000")
    assert.throws(() => checkScenario("Step"), /not a scenario name/)
  })

  test("legacy cases sit in LEGACY suites", () => {
    const suites = [...junit(sampleCases).matchAll(/<testsuite name="([^"]*)"/g)].map(
      (match) => match[1],
    )
    assert.deepEqual(suites, ["eval.turns", "LEGACY-stress", "LEGACY-checks"])
  })

  test("negative control: a malformed rule, a bad scenario, a second tag or a tagged legacy title is refused", () => {
    const base = sampleCases[0]
    const bad = (patch: Partial<Record<string, unknown>>) =>
      ({ ...base, ...patch }) as ReceiptCase
    assert.throws(() => caseName(bad({ rule: "eval-1" })), /not a rule ID/)
    assert.throws(
      () => caseName(bad({ scenario: "Health_Check" })),
      /not a scenario name/,
    )
    assert.throws(
      () => caseName(bad({ title: "also [EVAL-002|test] here" })),
      /rule tag of its own/,
    )
    const legacy = sampleCases[6]
    assert.throws(
      () => caseName({ ...legacy, title: "[EVAL-001|test] reply" }),
      /no rule tag/,
    )
  })

  test("text is escaped so the receipt stays well-formed", () => {
    const xml = junit([
      {
        ...sampleCases[0],
        title: `a <b> & "c" \u0001`,
        result: { status: "failed", message: "x < y" },
      },
    ])
    assert.match(xml, /a &lt;b&gt; &amp; &quot;c&quot; �/)
    assert.match(xml, /<failure message="x &lt; y"><\/failure>/)
  })
})
