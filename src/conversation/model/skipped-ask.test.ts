import { expect, it } from "vitest"
import { askAgainWords, offersAskAgain, skippedLine } from "./skipped-ask"

const plain = (words: string) => words.replace(/[\u2068\u2069]/g, "")
const call = (toolName: string, argumentsJson: string) => ({
  skipped: { toolId: "call", toolName },
  argumentsJson,
})

it("[PANELASK-010|test|says-what-was-missed] names a command, a connected app's tool and a call whose arguments are gone", () => {
  const said = (toolName: string, argumentsJson: string) =>
    plain(skippedLine(call(toolName, argumentsJson), "Claude"))
  expect(said("Bash", '{"command":"git push\\n  --all"}')).toBe(
    "Not answered: git push --all",
  )
  expect(said("mcp__notes__create_note", '{"title":"Groceries"}')).toBe(
    "Not answered: Create note in Notes? “Groceries”",
  )
  expect(said("mcp__notes__create_note", "")).toBe("Not answered: Create note in Notes?")
  expect(said("Bash", JSON.stringify({ command: "x".repeat(5000) })).length).toBe(
    "Not answered: ".length + 300,
  )
})

it("[PANELASK-010|test|says-what-was-missed] sends every missed question once, in plain words", () => {
  const note = call("mcp__notes__create_note", "{}")
  const push = call("Bash", '{"command":"git push"}')
  expect(askAgainWords([note], "Claude")).toBe(
    "I missed this question: Create note in Notes?\nPlease ask me again.",
  )
  expect(askAgainWords([push, push], "Claude")).toBe(
    "I missed this question: Run this command? git push\nPlease ask me again.",
  )
  expect(askAgainWords([push, note], "Claude")).toBe(
    "I missed these questions:\n- Run this command? git push\n- Create note in Notes?\nPlease ask me again.",
  )
})

it("[PANELASK-010|test|says-what-was-missed] leaves a script, a link and anything long out of the words, and counts what then reads the same", () => {
  const bash = (command: string) => call("Bash", JSON.stringify({ command }))
  const script = bash(
    "python3 - <<'PY'\nimport urllib.request\nfor u in ['https://example.com/a']: print(u)\nPY",
  )
  const plainAsk = "I missed this question: Run this command?\nPlease ask me again."
  for (const missed of [
    script,
    bash("ls\npwd"),
    bash("ls\rpwd"),
    bash("curl https://example.com"),
    bash("curl www.example.com/a"),
    bash("x".repeat(81)),
  ])
    expect(askAgainWords([missed, missed], "Claude")).toBe(plainAsk)
  expect(askAgainWords([bash("x".repeat(80))], "Claude")).toContain("x".repeat(80))
  const read = call("Read", JSON.stringify({ file_path: `/a/${"b".repeat(5000)}` }))
  expect(askAgainWords([read], "Claude").length).toBeLessThan(400)
  expect(askAgainWords([script, bash("ls\npwd"), script], "Claude")).toBe(
    "I missed this question: Run this command? (2 different ones)\nPlease ask me again.",
  )
  expect(askAgainWords([script, bash("git push")], "Claude")).toBe(
    "I missed these questions:\n- Run this command?\n- Run this command? git push\nPlease ask me again.",
  )
})

it("[PANELASK-010|test|when-ask-again-is-offered] is offered only on the newest turn, with nothing waiting and a gateway that answers", () => {
  for (const newest of [true, false])
    for (const waiting of [0, 1])
      for (const reachable of [true, false])
        expect(offersAskAgain({ newest, waiting, reachable })).toBe(
          newest && waiting === 0 && reachable,
        )
})
