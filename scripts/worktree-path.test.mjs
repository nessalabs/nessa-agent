import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import test from "node:test"

const script = new URL("worktree.sh", import.meta.url).pathname
const root = new URL("..", import.meta.url).pathname

const pathFor = (name) =>
  execFileSync("bash", [script, "path", "--derived", name], {
    cwd: root,
    encoding: "utf8",
  }).trim()

const names = [
  "a/b",
  "a-b",
  "a_b",
  "a/b/c",
  "a-b-c",
  "a/b-c",
  "a-b/c",
  "claude/ci-performance-improvements-1fbc3c",
  "claude-ci-performance-improvements-1fbc3c",
  "fix/thing",
  "fix-thing",
  "release/1/2",
  "release-1-2",
]

test("no two names the script accepts reach one directory", () => {
  const seen = new Map()
  for (const name of names) {
    const path = pathFor(name)
    const clash = seen.get(path)
    assert.equal(
      clash,
      undefined,
      `'${name}' and '${clash}' both map to ${path}\n` +
        "  a worktree for one would be handed to the other to commit to.",
    )
    seen.set(path, name)
  }
  assert.equal(seen.size, names.length)
})

test("the reported collision stays fixed", () => {
  assert.notEqual(pathFor("sel/collide"), pathFor("sel-collide"))
})

test("the name alphabet still excludes the character that stands for a slash", () => {
  const source = readFileSync(script, "utf8")
  const alphabet = source.match(/\[\[ "\$1" =~ \^\[([^\]]+)\]\+\$ \]\]/)
  assert.ok(alphabet, "could not find the check_name pattern to read")
  assert.ok(
    !alphabet[1].includes("."),
    "check_name now accepts a dot, so a dot no longer only means a slash:\n" +
      "  pick a separator outside the alphabet, or worktree_path is lossy again.",
  )
})

test("a name the alphabet rejects is refused rather than placed somewhere odd", () => {
  assert.throws(() => pathFor("has space"), /invalid name/)
  assert.throws(() => pathFor("has.dot"), /invalid name/)
})

const accepts = (name) => {
  const result = spawnSync("bash", [script, "check-hook-name", name], { cwd: root })
  return result.status === 0
}

test("the slug rule accepts the names Claude Code actually makes", () => {
  for (const name of [
    "v1.2",
    "release/1.0",
    "bright-running-fox",
    "issue-74-agent-startup",
    "a_b",
    "a/b/c",
  ])
    assert.equal(accepts(name), true, `${name} should be a usable worktree name`)
})

test("a name is not expanded as a glob while it is being checked", () => {
  for (const name of ["*", "?", "scripts/*", "[R]EADME.md"])
    assert.equal(
      accepts(name),
      false,
      `${name} was accepted — the rule is matching directory contents, not the name`,
    )
})

test("nothing accepted can climb out of the worktree directory", () => {
  for (const name of ["../escape", "a/../b", "/a", "a//b", "a/", "-rf", ""])
    assert.equal(accepts(name), false, `${name} should not be a usable worktree name`)
})
