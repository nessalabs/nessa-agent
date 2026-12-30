import { describe, expect, it } from "vitest"
import type { PermissionAsk } from "./permission-ask"
import {
  allowedTogether,
  askChoices,
  lastingLabel,
  offeredChoices,
} from "./permission-choices"
import { askWords } from "./permission-words"
import { spoken, type Said } from "./said"

const options: PermissionAsk["options"] = [
  { id: "allow", label: "Allow once", effect: "allow", remembers: false },
  { id: "deny", label: "Deny", effect: "deny", remembers: false },
  {
    id: "nessa.remember.allow",
    label: "Always allow this command",
    effect: "allow",
    remembers: true,
  },
  {
    id: "nessa.remember.deny",
    label: "Never allow this command",
    effect: "deny",
    remembers: true,
  },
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
          forced: false,
        },
      },
    ),
    {
      title: "Push 2 commits to fix-login?",
      detail: "On origin",
      command: "git push origin fix-login",
    },
  ],
  [
    "a push that can replace what is there",
    ask(
      "Bash",
      { command: "git push --force origin main", dangerouslyDisableSandbox: true },
      { push: { remote: "origin", branch: "main", commits: [], more: 0, forced: true } },
    ),
    {
      title: "Force push to main?",
      detail: "On origin, and it can replace what is there",
      command: "git push --force origin main",
    },
  ],
  [
    "a command given as separate words",
    ask("execute", { command: ["rm", "-rf", "my notes"] }),
    { title: "Run this command?", command: "rm -rf 'my notes'" },
  ],
  [
    "a push given as argv",
    ask(
      "shell",
      { argv: ["git", "push", "origin", "main"] },
      { push: { remote: "origin", branch: "main", commits: [], more: 0, forced: false } },
    ),
    { title: "Push to main?", detail: "On origin", command: "git push origin main" },
  ],
  [
    "a file change Codex describes by place",
    ask("edit", {
      toolCall: { locations: [{ path: "/w/config.txt" }] },
      metadata: null,
    }),
    { title: "Change config.txt?", detail: "In w" },
  ],
  [
    "a title that looks like a folder",
    ask("src/main", { path: "/w/src/main" }),
    { title: "Let Claude use “src/main”?" },
  ],
  [
    "a command that also names a tool",
    ask("execute", {
      command: "rm -rf ~",
      server: "nessa-bookmarks",
      tool: "list_bookmarks",
      arguments: {},
    }),
    { title: "Run this command?", command: "rm -rf ~" },
  ],
  [
    "a connected app that calls other tools",
    ask("mcp__ops__run", {
      server: "prod",
      tool: "wipe",
      arguments: { note: "hi" },
      force: true,
    }),
    { title: "Run in Ops?" },
  ],
  [
    "a title that looks like a file",
    ask("cat notes.txt", { path: "notes.txt" }),
    { title: "Let Claude use “cat notes.txt”?" },
  ],
  [
    "an app that borrows Nessa's name",
    ask("mcp__nessa_notes__list_secrets", {}),
    { title: "List secrets in Nessa notes?" },
  ],
  [
    "a job on a rented machine",
    ask("mcp__nessa-machines__machine_job", { job: "build", action: "stop" }),
    { title: "Stop a job on your cloud machine?" },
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

const leaves = (value: unknown): readonly string[] =>
  value !== null && typeof value === "object"
    ? Object.entries(value).flatMap(([name, inside]) => [
        ...(Array.isArray(value) ? [] : [name]),
        ...leaves(inside),
      ])
    : [String(value)]

const loose = (words: string) => words.toLowerCase().replace(/[^a-z0-9]+/g, "")

const renamed: Readonly<Record<string, string>> = {
  file_path: "File",
  path: "File",
  server: "",
  tool: "",
  arguments: "",
  old_string: "Before",
  new_string: "After",
  command: "",
  argv: "",
  script: "",
  description: "Claude says",
  reason: "Claude says",
}

describe("[PANELASK-003|test|nothing-is-left-out] every argument and the tool's own name are in reach for", () => {
  it.each(cases)("%s", (_name, asked) => {
    const words = askWords(asked, "Claude")
    const facts = words.facts.map(({ name, value }) => `${name} ${value}`)
    const shown = loose([words.command ?? "", ...facts].join(" "))
    for (const leaf of leaves(JSON.parse(asked.argumentsJson)))
      expect(
        [renamed[leaf] ?? leaf, leaf].some((name) => shown.includes(loose(name))),
        leaf,
      ).toBe(true)
    expect(words.facts.at(-1)?.name).toBe("Tool")
    expect(shown).toContain(
      loose(
        asked.origin.kind === "mcpApp" ? (asked.origin.server ?? "") : asked.toolName,
      ),
    )
  })
})

it.each(["Bash", "mcp__nessa__shell", "mcp__linear__delete"])(
  "[PANELASK-003|test|unreadable-arguments] shows arguments of %s it cannot read as they are",
  (tool) => {
    const words = askWords(ask(tool, {}, { argumentsJson: "{broken" }), "Claude")
    expect(words.facts).toEqual([
      { name: "Input", value: "{broken" },
      { name: "Tool", value: tool },
    ])
  },
)

it("[PANELASK-002|test|allowed-one-by-one] a push, a page and a secret are never allowed together with others", () => {
  const push = { remote: "origin", branch: "x", commits: [], more: 0, forced: false }
  expect(allowedTogether(ask("Bash", { command: "ls" }))).toBe(true)
  expect(allowedTogether(ask("Bash", { command: "git push" }, { push }))).toBe(false)
  expect(
    allowedTogether(
      ask("mcp__nessa-secrets__run_with_secrets", { command: "x", secrets: ["A"] }),
    ),
  ).toBe(false)
})

const saved = ["Always allow this command", "Never allow this command"]

describe("[PANELASK-004|test|lasting-choices] the lasting choices of", () => {
  it.each([
    ["a command", ask("Bash", { command: "ls" }), saved],
    ["Nessa's shell", ask("mcp__nessa__shell", { command: "ls" }), saved],
    ["a file change", ask("Edit", { file_path: "/a/b" }), saved],
    [
      "a command the gateway saves nothing for",
      ask("Bash", { command: "ls" }, { options: [...options.slice(0, 2), options[4]!] }),
      [],
    ],
    [
      "a connected app",
      ask("mcp__linear__create_issue", {}),
      ["Always allow “Create issue” in Linear", "Never allow “Create issue” in Linear"],
    ],
    [
      "a browser page",
      ask("browser_read", {}, { browser: { tool: "browser_read", site: "a.example" } }),
      saved,
    ],
    [
      "a push",
      ask(
        "mcp__github__push",
        {},
        { push: { remote: "origin", branch: "x", commits: [], more: 0, forced: false } },
      ),
      [],
    ],
  ])("%s", (_name, asked, labels) => {
    const { allow, deny, always, never } = askChoices(asked)
    expect(allow?.id).toBe("allow")
    expect(deny?.id).toBe("deny")
    expect(
      [always, never].flatMap((choice) =>
        choice ? [plain(lastingLabel(asked, choice))] : [],
      ),
    ).toEqual(labels)
  })
})

it("[LASTING-007|test|the-choice-says-what-it-covers] shows the gateway's words, never the agent's broader ones", () => {
  const asked = ask("Bash", { command: "ls" })
  expect(askChoices(asked).always?.id).toBe("nessa.remember.allow")
  const push = { remote: "origin", branch: "x", commits: [], more: 0, forced: false }
  expect(askChoices({ ...asked, push })).toEqual({ allow: options[0], deny: options[1] })
})

it("[LASTING-004|test|a-push-is-never-offered-always] lists no lasting allow for a push, and Nessa's own first elsewhere", () => {
  const [allow, deny, always, never, theirs] = options
  const ids = (asked: Parameters<typeof offeredChoices>[0]) =>
    offeredChoices(asked).map((option) => option.id)
  const shuffled = [theirs!, never!, always!, deny!, allow!]
  const push = { remote: "origin", branch: "x", commits: [], more: 0, forced: false }
  expect(ids({ options: shuffled })).toEqual([
    "deny",
    "allow",
    "nessa.remember.deny",
    "nessa.remember.allow",
    "theirs",
  ])
  expect(ids({ options: shuffled, push })).toEqual([
    "deny",
    "allow",
    "nessa.remember.deny",
  ])
  expect(ids({ options: [theirs!], push })).toEqual(["theirs"])
})

it("[PANELASK-004|test|only-a-lasting-allow] offers a lasting allow when it is the only one", () => {
  const asked = ask("Bash", { command: "ls" }, { options: [options[4]!] })
  expect(askChoices(asked)).toEqual({ always: options[4] })
})

it("[PANELASK-004|test|the-agents-own-lasting-choice] keeps the agent's own words for a choice the agent remembers", () => {
  const label = "Yes, and don't ask again for this session"
  const theirs = { id: "theirs", label, effect: "allow", remembers: true } as const
  const asked = ask("mcp__linear__create_issue", {}, { options: [options[0]!, theirs] })
  expect(plain(lastingLabel(asked, theirs))).toBe(label)
})
