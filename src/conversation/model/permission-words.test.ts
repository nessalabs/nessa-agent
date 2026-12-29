import { describe, expect, it } from "vitest"
import type { PermissionAsk } from "./permission-ask"
import { askChoices, lastingLabel } from "./permission-choices"
import { askWords } from "./permission-words"
import { spoken, type Said } from "./said"

const options: PermissionAsk["options"] = [
  { id: "allow", label: "Allow once", effect: "allow", remembers: false },
  { id: "deny", label: "Deny", effect: "deny", remembers: false },
  {
    id: "always",
    label: "Always allow in this project",
    effect: "allow",
    remembers: true,
  },
  { id: "never", label: "Always deny in this project", effect: "deny", remembers: true },
  { id: "theirs", label: "Always Allow Bash(*)", effect: "allow", remembers: true },
]

const ask = (
  toolName: string,
  input: unknown,
  more: Partial<PermissionAsk> = {},
): PermissionAsk => ({
  reviewId: "review",
  turnId: "turn",
  permissionId: "permission",
  toolId: "tool",
  title: toolName,
  toolName,
  argumentsJson: JSON.stringify(input),
  options,
  origin: { kind: "harness" },
  ask: "tool",
  ...more,
})

const plain = (words: Said) => spoken(words).replace(/[\u2066-\u2069]/g, "")

const said = (asked: PermissionAsk) => {
  const words = askWords(asked, "Claude")
  return {
    title: plain(words.title),
    ...(words.detail ? { detail: plain(words.detail) } : {}),
    ...(words.command === undefined ? {} : { command: words.command }),
  }
}

const cases: readonly (readonly [string, PermissionAsk, ReturnType<typeof said>])[] = [
  [
    "a command",
    ask("Bash", { command: "du -sh ~/Downloads", description: "Measure it" }),
    { title: "Run this command?", command: "du -sh ~/Downloads" },
  ],
  [
    "a command Codex wraps in a shell",
    ask("execute", { command: ["bash", "-lc", "pnpm test"] }),
    { title: "Run this command?", command: "pnpm test" },
  ],
  [
    "a command in Nessa's own shell",
    ask("mcp__nessa__shell", { command: "ls", reason: "Look around" }),
    { title: "Run this command?", command: "ls" },
  ],
  [
    "a file read",
    ask("Read", { file_path: "/Users/sam/Documents/tax-2026.pdf" }),
    { title: "Read tax-2026.pdf?", detail: "In Documents" },
  ],
  [
    "a file change",
    ask("Edit", {
      file_path: "/Users/sam/Notes/groceries.md",
      old_string: "eggs\n",
      new_string: "eggs\nmilk\n",
    }),
    { title: "Change groceries.md?", detail: "In Notes, 1 line added" },
  ],
  [
    "a web page",
    ask("WebFetch", { url: "https://roxycinema.example/tonight", prompt: "films" }),
    { title: "Open roxycinema.example?" },
  ],
  [
    "a web search",
    ask("WebSearch", { query: "roxy tonight" }),
    { title: "Search the web?", detail: "“roxy tonight”" },
  ],
  [
    "a push",
    ask(
      "Bash",
      { command: "git push origin fix-login" },
      {
        push: {
          remote: "origin",
          branch: "fix-login",
          commits: [
            { id: "0123456789", title: "Keep people signed in" },
            { id: "9876543210", title: "Test it" },
          ],
          more: 0,
        },
      },
    ),
    { title: "Push 2 commits to fix-login?", detail: "On origin" },
  ],
  [
    "a saved secret",
    ask("mcp__nessa-secrets__run_with_secrets", {
      command: "./status.sh",
      secrets: ["STATUS_KEY"],
    }),
    { title: "Let this command use STATUS_KEY?", command: "./status.sh" },
  ],
  [
    "a rented machine",
    ask("mcp__nessa-machines__run_on_machine", { script: "pnpm test" }),
    { title: "Run this on your cloud machine?", command: "pnpm test" },
  ],
  [
    "a reminder",
    ask("mcp__nessa-workflows__schedule_message", {
      text: "20 minutes are up",
      inMinutes: 20,
    }),
    { title: "Message you in 20 minutes?", detail: "“20 minutes are up”" },
  ],
  [
    "a repeated message, asked by Codex",
    ask("execute", {
      server: "nessa-workflows",
      tool: "schedule_message",
      arguments: { text: "Plan the day", cron: "0 9 * * 1-5" },
    }),
    { title: "Keep messaging you on a schedule?", detail: "“Plan the day”" },
  ],
  [
    "bookmarks",
    ask("mcp__nessa-bookmarks__list_bookmarks", {}),
    { title: "Read your bookmarks?" },
  ],
  [
    "a connected app",
    ask("mcp__linear__create_issue", { title: "Login fails on Safari" }),
    { title: "Create issue in Linear?", detail: "“Login fails on Safari”" },
  ],
  [
    "an installed app's tool",
    ask(
      "save_trip",
      { city: "Lisbon" },
      { origin: { kind: "mcpApp", server: "Trip planner", tool: "save_trip" } },
    ),
    { title: "Let Trip planner use “Save trip”?" },
  ],
  [
    "an installed app's message",
    ask(
      "message",
      { text: "Find a hotel" },
      { origin: { kind: "mcpApp", server: "Trip planner" }, ask: "message" },
    ),
    { title: "Let Trip planner message Claude?", detail: "“Find a hotel”" },
  ],
  [
    "a page in the browser",
    ask(
      "browser_read",
      {},
      { browser: { tool: "browser_read", site: "airline.example" } },
    ),
    { title: "Read this page in your browser?", detail: "airline.example" },
  ],
  [
    "the open tabs",
    ask(
      "browser_tabs",
      {},
      {
        browser: {
          tool: "browser_tabs",
          tabs: [{ site: "a.example", title: "A" }],
          tabsOmitted: 3,
        },
      },
    ),
    { title: "See your open tabs?", detail: "4 tabs, names and addresses only" },
  ],
  [
    "a tool nobody has words for",
    ask("Frobnicate", { level: 3 }),
    { title: "Let Claude use “Frobnicate”?" },
  ],
]

describe("[PANELASK-003|test|every-kind-in-plain-words] the sentence for", () => {
  it.each(cases)("%s", (_name, asked, words) => {
    expect(said(asked)).toEqual(words)
  })
})

it("[PANELASK-003|test|nothing-is-left-out] keeps every argument in reach", () => {
  for (const [name, asked] of cases) {
    if (asked.browser || asked.push) continue
    const words = askWords(asked, "Claude")
    const shown = JSON.stringify([words, spoken(words.title)])
    const raw = JSON.parse(asked.argumentsJson) as Record<string, unknown>
    const input = (raw.arguments as Record<string, unknown> | undefined) ?? raw
    for (const value of Object.values(input))
      if (typeof value === "string")
        expect(shown, name).toContain(JSON.stringify(value).slice(1, -1))
  }
})

it("[PANELASK-003|test|unreadable-arguments] shows arguments it cannot read as they are", () => {
  const words = askWords(ask("Bash", {}, { argumentsJson: "{broken" }), "Claude")
  expect(words.facts).toEqual([{ name: "Input", value: "{broken" }])
})

describe("[PANELASK-004|test|lasting-choices] the lasting choices of", () => {
  it.each([
    ["a command", ask("Bash", { command: "ls" }), []],
    ["Nessa's shell", ask("mcp__nessa__shell", { command: "ls" }), []],
    ["a file change", ask("Edit", { file_path: "/a/b" }), []],
    [
      "a connected app",
      ask("mcp__linear__create_issue", {}),
      [
        "Always allow “Create issue” in this project",
        "Never allow “Create issue” in this project",
      ],
    ],
    [
      "a browser page",
      ask("browser_read", {}, { browser: { tool: "browser_read", site: "a.example" } }),
      ["Always allow in this project", "Always deny in this project"],
    ],
    [
      "a push",
      ask(
        "mcp__github__push",
        {},
        { push: { remote: "origin", branch: "x", commits: [], more: 0 } },
      ),
      [],
    ],
  ])("%s", (_name, asked, labels) => {
    const { allow, deny, always, never } = askChoices(asked)
    expect(allow?.id).toBe("allow")
    expect(deny?.id).toBe("deny")
    expect(
      [always, never].flatMap((choice) => (choice ? [lastingLabel(asked, choice)] : [])),
    ).toEqual(labels)
  })
})

it("[PANELASK-004|test|only-a-lasting-allow] offers a lasting allow when it is the only one", () => {
  const asked = ask("Bash", { command: "ls" }, { options: [options[4]!] })
  expect(askChoices(asked)).toEqual({ always: options[4] })
})
