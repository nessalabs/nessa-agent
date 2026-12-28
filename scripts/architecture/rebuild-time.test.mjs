import assert from "node:assert/strict"
import test from "node:test"
import { editedFile, timeRebuild } from "./rebuild-time.mjs"

function world({ failAt } = {}) {
  let text = "pub fn kept() {}\n"
  let clock = 0
  const runs = []
  return {
    runs,
    text: () => text,
    ports: {
      read: () => text,
      write: (next) => {
        text = next
      },
      now: () => clock,
      cargo: async (args) => {
        runs.push([args[0], text.includes("REBUILD_TIME_EDIT")])
        clock += args[0] === "check" ? 2000 : 5000
        if (runs.length === failAt) throw new Error("cargo failed")
      },
    },
  }
}

test("[REBUILD-005] only the compiles after the edit are timed, and the edit is taken back", async () => {
  const { ports, runs, text } = world()
  assert.deepEqual(await timeRebuild(ports), { check: 2, build: 5 })
  assert.deepEqual(runs, [
    ["check", false],
    ["build", false],
    ["check", true],
    ["build", true],
  ])
  assert.equal(text(), "pub fn kept() {}\n")
})

test("[REBUILD-005] the edit is taken back when a compile fails", async () => {
  for (const failAt of [1, 2, 3, 4]) {
    const { ports, text } = world({ failAt })
    await assert.rejects(timeRebuild(ports), /cargo failed/)
    assert.equal(text(), "pub fn kept() {}\n")
  }
})

test("[REBUILD-005] work saved in the file while it compiles is kept", async () => {
  const { ports, text } = world()
  const cargo = async (args) => {
    await ports.cargo(args)
    if (ports.read().includes("REBUILD_TIME_EDIT") && args[0] === "check")
      ports.write(`// mine\n${ports.read()}fn also_mine() {}\n`)
  }
  await timeRebuild({ ...ports, cargo })
  assert.equal(text(), "// mine\npub fn kept() {}\nfn also_mine() {}\n")
})

test("[REBUILD-005] an edit that cannot be taken back is reported", async () => {
  for (const [failAt, told] of [
    [undefined, /^Error: the file changed.*take REBUILD_TIME_EDIT out/],
    [4, /^Error: cargo failed\n.*take REBUILD_TIME_EDIT out/],
  ]) {
    const { ports } = world({ failAt })
    const cargo = async (args) => {
      ports.write(ports.read().replaceAll("\n", "\r\n"))
      await ports.cargo(args)
    }
    await assert.rejects(timeRebuild({ ...ports, cargo }), told)
  }
})

test("[REBUILD-005] a crate is edited in its root file, and an unknown one is refused", () => {
  const here = (path) => ["crates/a/src/lib.rs", "crates/b/src/main.rs"].includes(path)
  assert.equal(editedFile("a", here), "crates/a/src/lib.rs")
  assert.equal(editedFile("b", here), "crates/b/src/main.rs")
  assert.equal(editedFile("crates/a/src/lib.rs", here), "crates/a/src/lib.rs")
  assert.throws(() => editedFile("c", here), /no such crate or file here: c/)
})
