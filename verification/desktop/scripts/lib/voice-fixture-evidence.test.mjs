import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"

import {
  checkVoiceReceipts,
  voiceAuditFiles,
  withVoiceFixtureEvidence,
} from "./voice-fixture-evidence.mjs"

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

test("browser admission publishes complete sanitizer input and retains both cleanup causes", () => {
  const marker = randomUUID()
  const moduleUrl = (name) => JSON.stringify(new URL(`./${name}.mjs`, import.meta.url))
  const body = `
import { EventEmitter } from "node:events"
import { openPage } from ${moduleUrl("browser")}
import { main } from ${moduleUrl("run")}
const { MARKER: key, VARIANT: variant } = process.env
const page = new EventEmitter()
page.goto = async () => {
  if (variant === "clip") page.emit("console", {
    type: () => "error",
    text: () => "a".repeat(290) + key + "b".repeat(30),
    location: () => null
  })
  throw new Error("navigation refusal")
}
const context = {
  addInitScript: async () => {},
  newPage: async () => page,
  close: async () => { if (variant === "cleanup") throw new Error("context teardown failed") }
}
const browser = { browserType: () => ({ name: () => "synthetic" }), newContext: async () => context }
await main({ name: "admission" }, async () => {},
  () => openPage(browser, { url: "http://127.0.0.1/" }),
  (text) => text.replaceAll(key, "[omitted]"))
`
  for (const [variant, status] of [
    ["refused", 2],
    ["cleanup", 1],
    ["clip", 1],
  ]) {
    const child = spawnSync(process.execPath, ["--input-type=module", "-e", body], {
      encoding: "utf8",
      env: { ...process.env, MARKER: marker, VARIANT: variant },
    })
    assert.ok(
      !child.stdout.includes(marker.slice(0, 9)),
      "stdout retained a key fragment",
    )
    assert.ok(
      !child.stderr.includes(marker.slice(0, 9)),
      "stderr retained a key fragment",
    )
    assert.equal(child.status, status, child.stderr)
    const { results } = JSON.parse(child.stdout)
    assert.equal(results.at(-1).cannotRun, true)
    assert.match(results.at(-1).error, /navigation refusal/)
    if (variant === "cleanup") assert.equal(results[0].error, "context teardown failed")
    if (variant === "clip") {
      assert.equal(results[0].failures[0].length, 315)
      assert.match(results[0].failures[0], /\[omitted\]/)
    }
  }
})

test("fresh audit attempts and unrelated mints do not prove this Talk completed", () => {
  const record = (kind, phase, conversationId) => ({
    kind,
    phase,
    details: { conversationId },
  })
  const save = (phase) => record("voice_key_save", phase)
  const call = (phase, id) => record("voice_call", phase, id)
  const failures = []
  checkVoiceReceipts(
    [save("requested"), call("requested", "ours"), call("minted", "other")],
    "ours",
    failures,
  )
  assert.deepEqual(failures, [
    "the voice audit has no completed key save for the step",
    "the voice audit has no minted call for the step's conversation",
  ])
  const held = []
  checkVoiceReceipts([save("saved"), call("minted", "ours")], "ours", held)
  assert.deepEqual(held, [])
})
