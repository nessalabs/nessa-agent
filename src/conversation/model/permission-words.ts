import { actPhrase, stepRow, type BrowserAsk, type BrowserSaid } from "./browser-ask"
import { askedTool, builtIn, type AskedInput as Input } from "./asked-tool"
import { commandWords } from "./command-gist"
import type { PermissionAsk } from "./permission-ask"
import { publishAskWords } from "./publish-ask"
import { named, type Said } from "./said"
import { lineDelta } from "./tool-input"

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

type Sentence = Omit<AskWords, "facts" | "command"> & {
  readonly facts?: readonly AskFact[]
}

const isObject = (value: unknown): value is Input =>
  value !== null && typeof value === "object" && !Array.isArray(value)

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

export const serverName = (server: string) => {
  const words = server.replace(/[_-]+/g, " ").trim()
  return words === "" ? server : sentence(words)
}

const quoted = (words: string): Said => ["“", named(words.trim()), "”"]

const commandKeys = ["command", "cmd", "argv", "script"] as const

const MOST_SHOWN = 160

const short = (words: string) => {
  const line = words.trim().replace(/\s+/g, " ")
  return line.length <= MOST_SHOWN ? line : `${line.slice(0, MOST_SHOWN - 1)}…`
}

const shown = (value: unknown): string =>
  typeof value === "string"
    ? value
    : Array.isArray(value) &&
        value.length > 0 &&
        value.every((each) => typeof each === "string")
      ? value.join("\n")
      : (JSON.stringify(value) ?? "")

const argumentNames: Readonly<Record<string, string>> = {
  file_path: "File",
  filePath: "File",
  notebook_path: "File",
  path: "File",
  old_string: "Before",
  oldString: "Before",
  new_string: "After",
  newString: "After",
}

const argumentName = (name: string) =>
  Object.hasOwn(argumentNames, name) ? (argumentNames[name] ?? name) : plainName(name)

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
const browserLine = (said: BrowserSaid) =>
  said.map((part) => (typeof part === "string" ? part : part.name)).join("")

const beginSaid = (said: Said): Said => {
  const [first, ...rest] = said
  return typeof first === "string" ? [sentence(first), ...rest] : said
}

function browserWords(asked: NonNullable<PermissionAsk["browser"]>): Sentence {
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

function pushWords(push: NonNullable<PermissionAsk["push"]>): Sentence {
  const count = push.commits.length + push.more
  const what = count === 0 ? "" : ` ${counted(count, "commit")}`
  return {
    title: [`${push.forced ? "Force push" : "Push"}${what} to `, named(push.branch), "?"],
    detail: [
      "On ",
      named(push.remote),
      ...(push.forced ? [", and it can replace what is there"] : []),
    ],
    facts: [
      ...push.commits.map((commit) => ({
        name: commit.id.slice(0, 7),
        value: commit.title,
      })),
      ...(push.more > 0
        ? [{ name: "Also", value: counted(push.more, "more commit") }]
        : []),
    ],
  }
}

function changedFiles(input: Input): readonly string[] {
  if (isObject(input.changes)) return Object.keys(input.changes)
  const places = isObject(input.toolCall) ? input.toolCall.locations : undefined
  return Array.isArray(places)
    ? places.flatMap((place: unknown) =>
        isObject(place) && typeof place.path === "string" ? [place.path] : [],
      )
    : []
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

function ownTool(tool: string, input: Input): Sentence | undefined {
  if (readers.has(tool)) {
    const path = text(input, "file_path", "filePath", "path", "notebook_path")
    if (path === undefined) return undefined
    const { file, folder } = fileOf(path)
    return {
      title: ["Read ", named(file), "?"],
      ...(folder ? { detail: ["In ", named(folder)] } : {}),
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
      }
    const { file, folder } = fileOf(only)
    const detail = changeDetail(input, folder)
    return {
      title: ["Change ", named(file), "?"],
      ...(detail ? { detail } : {}),
    }
  }
  if (fetchers.has(tool)) {
    const url = text(input, "url")
    if (url === undefined || !URL.canParse(url)) return undefined
    const address = new URL(url)
    return {
      title: ["Open ", named(address.host || url), "?"],
    }
  }
  if (searchers.has(tool)) {
    const query = text(input, "query")
    return query === undefined
      ? undefined
      : {
          title: ["Search the web?"],
          detail: quoted(short(query)),
        }
  }
  return undefined
}

function scheduleWords(input: Input): Sentence {
  const said = text(input, "text")
  const detail = said === undefined ? {} : { detail: quoted(short(said)) }
  const elsewhere = text(input, "conversationId") !== undefined
  const whom = elsewhere ? "another chat" : "you"
  if (text(input, "scheduleId") !== undefined)
    return { title: ["Change a scheduled message?"], ...detail }
  if (text(input, "cron") !== undefined)
    return { title: [`Keep messaging ${whom} on a schedule?`], ...detail }
  if (typeof input.inMinutes === "number")
    return {
      title: [`Message ${whom} in ${counted(input.inMinutes, "minute")}?`],
      ...detail,
    }
  return { title: [`Message ${whom} later?`], ...detail }
}

const nessaTitles: Readonly<Record<string, string>> = {
  list_bookmarks: "Read your bookmarks?",
  load_skill: "Read one of this chat's skills?",
  list_schedules: "See your schedules?",
  delete_schedule: "End a schedule?",
  list_workflows: "See your workflows?",
  read_workflow: "Read one of your workflows?",
  save_workflow: "Save a workflow?",
  try_script: "Try out a script?",
  list_secrets: "See the names of your secrets?",
  ask_for_secret: "Ask you for a key?",
  suggest_tools: "Suggest tools for this project?",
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

function nessaTool(
  tool: string,
  input: Input,
  command: string | undefined,
): Sentence | undefined {
  if (tool === "schedule_message") return scheduleWords(input)
  if (command !== undefined) {
    if (tool === "run_on_machine" || tool === "machine_job")
      return { title: ["Run this on your cloud machine?"] }
    const secrets = secretsIn(input)
    const [only] = secrets
    if (tool === "run_with_secrets" && only !== undefined)
      return secrets.length === 1
        ? { title: ["Let this command use ", named(only), "?"] }
        : {
            title: [`Let this command use ${counted(secrets.length, "secret")}?`],
            detail: [named(secrets.join(", "))],
          }
  }
  if (tool === "machine_job")
    return {
      title: [
        text(input, "action") === "stop"
          ? "Stop a job on your cloud machine?"
          : "Check a job on your cloud machine?",
      ],
    }
  const title = Object.hasOwn(nessaTitles, tool) ? nessaTitles[tool] : undefined
  if (title === undefined) return undefined
  const said = text(input, "message", "text", "title", "name", "path")
  return {
    title: [title],
    ...(said === undefined ? {} : { detail: quoted(short(said)) }),
  }
}

const secretsIn = (input: Input): readonly string[] =>
  Array.isArray(input.secrets)
    ? input.secrets.filter((name): name is string => typeof name === "string")
    : []

function appWords(ask: PermissionAsk, agent: string, input: Input): Sentence {
  const app = named(ask.origin.server || "this app")
  if (ask.ask === "message") {
    const said = text(input, "text", "message", "content")
    return {
      title: ["Let ", app, " message ", named(agent), "?"],
      ...(said === undefined ? {} : { detail: quoted(short(said)) }),
    }
  }
  const tool = ask.origin.tool || ask.toolName
  return {
    title: ["Let ", app, " use “", named(plainName(tool)), "”?"],
  }
}

function sentenceFor(
  ask: PermissionAsk,
  agent: string,
  { server, tool, input }: ReturnType<typeof askedTool>,
  command: string | undefined,
): Sentence {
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
  if (ask.origin.kind === "mcpApp") return appWords(ask, agent, input)
  if (ask.push) return pushWords(ask.push)
  const own = builtIn(server) ? nessaTool(tool, input, command) : undefined
  if (own) return own
  if (command !== undefined && (server === undefined || builtIn(server)))
    return { title: ["Run this command?"] }
  if (server !== undefined) {
    const said = text(input, "title", "name", "query", "text", "message")
    return {
      title: [named(plainName(tool)), " in ", named(serverName(server)), "?"],
      ...(said === undefined ? {} : { detail: quoted(short(said)) }),
    }
  }
  return (
    ownTool(tool.toLowerCase(), input) ?? {
      title: ["Let ", named(agent), " use “", named(ask.toolName), "”?"],
      ...(ask.title.trim() === "" || ask.title === ask.toolName
        ? {}
        : { detail: [named(short(ask.title))] }),
    }
  )
}

const toolFact = (ask: PermissionAsk, server: string | undefined, tool: string) =>
  ask.origin.kind === "mcpApp"
    ? [ask.origin.server, ask.origin.tool || ask.toolName]
        .filter((part) => part)
        .join(" / ")
    : server === undefined || ask.toolName.includes(tool)
      ? ask.toolName
      : `${ask.toolName}: ${server} / ${tool}`

export function askWords(ask: PermissionAsk, agent: string): AskWords {
  const asked = askedTool(ask)
  const { input, readable } = asked
  const key = commandKeys.find((name) => commandWords(input[name]) !== undefined)
  const command = key === undefined ? undefined : commandWords(input[key])
  const { facts = [], ...sentence } = sentenceFor(ask, agent, asked, command)
  const why = ["reason", "description"].find((name) => text(input, name) !== undefined)
  return {
    ...sentence,
    ...(command === undefined ? {} : { command }),
    facts: [
      ...(why ? [{ name: `${agent} says`, value: text(input, why) ?? "" }] : []),
      ...facts,
      ...(readable
        ? Object.entries(input)
            .filter(
              ([name, value]) =>
                name !== why && (name !== key || typeof value !== "string"),
            )
            .map(([name, value]) => ({ name: argumentName(name), value: shown(value) }))
        : [{ name: "Input", value: ask.argumentsJson }]),
      { name: "Tool", value: toolFact(ask, asked.server, asked.tool) },
    ],
  }
}
