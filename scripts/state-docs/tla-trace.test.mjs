import assert from "node:assert/strict"
import { execFile } from "node:child_process"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { promisify } from "node:util"
import { parseTlaTraceModule, parseTlaValue } from "./tla-trace.mjs"

const execFileAsync = promisify(execFile)
const here = dirname(fileURLToPath(import.meta.url))
const script = join(here, "tla-trace.mjs")

async function runCli(args, env = {}) {
  try {
    const { stdout, stderr } = await execFileAsync(process.execPath, [script, ...args], {
      env: { ...process.env, NESSA_DOCS_ROOT: "", TLC_JAR: "", ...env },
    })
    return { code: 0, stdout, stderr }
  } catch (error) {
    return {
      code: error.code ?? 1,
      stdout: error.stdout ?? "",
      stderr: error.stderr ?? "",
    }
  }
}

test("parseTlaValue handles primitives, sets, tuples, records, functions, and nesting", () => {
  assert.equal(parseTlaValue("TRUE"), true)
  assert.equal(parseTlaValue("FALSE"), false)
  assert.equal(parseTlaValue("0"), 0)
  assert.equal(parseTlaValue("-42"), -42)
  assert.equal(parseTlaValue('"hello\\n\\"world\\""'), 'hello\n"world"')
  assert.equal(parseTlaValue("NoRoot"), "NoRoot")
  assert.deepEqual(parseTlaValue("{}"), [])
  assert.deepEqual(parseTlaValue("{p1, p2}"), ["p1", "p2"])
  assert.deepEqual(parseTlaValue("<<>>"), [])
  assert.deepEqual(parseTlaValue('<<"running", "passing">>'), ["running", "passing"])
  assert.deepEqual(parseTlaValue("[seq |-> 1, root |-> r1, ver |-> 0]"), {
    seq: 1,
    root: "r1",
    ver: 0,
  })
  assert.deepEqual(parseTlaValue('(p1 :> "closed" @@ p2 :> "opening")'), {
    p1: "closed",
    p2: "opening",
  })
  assert.deepEqual(
    parseTlaValue(
      '{[kind |-> "changes", session |-> p1], [kind |-> "decisions", session |-> p2]}',
    ),
    [
      { kind: "changes", session: "p1" },
      { kind: "decisions", session: "p2" },
    ],
  )
})

test("parseTlaValue rejects malformed input and non-primitive function keys", () => {
  assert.throws(() => parseTlaValue(""), /Unexpected end/)
  assert.throws(() => parseTlaValue('"unterminated'), /Unterminated string/)
  assert.throws(() => parseTlaValue("[a |-> 1"), /Expected punct/)
  assert.throws(() => parseTlaValue("1 2"), /Trailing tokens/)
  assert.throws(
    () => parseTlaValue("({1, 2} :> 3)"),
    /Unsupported non-primitive function key/,
  )
  assert.throws(
    () => parseTlaValue("([a |-> 1] :> 2)"),
    /Unsupported non-primitive function key/,
  )
})

test("parseTlaValue does not mutate Object.prototype on __proto__ keys", () => {
  const rec = parseTlaValue("[__proto__ |-> 1]")
  assert.equal(Object.getPrototypeOf(rec), Object.prototype)
  assert.equal(Object.hasOwn(rec, "__proto__"), true)
  assert.equal(rec["__proto__"], 1)

  const fn = parseTlaValue('("__proto__" :> 2)')
  assert.equal(Object.getPrototypeOf(fn), Object.prototype)
  assert.equal(Object.hasOwn(fn, "__proto__"), true)
  assert.equal(fn["__proto__"], 2)
})

test("parseTlaTraceModule parses multi-state and single-variable TLC simulation dumps", () => {
  const multiVar = `---------------- MODULE /tmp/trace_0_0 -----------------
STATE_1 ==
/\\ gissued = 0
/\\ gAns = {}
/\\ kept = [seq |-> 0,
  root |-> NoRoot,
  ver |-> 99]
/\\ disk = (r1 :> 0 @@ r2 :> 0)


STATE_2 ==
/\\ gissued = 1
/\\ gAns = {[seq |-> 1, root |-> r1, ver |-> 99]}
/\\ kept = [seq |-> 0, root |-> NoRoot, ver |-> 99]
/\\ disk = (r1 :> 0 @@ r2 :> 0)
=============================================================================
`
  const states = parseTlaTraceModule(multiVar)
  assert.equal(states.length, 2)
  assert.deepEqual(states[0], {
    gissued: 0,
    gAns: [],
    kept: { seq: 0, root: "NoRoot", ver: 99 },
    disk: { r1: 0, r2: 0 },
  })
  assert.deepEqual(states[1], {
    gissued: 1,
    gAns: [{ seq: 1, root: "r1", ver: 99 }],
    kept: { seq: 0, root: "NoRoot", ver: 99 },
    disk: { r1: 0, r2: 0 },
  })

  const singleVar = `---------------- MODULE /tmp/single_0_0 -----------------
STATE_1 ==
x = [a |-> 1, b |-> "ok"]


STATE_2 == x = [a |-> 2, b |-> "done"]
=============================================================================
`
  assert.deepEqual(parseTlaTraceModule(singleVar), [
    { x: { a: 1, b: "ok" } },
    { x: { a: 2, b: "done" } },
  ])
})

test("tla-trace CLI validates arguments and strict integers cleanly", async () => {
  const help = await runCli(["--help"])
  assert.equal(help.code, 0)
  assert.equal(JSON.parse(help.stdout).ok, true)

  const missing = await runCli([])
  assert.equal(missing.code, 2)
  assert.equal(JSON.parse(missing.stdout).error, "invalid-arguments")

  const trailingGarbage = await runCli([
    "--spec",
    "a.tla",
    "--config",
    "a.cfg",
    "--depth",
    "25abc",
  ])
  assert.equal(trailingGarbage.code, 2)
  assert.match(JSON.parse(trailingGarbage.stdout).message, /Invalid integer/)
})
