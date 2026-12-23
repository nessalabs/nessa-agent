import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { delimiter, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

const script = fileURLToPath(new URL("./spec-evidence.sh", import.meta.url))
const root = fileURLToPath(new URL("..", import.meta.url))

function runScript({
  version = "0.68.0",
  toolchain = true,
  crates = "nessa-apps-core",
  failing = "none",
  unproved = "none",
}) {
  const home = mkdtempSync(join(tmpdir(), "nessa-spec-evidence-"))
  try {
    const bin = join(home, "bin")
    const calls = join(home, "calls")
    const kani = join(home, ".kani/kani-0.68.0")
    mkdirSync(bin)
    mkdirSync(kani, { recursive: true })
    mkdirSync(join(home, ".cache"))
    writeFileSync(join(home, ".cache/spec-test-ref"), "ref")
    writeFileSync(calls, "")
    const target = join(home, "nightly")
    if (toolchain) mkdirSync(target)
    symlinkSync(target, join(kani, "toolchain"))
    const program = (name, body) => {
      writeFileSync(join(bin, name), `#!/usr/bin/env bash\n${body}\n`)
      chmodSync(join(bin, name), 0o755)
    }
    program("cargo-kani", "exit 0")
    const proofs = join(home, "proofs")
    writeFileSync(proofs, "")
    program(
      "spec-test",
      `echo "$4" >> "${proofs}"
[ "$4" != "crates/${failing}" ] || exit 2
status=passed
[ "$4" != "crates/${unproved}" ] || status=failed
printf '{"checks":[{"name":"proof","status":"%s","details":""}]}' "$status" > "\${!#}"`,
    )
    program(
      "cargo",
      `if [ "$*" = "kani --version" ]; then
  trap '' PIPE
  set -e
  echo "Kani Rust Verifier ${version} (cargo plugin)"
  for _ in $(seq 1 5000); do echo "CBMC 6.11.0" 2>/dev/null; done
  exit 0
fi
echo "$*" >> "${calls}"
[ "\${PWD##*/}" != "${failing}" ]`,
    )
    const ran = spawnSync("bash", [script], {
      cwd: root,
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: home,
        PATH: `${bin}${delimiter}${process.env.PATH}`,
        SPEC_TEST_REF: "ref",
        REVISION: "none",
        KANI_ONLY: "1",
        KANI_CRATES: crates,
        EVIDENCE_DIR: join(home, "evidence"),
      },
    })
    const lines = (path) => readFileSync(path, "utf8").split("\n").filter(Boolean)
    return { status: ran.status, cargo: lines(calls), proofs: lines(proofs).sort() }
  } finally {
    rmSync(home, { recursive: true, force: true })
  }
}

const install = "install --locked --force kani-verifier --version 0.68.0"
const posix = { skip: process.platform === "win32" }

function cargoCalls(options) {
  const { status, cargo } = runScript(options)
  assert.equal(status, 0)
  return cargo
}

test("a cached Kani with its toolchain is used as it is", posix, () => {
  assert.deepEqual(cargoCalls({ version: "0.68.0", toolchain: true }), [])
})

test("a cached Kani whose toolchain is gone is set up again", posix, () => {
  assert.deepEqual(cargoCalls({ version: "0.68.0", toolchain: false }), ["kani setup"])
})

test("another Kani version is replaced", posix, () => {
  assert.deepEqual(cargoCalls({ version: "0.67.0", toolchain: true }), [install])
})

const named = ["nessa-apps-core", "nessa-enterprise-core", "nessa-host-core"]

test("every crate is proved, and one failed proof fails the script", posix, () => {
  const crates = named.join(" ")
  const proofs = named.map((crate) => `crates/${crate}`)
  const passed = runScript({ crates })
  assert.equal(passed.status, 0)
  assert.deepEqual(passed.proofs, proofs)
  for (const broken of [{ failing: named[1] }, { unproved: named[1] }]) {
    const failed = runScript({ crates, ...broken })
    assert.notEqual(failed.status, 0)
    assert.deepEqual(failed.proofs, proofs)
  }
})

test("a crate whose proofs name no rule is proved without a receipt", posix, () => {
  const crates = "nessa-auth-core"
  const passed = runScript({ crates })
  assert.equal(passed.status, 0)
  assert.deepEqual(passed.proofs, [])
  assert.deepEqual(passed.cargo, ["kani --output-format terse"])
  assert.notEqual(runScript({ crates, failing: crates }).status, 0)
})
