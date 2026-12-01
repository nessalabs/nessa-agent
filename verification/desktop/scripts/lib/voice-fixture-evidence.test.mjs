import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"

import { voiceAuditFiles, withVoiceFixtureEvidence } from "./voice-fixture-evidence.mjs"

const key = "disposable-voice-fixture-sentinel"

test("actual stress output retains evidence, refusal, and cleanup without publishing the key", (t) => {
  const marker = randomUUID()
  const directory = mkdtempSync(join(tmpdir(), "nessa-voice-report-"))
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  const moduleUrl = (name) => JSON.stringify(new URL(`./${name}.mjs`, import.meta.url))
  const body = `
import assert from "node:assert/strict"
import { CannotRun } from ${moduleUrl("cli")}
import { attachLines, reportDetached, watchLines } from ${moduleUrl("page-lines")}
import { main } from ${moduleUrl("run")}
import { writeView } from ${moduleUrl("scripted-evidence")}
import { reportStressStep } from ${moduleUrl("stress-step-evidence")}
import { withVoiceFixtureEvidence } from ${moduleUrl("voice-fixture-evidence")}

const { MARKER: key, VARIANT: variant, EVIDENCE: directory } = process.env
process.argv.splice(1, 0, "voice-evidence-fixture")
const active = variant === "mixed" || variant === "publish"
const lines = watchLines()
const page = { close: async () => {
  if (variant === "cleanup") throw new Error("closing failed " + key)
} }
await main({ name: "voice evidence control" }, async ({ rep }) => {
  if (variant === "publish") {
    attachLines(page, {}, lines, () => lines.keep("pageerror: late " + key, false))
    reportDetached({}, ["pageerror: detached " + key], [])
    lines.keep("pageerror: merged " + key, false)
    lines.keep("requestfailed: expected " + key, true)
    assert.ok(lines.errors[0].endsWith(key), "renderer classification lost the raw line")
    rep.add({ name: "direct report" })
    writeView(directory, "view.json", { text: "file witness " + key })
  }
  await reportStressStep(rep, { name: "voice" }, { kind: "voice" }, (failures) =>
    withVoiceFixtureEvidence(
      async () => { throw new CannotRun("reset refused " + key) },
      {
        key,
        failures,
        readLog: () => [() => active ? "gateway " + key : "healthy"],
        readAudit: () => [() => {
          if (active) throw new Error("audit unavailable " + key)
          return "healthy"
        }, () => active ? "audit " + key : "healthy"],
      },
    ),
  )
}, async () => page, (text) => text.replaceAll(key, "[omitted]"))
`
  for (const [variant, status] of [
    ["setup", 2],
    ["mixed", 1],
    ["cleanup", 1],
    ["publish", 1],
  ]) {
    const out = join(directory, "result.json")
    const args = variant === "publish" ? ["--", "--out", out] : []
    const child = spawnSync(
      process.execPath,
      ["--input-type=module", "-e", body, ...args],
      {
        encoding: "utf8",
        env: { ...process.env, MARKER: marker, VARIANT: variant, EVIDENCE: directory },
      },
    )
    assert.ok(!child.stderr.includes(marker), "stderr retained the marker")
    assert.ok(!child.stdout.includes(marker), "stdout retained the marker")
    assert.equal(child.status, status, child.stderr)
    const json = variant === "publish" ? readFileSync(out, "utf8") : child.stdout
    assert.ok(!json.includes(marker), "the report retained the marker")
    const { results } = JSON.parse(json)
    const voice = results.find((entry) => entry.name === "voice")
    assert.equal(voice.cannotRun, true)
    assert.equal(voice.error, "could not run: reset refused [omitted]")
    assert.match(child.stderr, /reset refused \[omitted\]/)
    if (variant === "setup" || variant === "cleanup") {
      assert.deepEqual(voice.failures, [])
      if (variant === "cleanup") {
        assert.match(child.stderr, /closing failed \[omitted\]/)
        assert.equal(results.at(-1).error, "closing failed [omitted]")
      }
      continue
    }
    assert.deepEqual(voice.failures, [
      "the gateway logged the voice key",
      "could not inspect the voice audit for the fake voice key",
      "a voice audit record holds the key",
    ])
    if (variant === "mixed") {
      assert.equal(results.length, 1)
      continue
    }
    assert.deepEqual(
      results
        .filter((entry) => entry.name === "console")
        .flatMap((entry) => entry.failures),
      ["pageerror: detached [omitted]", "pageerror: late [omitted]"],
    )
    const direct = results.find((entry) => entry.name === "direct report")
    assert.deepEqual(direct.failures, ["pageerror: merged [omitted]"])
    assert.deepEqual(direct.harmless, ["requestfailed: expected [omitted]"])
    assert.match(child.stderr, /pageerror: merged \[omitted\]/)
    const view = readFileSync(join(directory, "view.json"), "utf8")
    assert.ok(!view.includes(marker), "the view retained the marker")
    assert.equal(JSON.parse(view).text, "file witness [omitted]")
    assert.equal(child.stdout, "")
  }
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
