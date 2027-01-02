import { expect, it } from "vitest"
import { offersAskAgain, skippedLine } from "./skipped-ask"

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

it("[PANELASK-010|test|when-ask-again-is-offered] is offered only on the newest turn, with nothing waiting and a gateway that answers", () => {
  for (const newest of [true, false])
    for (const waiting of [0, 1])
      for (const reachable of [true, false])
        expect(offersAskAgain({ newest, waiting, reachable })).toBe(
          newest && waiting === 0 && reachable,
        )
})
