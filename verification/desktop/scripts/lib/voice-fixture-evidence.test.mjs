import assert from "node:assert/strict"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"

import { reportStressStep } from "./stress-step-evidence.mjs"
import { voiceAuditFiles, withVoiceFixtureEvidence } from "./voice-fixture-evidence.mjs"

const key = "disposable-voice-fixture-sentinel"

test("reports both leaks emitted by a refused reset without replacing the refusal", async () => {
  const log = []
  const audit = []
  const step = { kind: "voice" }
  const report = await reportStressStep(
    { add: (entry) => entry },
    { name: "voice" },
    step,
    (failures) =>
      withVoiceFixtureEvidence(
        async () => {
          log.push(`refused reset ${key}`)
          audit.push(JSON.stringify({ kind: "fixture_forget_refused", key }))
          throw new Error(`fixture reset refused: ${key}`)
        },
        {
          key,
          failures,
          readLog: () => log.map((text) => () => text),
          readAudit: () => audit.map((text) => () => text),
        },
      ),
    { redact: (text) => text.replaceAll(key, "[fake key omitted]") },
  )
  assert.equal(report.error, "fixture reset refused: [fake key omitted]")
  assert.deepEqual(report.failures, [
    "the gateway logged the voice key",
    "a voice audit record holds the key",
  ])
  assert(!JSON.stringify(report).includes(key))
})

test("records an unreadable source without skipping the other source or a prior failure", async () => {
  const failures = ["Talk did not ask for the key"]
  await withVoiceFixtureEvidence(() => undefined, {
    key,
    failures,
    readLog: () => {
      throw new Error("unreadable")
    },
    readAudit: () => [
      () => {
        throw new Error("unreadable")
      },
      () => key,
    ],
  })
  assert.deepEqual(failures, [
    "Talk did not ask for the key",
    "could not inspect the gateway log for the fake voice key",
    "could not inspect the voice audit for the fake voice key",
    "a voice audit record holds the key",
  ])
})

test("observes clean success and clean no-op without changing their outcomes", async () => {
  const failures = []
  let reads = 0
  const read = () => {
    reads += 1
    return [() => "no fake key"]
  }
  const evidence = { key, failures, readLog: read, readAudit: read }
  assert.equal(await withVoiceFixtureEvidence(() => "removed", evidence), "removed")
  assert.equal(await withVoiceFixtureEvidence(() => undefined, evidence), undefined)
  assert.equal(reads, 4)
  assert.deepEqual(failures, [])
})

test("only a missing audit directory counts as empty", () => {
  const directory = mkdtempSync(join(tmpdir(), "nessa-voice-audit-"))
  try {
    assert.deepEqual(voiceAuditFiles(directory, "fixture"), [])
    writeFileSync(join(directory, "ci"), "")
    assert.throws(() => voiceAuditFiles(directory, "fixture"), { code: "ENOTDIR" })
  } finally {
    rmSync(directory, { recursive: true, force: true })
  }
})
