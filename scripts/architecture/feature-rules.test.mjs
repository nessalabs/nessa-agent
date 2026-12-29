import assert from "node:assert/strict"
import { test } from "node:test"
import { featureRuleFailures } from "./feature-rules.mjs"

const failuresOf = (...texts) =>
  featureRuleFailures(texts.map((text, index) => [`${index}.md`, text]))

test("scenarios and model rules may follow a rule in either order", () => {
  const text = [
    "- **ONE-001** [model]: It holds.",
    "  Model rules: one#Holds",
    "  Required scenarios: it-holds",
    "  Proof: `proof_one_001`",
    "- **ONE-002**: It holds again.",
    "",
    "  Required scenarios: again",
  ].join("\n")
  assert.deepEqual(failuresOf(text), [])
  assert.deepEqual(failuresOf(text.replaceAll("\n", "\r\n")), [])
})

test("a rule that runs over two lines loses its scenarios", () => {
  const [failure, ...rest] = failuresOf(
    "- **ONE-001**: It holds\n  always.\n  Required scenarios: always",
  )
  assert.match(failure, /^0\.md:3: "Required scenarios:" must follow its rule/)
  assert.deepEqual(rest, [])
})

test("scenarios after a proof, twice, or with no rule are refused", () => {
  for (const text of [
    "- **ONE-001**: It holds.\n  Proof: `p`\n  Required scenarios: a",
    "- **ONE-001**: It holds.\n  Required scenarios: a\n  Required scenarios: b",
    "Required scenarios: a",
  ])
    assert.equal(failuresOf(text).length, 1, text)
})

test("two files cannot give one rule number twice", () => {
  for (const text of ["- **ONE-001**: This.", "- **ONE-001**: "])
    assert.deepEqual(failuresOf(text, "- **ONE-001**: That."), [
      "1.md:1: 0.md:1 already has ONE-001",
    ])
})

test("names that are repeated, empty or badly written are refused", () => {
  for (const line of [
    "Required scenarios: Not Kebab",
    "Required scenarios: a, a",
    "Required scenarios:",
    "Model rules: holds",
  ])
    assert.match(
      failuresOf(`- **ONE-001**: It holds.\n  ${line}`)[0],
      /well-formed/,
      line,
    )
})

test("an example in a fence is no rule", () => {
  const text = "Required scenarios: a"
  assert.deepEqual(failuresOf(`\`\`\`\`\n\`\`\`js\n\`\`\`\n${text}\n\`\`\`\``), [])
  assert.deepEqual(failuresOf("```\nRequired scenarios: a\n```"), [])
})
