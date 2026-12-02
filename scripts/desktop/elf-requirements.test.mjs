import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import { elfBytes } from "./elf-fixture.mjs"
import {
  compareVersions,
  elfRequirements,
  isElf,
  newestRequired,
} from "./elf-requirements.mjs"

function scratch(t) {
  const directory = mkdtempSync(join(tmpdir(), "nessa-elf-"))
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  return directory
}

test("reads needed libraries and symbol versions the loader would ask for", (t) => {
  const file = join(scratch(t), "nessa")
  writeFileSync(
    file,
    elfBytes({
      needed: ["libc.so.6", "libgcc_s.so.1"],
      versions: {
        "libgcc_s.so.1": ["GCC_3.0"],
        "libc.so.6": ["GLIBC_2.28", "GLIBC_2.2.5", "GLIBC_2.17"],
      },
    }),
  )
  assert.equal(isElf(file), true)
  const found = elfRequirements(file)
  assert.equal(found.machine, "x86_64")
  assert.deepEqual(found.needed, ["libc.so.6", "libgcc_s.so.1"])
  assert.deepEqual(found.versions["libc.so.6"], [
    "GLIBC_2.2.5",
    "GLIBC_2.17",
    "GLIBC_2.28",
  ])
  assert.equal(newestRequired([found], "GLIBC"), "2.28")
  assert.equal(newestRequired([found], "GLIBCXX"), undefined)
})

test("a library named like an Object property gets its own entry", (t) => {
  const file = join(scratch(t), "odd")
  writeFileSync(file, elfBytes({ versions: { constructor: ["GLIBC_2.17"] } }))
  assert.deepEqual(elfRequirements(file).versions.constructor, ["GLIBC_2.17"])
})

test("a static executable needs nothing, and says so", (t) => {
  const file = join(scratch(t), "static")
  writeFileSync(file, elfBytes())
  assert.deepEqual(elfRequirements(file), { machine: "x86_64", needed: [], versions: {} })
})

test("names the machine so a bundle for another architecture is caught", (t) => {
  const file = join(scratch(t), "arm")
  writeFileSync(file, elfBytes({ machine: "aarch64" }))
  assert.equal(elfRequirements(file).machine, "aarch64")
})

test("refuses a file it cannot read requirements from instead of reporting none", (t) => {
  const directory = scratch(t)
  const stripped = elfBytes({ needed: ["libc.so.6"] })
  stripped.writeUInt16LE(0, 0x3c)
  writeFileSync(join(directory, "stripped"), stripped)
  assert.throws(() => elfRequirements(join(directory, "stripped")), /no section headers/)
  writeFileSync(join(directory, "short"), stripped.subarray(0, 40))
  assert.throws(() => elfRequirements(join(directory, "short")), /ends at/)
  writeFileSync(join(directory, "script"), "#!/bin/sh\n")
  assert.equal(isElf(join(directory, "script")), false)
})

test("agrees with readelf on the executables of this machine", (t) => {
  if (process.platform !== "linux")
    return t.skip("this machine's executables are not ELF")
  const readelf = spawnSync("readelf", ["--version"])
  if (readelf.error) return t.skip("readelf is not installed")
  for (const file of [process.execPath, "/bin/sh"]) {
    const output = spawnSync("readelf", ["-V", "-d", "-W", file], {
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
    }).stdout
    const needed = [...output.matchAll(/\(NEEDED\)\s+Shared library: \[(.+)\]/g)].map(
      (match) => match[1],
    )
    const glibc = [...output.matchAll(/Name: GLIBC_([\d.]+)/g)]
      .map((match) => match[1])
      .sort(compareVersions)
      .at(-1)
    const found = elfRequirements(file)
    assert.deepEqual(found.needed, needed, file)
    assert.equal(newestRequired([found], "GLIBC"), glibc, file)
  }
})

test("orders dotted versions numerically", () => {
  assert.ok(compareVersions("2.28", "2.3") > 0)
  assert.ok(compareVersions("2.2.5", "2.17") < 0)
  assert.equal(compareVersions("2.28", "2.28.0"), 0)
  assert.throws(() => compareVersions("2.x", "2.28"), /not a dotted version/)
})
