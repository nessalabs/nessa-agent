import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import { labelChanges, readMisses, vocabularyIn } from "./pr-misses.mjs"

const standards = readFileSync("CODING_STANDARDS.md", "utf8")
const vocabulary = vocabularyIn(standards)
const { classes, finders } = vocabulary
const body = (inside) =>
  `**Before:** a\n\n## What we missed\n\n${inside}\n\n## Rollout\n\n- **nope** (x): y`
const read = (inside, reviewed = false) => readMisses(body(inside), vocabulary, reviewed)

test("the classes and finders come from the standards tables alone", () => {
  assert.ok(classes.includes("stale") && classes.includes("other"))
  assert.ok(finders.includes("codex") && finders.includes("shipped"))
  assert.equal(new Set(classes).size, classes.length)
  assert.ok(!classes.some((name) => finders.includes(name)))
  const own = "\n### What we missed\n\n| Class | x |\n| --- | --- |\n| `a` | x |\n"
  const who = "\n| Who found it | x |\n| --- | --- |\n| `b` | x |\n"
  const elsewhere = "\n## Next\n\n| Class | x |\n| --- | --- |\n| `c` | y |\n"
  assert.deepEqual(vocabularyIn(own + who + elsewhere), {
    classes: ["a"],
    finders: ["b"],
  })
  assert.throws(() => vocabularyIn(own + elsewhere), /no "Who found it" table/)
  assert.throws(() => vocabularyIn(elsewhere), /no "Class" table/)
})

test("the examples in the standards are entries the check accepts", () => {
  const example = /```markdown\n([\s\S]*?)```/.exec(
    standards.slice(standards.indexOf("\n### What we missed\n")),
  )[1]
  assert.deepEqual(read(example), {
    labels: ["miss:stale", "miss:ui", "miss:shipped"],
    failures: [],
  })
})

test("each class is labelled once, however many lines name it", () => {
  const found = read(
    "- **stale** (codex, 9f1a51e): one\n- **stale** (ci,`9f1a51e2`): two\n  - more of two\n- **proof** (shipped): three",
  )
  assert.deepEqual(found.labels, ["miss:stale", "miss:proof", "miss:shipped"])
  assert.deepEqual(found.failures, [])
})

test("an entry that cannot be counted is refused and changes no label", () => {
  for (const [line, why] of [
    ["- **slow** (codex, 9f1a51e): a", /not a class/],
    ["- **stale** (claude, 9f1a51e): a", /not who found it/],
    ["- **stale** (codex): a", /needs the commit/],
    ["- **stale** (codex, #12): a", /needs the commit/],
    ["- **ui** (shipped, 9f1a51e): a", /needs the pull request/],
    ["- **stale** (codex, 9f1a51e):", /is not "- \*\*class/],
    ["- stale: a", /is not "- \*\*class/],
    ["1. **stale** (codex, 9f1a51e): a", /is not "- \*\*class/],
    ["**stale** (codex, 9f1a51e): a", /is not "- \*\*class/],
    ["None: the rest were rejected", /is not "- \*\*class/],
    ["* **stale** (codex, 9f1a51e): a", /is not "- \*\*class/],
  ]) {
    const found = read(`- **ui** (person, 9f1a51e): fine\n${line}`)
    assert.equal(found.labels, null, line)
    assert.equal(found.failures.length, 1, line)
    assert.match(found.failures[0], why)
  }
})

test("None holds until a review bot comments, then it needs a reason", () => {
  assert.deepEqual(read("None"), { labels: [], failures: [] })
  assert.deepEqual(read("None", true).labels, [])
  assert.match(read("None", true).failures[0], /a review bot commented/)
  assert.equal(read("None: .", true).labels, null)
  assert.deepEqual(read("None: the one comment misread the lock", true).failures, [])
})

test("a missing, empty or commented-out section is refused", () => {
  assert.match(readMisses("**Before:** a", vocabulary, false).failures[0], /no "## What/)
  assert.match(readMisses(null, vocabulary, false).failures[0], /no "## What/)
  assert.match(read("").failures[0], /needs its list/)
  assert.match(read("<!-- None -->").failures[0], /needs its list/)
  assert.match(read("Nothing much").failures[0], /is not "- \*\*class/)
})

test("only miss labels are added or removed", () => {
  assert.deepEqual(
    labelChanges(["bug", "miss:ui", "miss:stale"], ["miss:stale", "miss:proof"]),
    { add: ["miss:proof"], remove: ["miss:ui"] },
  )
  assert.deepEqual(labelChanges(["bug"], []), { add: [], remove: [] })
})
