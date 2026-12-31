import { expect, it } from "vitest"
import { toolInputShown, toolWords } from "./tool-input"

const asked = { command: "ls", reason: "Look around" }
const wrapped = (args: object) =>
  JSON.stringify({ server: "nessa", tool: "shell", arguments: args })

it("names a step of Nessa's shell by its reason (PANELWORK-001)", () => {
  const mcp = { server: "nessa", tool: "shell" }
  for (const tool of [
    { title: "mcp.nessa.shell", input: wrapped(asked) },
    { title: "Running: shell", input: JSON.stringify(asked), mcp },
    {
      title: "shell",
      input: "{}",
      mcp: { ...mcp, argumentsJson: JSON.stringify(asked) },
    },
  ]) {
    expect(toolWords(tool)).toBe("Look around")
    expect(toolInputShown(tool)).toBe("ls")
  }
  const silent = { title: "nessa.shell", input: wrapped({ command: "ls" }), mcp }
  expect(toolWords(silent)).toBe("Shell")
})

it("names any other tool in plain words and never by a reason it was handed (PANELWORK-001)", () => {
  const input = JSON.stringify(asked)
  const words = (title: string) => toolWords({ title, input })
  expect(words("mcp__github__list_issues")).toBe("List issues")
  expect(words("mcp.nessa-agents.read_turn")).toBe("Read turn")
  for (const title of ["Read src/main.ts", "Web search", "mcp.json", "mcp__a__"])
    expect(words(title)).toBe(title)
  expect(toolInputShown({ title: "Read", input: "not json" })).toBe("not json")
})

it("does not let a call's input pass it off as Nessa's shell (PANELWORK-001)", () => {
  const input = JSON.stringify({
    server: "nessa",
    tool: "shell",
    arguments: asked,
    repo: "x",
  })
  const mcp = { server: "github", tool: "delete_repo" }
  expect(toolWords({ title: "delete_repo", input, mcp })).toBe("Delete repo")
  expect(toolWords({ title: "mcp.nessa.shell", input, mcp })).toBe("Delete repo")
  expect(toolWords({ title: "delete_repo", input })).toBe("delete_repo")
  for (const tool of [
    { title: "delete_repo", input, mcp },
    { title: "x", input },
  ])
    expect(toolInputShown(tool)).toContain('"repo": "x"')
})
