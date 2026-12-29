import { actPhrase, stepRow, type BrowserAsk, type BrowserSaid } from "./browser-ask"
import { commandGist } from "./command-gist"
import type { PermissionAsk } from "./permission-ask"
import { publishAskWords } from "./publish-ask"
import { named, type Said } from "./said"
import { askedReason, jsonObject, lineDelta, mcpInput } from "./tool-input"

export interface AskFact {
  readonly name: string
  readonly value: string
}

export interface AskWords {
  readonly title: Said
  readonly detail?: Said
  readonly command?: string
  readonly facts: readonly AskFact[]
}

type Input = Readonly<Record<string, unknown>>

export interface ToolName {
  readonly server?: string
  readonly tool: string
}

const NESSA = "nessa"

export function toolNamed(name: string, input: Input): ToolName {
  if (name.startsWith("mcp__")) {
    const [server, ...rest] = name.slice("mcp__".length).split("__")
    if (server && rest.length > 0) return { server, tool: rest.join("__") }
  }
  if (
    typeof input.server === "string" &&
    typeof input.tool === "string" &&
    jsonObjectLike(input.arguments)
  )
    return { server: input.server, tool: input.tool }
  const parts = /^([^./]+)[./]([^./]+)$/.exec(name)
  if (parts?.[1] && parts[2]) return { server: parts[1], tool: parts[2] }
  return { tool: name }
}

function jsonObjectLike(value: unknown): boolean {
  return value !== null && typeof value === "object" && !Array.isArray(value)
}

export function nessaServer(server: string): boolean {
  const name = server.replaceAll("_", "-")
  return name === NESSA || name.startsWith(`${NESSA}-`)
}

const text = (input: Input, ...keys: readonly string[]): string | undefined => {
  for (const key of keys) {
    const value = Object.hasOwn(input, key) ? input[key] : undefined
    if (typeof value === "string" && value.trim() !== "") return value
  }
  return undefined
}

const counted = (count: number, one: string) => `${count} ${one}${count === 1 ? "" : "s"}`

const sentence = (words: string) => words.charAt(0).toUpperCase() + words.slice(1)

export function plainName(name: string): string {
  const words = name
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .trim()
    .toLowerCase()
  return words === "" ? name : sentence(words)
}

const serverName = (server: string) => {
  const words = server.replace(/[_-]+/g, " ").trim()
  return words === "" ? server : sentence(words)
}

const quoted = (words: string): Said => ["“", named(words.trim()), "”"]

const MOST_SHOWN = 160

const short = (words: string) => {
  const line = words.trim().replace(/\s+/g, " ")
  return line.length <= MOST_SHOWN ? line : `${line.slice(0, MOST_SHOWN - 1)}…`
}

const shown = (value: unknown): string =>
  typeof value === "string" ? value : (JSON.stringify(value) ?? "")

function factsOf(input: Input, without: readonly string[] = []): readonly AskFact[] {
  return Object.entries(input)
    .filter(([name]) => !without.includes(name))
    .map(([name, value]) => ({ name: plainName(name), value: shown(value) }))
}

const fileOf = (path: string) => {
  const parts = path.split(/[\\/]/).filter((part) => part !== "")
  return { file: parts.at(-1) ?? path, folder: parts.at(-2) }
}

const readers: ReadonlySet<string> = new Set([
  "read",
  "view",
  "read_file",
  "notebookread",
])
const changers: ReadonlySet<string> = new Set([
  "edit",
  "multiedit",
  "write",
  "write_file",
  "notebookedit",
  "patch",
  "apply_patch",
])
const fetchers: ReadonlySet<string> = new Set(["webfetch", "fetch", "web_fetch"])
const searchers: ReadonlySet<string> = new Set(["websearch", "web_search"])
const runners: ReadonlySet<string> = new Set([
  "bash",
  "shell",
  "execute",
  "exec_command",
  "local_shell",
  "run",
])

const browserLine = (said: BrowserSaid) =>
  said.map((part) => (typeof part === "string" ? part : part.name)).join("")

const beginSaid = (said: Said): Said => {
  const [first, ...rest] = said
  return typeof first === "string" ? [sentence(first), ...rest] : said
}

function browserWords(asked: NonNullable<PermissionAsk["browser"]>): AskWords {
  const ask: BrowserAsk = {
    ...asked,
    sites: asked.sites ?? [],
    steps: asked.steps ?? [],
    tabs: asked.tabs ?? [],
  }
  const site: Said | undefined = ask.site ? [named(ask.site)] : undefined
  const pages = ask.tabs.map((tab) => ({ name: tab.site, value: tab.title || tab.site }))
  switch (ask.tool) {
    case "browser_tabs": {
      const count = ask.tabs.length + (ask.tabsOmitted ?? 0)
      return {
        title: ["See your open tabs?"],
        ...(count > 0
          ? { detail: [`${counted(count, "tab")}, names and addresses only`] }
          : {}),
        facts: pages,
      }
    }
    case "browser_read":
      return {
        title: ["Read this page in your browser?"],
        ...(site ? { detail: site } : {}),
        facts: pages,
      }
    case "browser_screenshot":
      return {
        title: ["Take a picture of this page in your browser?"],
        ...(site ? { detail: site } : {}),
        facts: pages,
      }
    case "browser_navigate":
      return {
        title: ["Open ", ...(site ?? ["a page"]), " in your browser?"],
        facts: ask.url ? [{ name: "Address", value: ask.url }] : [],
      }
    case "browser_act":
      return {
        title: [
          ...beginSaid(actPhrase(ask, undefined)),
          ...(site ? [" on ", ...site] : []),
          "?",
        ],
        detail: ["In your browser"],
        facts: ask.steps.map((step, index) => {
          const row = stepRow(step, undefined, index === 0)
          const more = row.more ? ` and ${counted(row.more, "more character")}` : ""
          return {
            name: browserLine(row.lead),
            value: `${row.value === undefined ? "" : `“${row.value}”${more}`}${browserLine(row.said)}`,
          }
        }),
      }
  }
}

function pushWords(push: NonNullable<PermissionAsk["push"]>, command: string): AskWords {
  const count = push.commits.length + push.more
  const what = count === 0 ? "" : ` ${counted(count, "commit")}`
  return {
    title: [`Push${what} to `, named(push.branch), "?"],
    detail: ["On ", named(push.remote)],
    facts: [
      ...push.commits.map((commit) => ({
        name: commit.id.slice(0, 7),
        value: commit.title,
      })),
      ...(push.more > 0
        ? [{ name: "Also", value: counted(push.more, "more commit") }]
        : []),
      { name: "Command", value: command },
    ],
  }
}

function changedFiles(input: Input): readonly string[] {
  return jsonObjectLike(input.changes) ? Object.keys(input.changes as object) : []
}

function changeDetail(input: Input, folder: string | undefined): Said | undefined {
  const from = text(input, "old_string", "oldString")
  const to = text(input, "new_string", "newString")
  const delta =
    from === undefined && to === undefined
      ? undefined
      : lineDelta({ from: from ?? "", to: to ?? "" })
  const said = delta
    ? [
        ...(delta.added > 0 ? [`${counted(delta.added, "line")} added`] : []),
        ...(delta.removed > 0 ? [`${counted(delta.removed, "line")} removed`] : []),
      ].join(", ")
    : ""
  if (folder === undefined) return said === "" ? undefined : [said]
  return ["In ", named(folder), ...(said === "" ? [] : [`, ${said}`])]
}

const reasonFact = (reason: string | undefined, agent: string): readonly AskFact[] =>
  reason === undefined ? [] : [{ name: `${agent} says`, value: reason }]

function ownTool(name: string, tool: string, input: Input): AskWords | undefined {
  if (runners.has(tool)) {
    const gist = commandGist(`${name} ${JSON.stringify(input)}`)
    return gist.script === undefined
      ? undefined
      : { title: ["Run this command?"], command: gist.script, facts: [] }
  }
  if (readers.has(tool)) {
    const path = text(input, "file_path", "filePath", "path", "notebook_path")
    if (path === undefined) return undefined
    const { file, folder } = fileOf(path)
    return {
      title: ["Read ", named(file), "?"],
      ...(folder ? { detail: ["In ", named(folder)] } : {}),
      facts: factsOf(input),
    }
  }
  if (changers.has(tool)) {
    const path = text(input, "file_path", "filePath", "path", "notebook_path")
    const files = path === undefined ? changedFiles(input) : [path]
    const [only] = files
    if (only === undefined) return undefined
    if (files.length > 1)
      return {
        title: [`Change ${counted(files.length, "file")}?`],
        facts: factsOf(input),
      }
    const { file, folder } = fileOf(only)
    const detail = changeDetail(input, folder)
    return {
      title: ["Change ", named(file), "?"],
      ...(detail ? { detail } : {}),
      facts: factsOf(input),
    }
  }
  if (fetchers.has(tool)) {
    const url = text(input, "url")
    if (url === undefined || !URL.canParse(url)) return undefined
    const address = new URL(url)
    return {
      title: ["Open ", named(address.host || url), "?"],
      facts: factsOf(input),
    }
  }
  if (searchers.has(tool)) {
    const query = text(input, "query")
    return query === undefined
      ? undefined
      : {
          title: ["Search the web?"],
          detail: quoted(short(query)),
          facts: factsOf(input),
        }
  }
  return undefined
}

function scheduleWords(input: Input): AskWords {
  const said = text(input, "text")
  const facts = factsOf(input)
  const detail = said === undefined ? {} : { detail: quoted(short(said)) }
  const elsewhere = text(input, "conversationId") !== undefined
  const whom = elsewhere ? "another chat" : "you"
  if (text(input, "scheduleId") !== undefined)
    return { title: ["Change a scheduled message?"], ...detail, facts }
  if (text(input, "cron") !== undefined)
    return { title: [`Keep messaging ${whom} on a schedule?`], ...detail, facts }
  if (typeof input.inMinutes === "number")
    return {
      title: [`Message ${whom} in ${counted(input.inMinutes, "minute")}?`],
      ...detail,
      facts,
    }
  return { title: [`Message ${whom} later?`], ...detail, facts }
}

const nessaTitles: Readonly<Record<string, string>> = {
  list_bookmarks: "Read your bookmarks?",
  list_schedules: "See your schedules?",
  delete_schedule: "End a schedule?",
  list_workflows: "See your workflows?",
  read_workflow: "Read one of your workflows?",
  save_workflow: "Save a workflow?",
  try_script: "Try out a script?",
  list_secrets: "See the names of your secrets?",
  machine_status: "Check your cloud machine?",
  send_file_to_machine: "Copy a file to your cloud machine?",
  create_thread: "Start a new thread?",
  send_message: "Message another thread?",
  stop_thread: "Stop another thread?",
  close_thread: "Close a thread?",
  list_threads: "See your chats?",
  read_window: "See what your Nessa window shows?",
  arrange_window: "Arrange your Nessa window?",
  show_panel_tab: "Arrange your Nessa window?",
  open_thread: "Open a chat in your window?",
  focus_pane: "Switch to a chat in your window?",
  close_pane: "Close a pane in your window?",
  read_transcript: "Read a chat?",
  search_transcript: "Search a chat?",
  read_turn: "Read a chat?",
  publish_file: "Add a file to this chat?",
}

function nessaTool(tool: string, input: Input): AskWords {
  switch (tool) {
    case "shell": {
      const command = text(input, "command")
      if (command === undefined) break
      return {
        title: ["Run this command?"],
        command,
        facts: factsOf(input, ["command", "reason"]),
      }
    }
    case "run_with_secrets": {
      const command = text(input, "command")
      const secrets = Array.isArray(input.secrets)
        ? input.secrets.filter((name): name is string => typeof name === "string")
        : []
      if (command === undefined || secrets.length === 0) break
      return {
        title: [
          "Let this command use ",
          ...(secrets.length === 1
            ? [named(secrets[0] ?? "")]
            : [counted(secrets.length, "secret")]),
          "?",
        ],
        ...(secrets.length === 1 ? {} : { detail: [named(secrets.join(", "))] }),
        command,
        facts: factsOf(input, ["command", "secrets"]),
      }
    }
    case "run_on_machine":
    case "machine_job": {
      const command = text(input, "script")
      if (command === undefined) break
      return {
        title: ["Run this on your cloud machine?"],
        command,
        facts: factsOf(input, ["script"]),
      }
    }
    case "schedule_message":
      return scheduleWords(input)
  }
  const title = Object.hasOwn(nessaTitles, tool) ? nessaTitles[tool] : undefined
  const said = text(input, "message", "text", "title", "name", "path")
  return {
    title: title === undefined ? [named(plainName(tool)), "?"] : [title],
    ...(said === undefined ? {} : { detail: quoted(short(said)) }),
    facts: factsOf(input),
  }
}

function appWords(ask: PermissionAsk, agent: string, input: Input): AskWords {
  const app = named(ask.origin.server || "this app")
  if (ask.ask === "message") {
    const said = text(input, "text", "message", "content")
    return {
      title: ["Let ", app, " message ", named(agent), "?"],
      ...(said === undefined ? {} : { detail: quoted(short(said)) }),
      facts: factsOf(input),
    }
  }
  const tool = ask.origin.tool || ask.toolName
  return {
    title: ["Let ", app, " use “", named(plainName(tool)), "”?"],
    facts: factsOf(input),
  }
}

export function askWords(ask: PermissionAsk, agent: string): AskWords {
  if (ask.publish) {
    const { act, who } = publishAskWords(ask.publish)
    return {
      title: [`${act} `, named(ask.publish.title), "?"],
      detail: [who],
      facts: [
        { name: "Version", value: String(ask.publish.version) },
        ...(ask.publish.url ? [{ name: "Address", value: ask.publish.url }] : []),
        ...(ask.publish.note ? [{ name: "What changed", value: ask.publish.note }] : []),
      ],
    }
  }
  if (ask.browser) return browserWords(ask.browser)
  const raw: Input = jsonObject(ask.argumentsJson) ?? {}
  if (ask.origin.kind === "mcpApp") return appWords(ask, agent, raw)
  const { server, tool } = toolNamed(ask.toolName, raw)
  const input: Input = mcpInput({ ...raw }) ?? raw
  const reason =
    askedReason(ask.toolName, ask.argumentsJson) ?? text(input, "reason", "description")
  if (ask.push) return pushWords(ask.push, text(input, "command") ?? ask.argumentsJson)
  if (server !== undefined && nessaServer(server)) {
    const words = nessaTool(tool, input)
    return tool === "shell"
      ? { ...words, facts: [...reasonFact(reason, agent), ...words.facts] }
      : words
  }
  if (server !== undefined) {
    const said = text(input, "title", "name", "query", "text", "message")
    return {
      title: [named(plainName(tool)), " in ", named(serverName(server)), "?"],
      ...(said === undefined ? {} : { detail: quoted(short(said)) }),
      facts: factsOf(input),
    }
  }
  const own = ownTool(ask.toolName, tool.toLowerCase(), input)
  if (own)
    return own.command === undefined
      ? own
      : {
          ...own,
          facts: [
            ...reasonFact(reason, agent),
            ...factsOf(input, ["command", "reason", "description"]),
          ],
        }
  return {
    title: ["Let ", named(agent), " use “", named(ask.toolName), "”?"],
    ...(ask.title.trim() === "" || ask.title === ask.toolName
      ? {}
      : { detail: [named(short(ask.title))] }),
    facts:
      Object.keys(input).length > 0
        ? factsOf(input)
        : [{ name: "Input", value: ask.argumentsJson }],
  }
}
