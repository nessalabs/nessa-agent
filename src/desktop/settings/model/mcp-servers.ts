export interface ListedServer {
  readonly name: string
  readonly command: string
  readonly args: readonly string[]
  readonly envNames: readonly string[]
  readonly enabled: boolean
  readonly managed: boolean
  readonly url?: string
  readonly remoteId?: string
  readonly authorization?: AuthorizationFacts
}

export interface AuthorizationFacts {
  readonly phase: string
  readonly tokenExpired: boolean
  readonly refreshFailing: boolean
  readonly scopeRequired: boolean
}

export interface ServerList {
  readonly revision: string
  readonly servers: readonly ListedServer[]
}

export interface SavedVariable {
  readonly name: string
  readonly value: string | null
}

export type SavedServer =
  | {
      readonly kind: "stdio"
      readonly name: string
      readonly command: string
      readonly args: readonly string[]
      readonly env: readonly SavedVariable[]
      readonly enabled: boolean
    }
  | {
      readonly kind: "remote"
      readonly name: string
      readonly url: string
      readonly enabled: boolean
    }

export interface SaveRequest {
  readonly revision: string
  readonly previousName?: string
  readonly server: SavedServer
}

export interface AuthorizeResult {
  readonly status: "not_required" | "pending_consent" | "ready"
  readonly consentUrl?: string
}

export interface RevokeResult {
  readonly settled: boolean
}

export interface RemoveRequest {
  readonly revision: string
  readonly name: string
}

export interface WriteResult {
  readonly live: boolean
}

export type InspectCut = "tools" | "ui" | "bytes" | "stopping"

export interface InspectedTool {
  readonly name: string
  readonly readOnly?: boolean
  readonly destructive?: boolean
  readonly ui?: {
    readonly uri: string
    readonly csp: readonly {
      readonly name: string
      readonly origins: readonly string[]
    }[]
    readonly permissions: readonly string[]
  }
}

export interface Inspection {
  readonly complete: boolean
  readonly cut?: InspectCut
  readonly tools: readonly InspectedTool[]
}

export type Problem =
  | "tooMany"
  | "duplicateName"
  | "name"
  | "command"
  | "arguments"
  | "environmentName"
  | "reservedEnvironmentName"
  | "environmentValue"
  | "environmentValueMissing"
  | "environmentNameRepeated"
  | "url"
  | "duplicateServerId"

export type RefusalCode =
  | "notConfigured"
  | "invalid"
  | "reservedName"
  | "notFound"
  | "revisionConflict"
  | "busy"
  | "stopping"
  | "configInvalid"
  | "configTooLarge"
  | "storageUnavailable"
  | "auditUnavailable"
  | "startFailed"
  | "timedOut"
  | "gone"
  | "malformed"
  | "remoteError"
  | "unreachable"
  | "not_signed_in"
  | "insufficientScope"
  | "sessionCollision"
  | "authorizationHeld"
  | "storeUnavailable"
  | "registrationUnsupported"
  | "discoveryFailed"
  | "authorizationIncomplete"

export type Failure =
  | { readonly kind: "not_allowed" }
  | { readonly kind: "unanswered" }
  | {
      readonly kind: "invalid"
      readonly problem?: Problem
      readonly server?: string
      readonly name?: string
    }
  | {
      readonly kind: "auditUnavailable"
      readonly applied?: boolean
      readonly cause?: RefusalCode
    }
  | {
      readonly kind: "storageUnavailable"
      readonly applied?: boolean
    }
  | { readonly kind: "remoteError"; readonly code?: number; readonly message?: string }
  | {
      readonly kind: "configTooLarge"
      readonly revision?: string
    }
  | {
      readonly kind: Exclude<
        RefusalCode,
        | "invalid"
        | "auditUnavailable"
        | "storageUnavailable"
        | "remoteError"
        | "configTooLarge"
      >
    }

type Invalid = Extract<Failure, { readonly kind: "invalid" }>

export type Outcome<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly failure: Failure }

export interface McpServersLimits {
  readonly inspectDeadlineMs: number
}

export interface VariableRow {
  readonly key: number
  readonly name: string
  readonly value: string
  readonly stored: boolean
  readonly edited: boolean
  readonly held: boolean
}

export interface ArgumentRow {
  readonly key: number
  readonly value: string
}

export type FormField = "name" | "command" | "args" | "env" | "url" | "form"

export interface FormProblem {
  readonly field: FormField
  readonly text: string
}

export interface ServerForm {
  readonly editing?: string
  readonly base?: ListedServer
  readonly name: string
  readonly command: string
  readonly args: readonly ArgumentRow[]
  readonly env: readonly VariableRow[]
  readonly enabled: boolean
  readonly kind: "stdio" | "remote"
  readonly url: string
  readonly problem?: FormProblem
  readonly unconfirmed?: true
}

export type PendingRequest =
  | { readonly kind: "list"; readonly seq: number }
  | {
      readonly kind: "save"
      readonly seq: number
      readonly request: SaveRequest
      readonly toggled?: string
    }
  | { readonly kind: "remove"; readonly seq: number; readonly request: RemoveRequest }
  | {
      readonly kind: "authorize"
      readonly seq: number
      readonly id: string
      readonly name: string
      readonly revision: string
    }
  | {
      readonly kind: "revoke"
      readonly seq: number
      readonly id: string
      readonly name: string
      readonly revision: string
    }

export type ListState =
  | { readonly phase: "loading" }
  | {
      readonly phase: "listed"
      readonly list: ServerList
      readonly ids: readonly number[]
    }
  | { readonly phase: "notConfigured" }
  | { readonly phase: "failed" }
  | { readonly phase: "tooLarge"; readonly revision: string; readonly name: string }

export type InspectionState =
  | { readonly phase: "running"; readonly seq: number; readonly name: string }
  | { readonly phase: "done"; readonly name: string; readonly result: Inspection }
  | { readonly phase: "failed"; readonly name: string; readonly text: string }

export interface Notice {
  readonly text: string
  readonly from: "list" | "write"
}

export interface Confirming {
  readonly name: string
  readonly count: number | null
}

export interface McpServersState {
  readonly limits: McpServersLimits
  readonly access: "unknown" | "admin" | "notAdmin"
  readonly connection: "connecting" | "connected" | "unreachable"
  readonly list: ListState
  readonly pending: PendingRequest | null
  readonly form: ServerForm | null
  readonly confirming: Confirming | null
  readonly inspection: InspectionState | null
  readonly consent: { readonly name: string; readonly url: string } | null
  readonly notice: Notice | null
  readonly seq: number
  readonly rows: number
}

export type McpServersEvent =
  | { readonly type: "connected" }
  | { readonly type: "unreachable" }
  | {
      readonly type: "answered"
      readonly seq: number
      readonly outcome: Outcome<unknown>
    }
  | { readonly type: "retry" }
  | { readonly type: "add" }
  | { readonly type: "edit"; readonly name: string }
  | {
      readonly type: "change"
      readonly patch: Partial<
        Pick<ServerForm, "name" | "command" | "enabled" | "kind" | "url">
      >
    }
  | { readonly type: "addArgument"; readonly after?: number }
  | { readonly type: "changeArgument"; readonly key: number; readonly value: string }
  | { readonly type: "removeArgument"; readonly key: number }
  | { readonly type: "addVariable" }
  | {
      readonly type: "changeVariable"
      readonly key: number
      readonly patch: Partial<Pick<VariableRow, "name" | "value">>
    }
  | { readonly type: "pasteVariable"; readonly key: number; readonly value: string }
  | { readonly type: "trimVariable"; readonly key: number }
  | { readonly type: "clearVariable"; readonly key: number }
  | { readonly type: "keepVariable"; readonly key: number }
  | { readonly type: "removeVariable"; readonly key: number }
  | { readonly type: "cancelForm" }
  | { readonly type: "save" }
  | { readonly type: "toggle"; readonly name: string }
  | { readonly type: "askRemove"; readonly name: string }
  | { readonly type: "cancelRemove" }
  | { readonly type: "changeRemoveName"; readonly name: string }
  | { readonly type: "askRemoveByName" }
  | { readonly type: "confirmRemove" }
  | { readonly type: "authorize"; readonly name: string }
  | { readonly type: "revoke"; readonly name: string }
  | { readonly type: "inspect"; readonly name: string }
  | {
      readonly type: "inspected"
      readonly seq: number
      readonly outcome: Outcome<Inspection>
    }
  | { readonly type: "closeInspection" }

export function initialMcpServersState(limits: McpServersLimits): McpServersState {
  return {
    limits,
    access: "unknown",
    connection: "connecting",
    list: { phase: "loading" },
    pending: null,
    form: null,
    confirming: null,
    inspection: null,
    consent: null,
    notice: null,
    seq: 0,
    rows: 0,
  }
}

const quoted = (name: string) => `“${name}”`
const seconds = (ms: number) => `${Math.round(ms / 1000)} seconds`
const sharedCount = (count: number) => `${count} servers share this name`

export const sentences = {
  notAdmin: "Only an administrator can manage MCP servers.",
  unreachable: "Gateway unreachable",
  notConfigured: "This gateway isn't managing MCP servers.",
  empty: "No servers yet",
  managed: "Managed by Nessa",
  local: "Local",
  commandInConfig: "Change it in the gateway's config.json.",
  openConfig: "Open config.json",
  storedValue: "Stored",
  storedValueAgain: "Enter the value again",
  valuesAgain:
    "Changing the command, arguments or variables needs every stored value entered again.",
  notLiveSaved: (what: "save" | "change") =>
    `${what === "save" ? "Saved" : "Changed"}. The gateway is stopping, so new chats get it once it starts again.`,
  notLiveRemoved:
    "Removed. The rest of the list takes effect once the configuration is fixed, or the gateway starts again.",
  listFailed: "The servers couldn't be listed.",
  listRefused: (why: string) => `The servers couldn't be listed: ${why}.`,
  conflict: "Changed elsewhere, the list was reloaded. Check and try again.",
  notFound: "That server is no longer stored. The list was reloaded.",
  busy: "Another change is in progress. Try again in a moment.",
  stopping: "The gateway is stopping, so nothing was changed.",
  reservedName: (name: string | undefined) =>
    name === undefined
      ? "That name is Nessa's own server's, and can't be changed here."
      : `${quoted(name)} is Nessa's own server, and can't be changed here.`,
  configInvalid: "The configuration file can't be read as it is, so nothing was changed.",
  configTooLarge: "The configuration would be too large, so nothing was changed.",
  listTooLarge:
    "The server list is too large to show. Removing a server fixes it: enter its name.",
  configFileTooLarge: "The configuration file is too large to read here.",
  authorizationHeld:
    "Saved, and the previous authorization is still in place. The new address is not live until that authorization is revoked.",
  storeUnavailable: "This computer cannot store a token, so authorization did not start.",
  registrationUnsupported:
    "That server does not offer registration, so it cannot be authorized here.",
  discoveryFailed: "Authorization did not finish. No token was stored.",
  authorizationIncomplete:
    "Authorization was sent and the answer was not kept. Authorize again before using the server.",
  consentNeeded: "Consent needed",
  pendingConsent: "Waiting for consent",
  tokenExpired: "Token expired",
  refreshFailing: "Refresh failing",
  scopeRequired: "Scope required",
  revocationIncomplete: "Revocation incomplete",
  authorizeReady: "Authorized",
  authorizeNotRequired: "This server does not require authorization.",
  revokeSettled: "Authorization revoked.",
  revokeIncomplete: "Revocation is incomplete.",
  saveTooLarge:
    "This would make the server list too large; remove a server or shorten its arguments.",
  noSuchServer: (name: string) => `No server is stored under ${quoted(name)}.`,
  storageUnavailable:
    "The configuration file couldn't be read or written, so nothing was changed.",
  storageUnknown:
    "The configuration file couldn't be read or written. The list shows where things stand.",
  notDurable: (what: "save" | "remove" | "change") =>
    `${what === "save" ? "Saved" : what === "remove" ? "Removed" : "Changed"}, but it may not survive a crash.`,
  inspectUnanswered: (name: string) =>
    `${quoted(name)}'s inspection didn't answer in time, or the connection was lost.`,
  formGone: (name: string) =>
    `${quoted(name)} is no longer stored, so the form was closed.`,
  changedThere: (fields: readonly string[]) =>
    `Changed elsewhere too, and kept as typed here: ${fields.join(", ")}.`,
  unanswered: "Not confirmed. The list shows where things stand.",
  not_allowed: "Only an administrator can manage MCP servers.",
  gone: (name: string) => `${quoted(name)} is no longer stored.`,
  tools: (count: number) =>
    count === 0
      ? "It offers no tools."
      : count === 1
        ? "It offers 1 tool."
        : `It offers ${count} tools.`,
  removeTitle: (name: string) => `Remove ${quoted(name)}?`,
  removeAsk: "New chats stop getting it. Open ones keep it until they close.",
  removeFirst: (name: string) => `Remove the first server named ${quoted(name)}`,
  removeFirstAsk: (name: string, command: string) =>
    `Remove the first server named ${quoted(name)}, which runs ${command}? New chats stop getting it. Open ones keep it until they close.`,
  removeByNameAsk: (name: string) =>
    `Remove ${quoted(name)}? This removes the first server stored under that name. New chats stop getting it. Open ones keep it until they close.`,
  sharedCount,
  nameShared: (count: number) =>
    `${sharedCount(count)}. Only the first can be removed here, and none edited.`,
  formShared: (name: string) =>
    `${quoted(name)} is now stored more than once, so the form was closed.`,
  notOffered: "Not offered",
  storedValueCleared: "Enter a value, or keep the stored one",
  valuesCleared: "Enter a value, or keep the stored one.",
  keepStored: "Keep stored value",
  pasted: (lines: number) => `Pasted value: ${lines === 1 ? "1 line" : `${lines} lines`}`,
  endsWithBreak: "ends with a line break",
  trimBreak: "Remove line break",
  clearPasted: "Clear",
  argumentBreaks: (count: number) =>
    count === 1 ? "Has a line break" : `Has ${count} line breaks`,
  inspecting: (name: string, ms: number) =>
    `Starting ${quoted(name)}… It has up to ${seconds(ms)}.`,
  variables: (count: number) => (count === 1 ? "1 variable" : `${count} variables`),
  cut: {
    tools: "The server offered more tools than are read; the rest aren't listed.",
    ui: "More apps than are read; the tools after them are listed without one.",
    bytes: "The answer was too long; tools were left off the end.",
    stopping:
      "The gateway began to stop, so the server was stopped before its tools were read.",
  } satisfies Record<InspectCut, string>,
} as const

const causes: Record<RefusalCode, string> = {
  notConfigured: "MCP servers aren't managed here",
  invalid: "the server was refused as it is",
  reservedName: "the name is Nessa's own server's",
  notFound: "the server is no longer stored",
  revisionConflict: "it was changed elsewhere",
  busy: "another change was in progress",
  stopping: "the gateway was stopping",
  configInvalid: "the configuration file can't be read as it is",
  configTooLarge: "the configuration would be too large",
  storageUnavailable: "the configuration file couldn't be read or written",
  auditUnavailable: "nothing could be recorded",
  startFailed: "the server couldn't be started",
  timedOut: "the server didn't finish in time",
  gone: "the server stopped before it answered",
  malformed: "the server's answer isn't MCP",
  remoteError: "the server answered with an error",
  unreachable: "the server could not be reached",
  not_signed_in: "the server refused the caller",
  insufficientScope: "the authorization is not broad enough",
  sessionCollision: "the server is already open under another session",
  authorizationHeld: "the previous authorization is still in place",
  storeUnavailable: "this computer cannot store a token",
  registrationUnsupported: "the server does not offer registration",
  discoveryFailed: "authorization did not finish",
  authorizationIncomplete: "the authorization answer was not kept",
}

function auditSentence(
  failure: Extract<Failure, { kind: "auditUnavailable" }>,
  what: "change" | "inspection",
  name?: string,
) {
  const { applied, cause } = failure
  const why =
    cause === undefined
      ? ""
      : cause === "storageUnavailable" && applied === true
        ? " (it may not survive a crash)"
        : ` (${causes[cause]})`
  if (what === "inspection") {
    const it = quoted(name ?? "The server")
    return applied === undefined
      ? `Whether ${it} started isn't known, and the inspection couldn't be recorded${why}.`
      : applied
        ? `${it} may have started, but the inspection couldn't be recorded${why}.`
        : `${it} wasn't started, and the inspection couldn't be recorded${why}.`
  }
  const done =
    applied === undefined
      ? "Whether the change happened isn't known"
      : applied
        ? "The change was made"
        : "Nothing was changed"
  return `${done}, but it couldn't be recorded${why}. The list was reloaded.`
}

function problemAt(failure: Invalid): FormProblem {
  const { problem, server, name } = failure
  const it = name ? quoted(name) : "A variable"
  switch (problem) {
    case "tooMany":
      return { field: "form", text: "There are too many servers. Remove one first." }
    case "duplicateName":
      return {
        field: "name",
        text: `Another server is named ${quoted(server ?? "that")}.`,
      }
    case "name":
      return { field: "name", text: "This name can't be used for a server." }
    case "command":
      return { field: "command", text: "This command can't be used." }
    case "arguments":
      return { field: "args", text: "One of the arguments can't be used." }
    case "environmentName":
      return { field: "env", text: `${it} isn't a name a variable can have.` }
    case "reservedEnvironmentName":
      return { field: "env", text: `${it} is reserved for Nessa.` }
    case "environmentValue":
      return { field: "env", text: `The value of ${it} can't be used.` }
    case "environmentValueMissing":
      return { field: "env", text: `${it} has no stored value. Enter one.` }
    case "environmentNameRepeated":
      return { field: "env", text: `${it} is given twice.` }
    case "url":
      return { field: "url", text: "This address can't be used for a server." }
    case "duplicateServerId":
      return { field: "form", text: "Two servers are stored with the same id." }
    case undefined:
      return { field: "form", text: "The gateway refused this server as it is." }
  }
}

function inspectSentence(name: string, failure: Failure, state: McpServersState) {
  switch (failure.kind) {
    case "unreachable":
      return `${quoted(name)} could not be reached.`
    case "not_signed_in":
      return `${quoted(name)} refused the caller.`
    case "insufficientScope":
      return `${quoted(name)} needs a broader authorization.`
    case "sessionCollision":
      return `${quoted(name)} is already open under another session.`
    case "startFailed":
      return `${quoted(name)} couldn't be started. Check its command.`
    case "timedOut":
      return `${quoted(name)} didn't finish within ${seconds(state.limits.inspectDeadlineMs)}.`
    case "gone":
      return `${quoted(name)} stopped before it answered.`
    case "malformed":
      return `${quoted(name)} answered with something that isn't MCP.`
    case "remoteError":
      return failure.message === undefined
        ? `${quoted(name)} answered with an error.`
        : `${quoted(name)} answered with an error: ${failure.message}${failure.code === undefined ? "" : ` (${failure.code})`}`
    case "busy":
      return "Other servers are being inspected. Try again in a moment."
    case "stopping":
      return `The gateway is stopping, so ${quoted(name)} wasn't started.`
    case "auditUnavailable":
      return auditSentence(failure, "inspection", name)
    case "unanswered":
      return sentences.inspectUnanswered(name)
    default:
      return writeSentence(failure, state)
  }
}

function listSentence(failure: Failure, state: McpServersState): string {
  switch (failure.kind) {
    case "configTooLarge":
      return sentences.configFileTooLarge
    case "not_allowed":
    case "notConfigured":
    case "reservedName":
      return writeSentence(failure, state)
    case "unanswered":
    case "invalid":
    case "remoteError":
    case "auditUnavailable":
      return sentences.listFailed
    default:
      return sentences.listRefused(causes[failure.kind])
  }
}

function writeSentence(failure: Failure, state: McpServersState): string {
  switch (failure.kind) {
    case "notConfigured":
      return sentences.notConfigured
    case "reservedName":
      return sentences.reservedName(managedName(state))
    case "notFound":
      return sentences.notFound
    case "revisionConflict":
      return sentences.conflict
    case "busy":
      return sentences.busy
    case "stopping":
      return sentences.stopping
    case "configInvalid":
      return sentences.configInvalid
    case "configTooLarge":
      return sentences.configTooLarge
    case "storageUnavailable":
      return failure.applied === undefined
        ? sentences.storageUnknown
        : failure.applied
          ? sentences.notDurable("change")
          : sentences.storageUnavailable
    case "auditUnavailable":
      return auditSentence(failure, "change")
    case "not_allowed":
      return sentences.not_allowed
    case "invalid": {
      const { text } = problemAt(failure)
      return failure.server === undefined ? text : `${quoted(failure.server)}: ${text}`
    }
    case "startFailed":
    case "timedOut":
    case "gone":
    case "malformed":
    case "remoteError":
    case "unreachable":
    case "not_signed_in":
    case "insufficientScope":
    case "sessionCollision":
    case "unanswered":
      return sentences.unanswered
    case "authorizationHeld":
      return sentences.authorizationHeld
    case "storeUnavailable":
      return sentences.storeUnavailable
    case "registrationUnsupported":
      return sentences.registrationUnsupported
    case "discoveryFailed":
      return sentences.discoveryFailed
    case "authorizationIncomplete":
      return sentences.authorizationIncomplete
  }
}

export function canWrite(state: McpServersState): boolean {
  return (
    state.access === "admin" &&
    state.connection === "connected" &&
    state.pending === null &&
    state.list.phase === "listed"
  )
}

export function canInspect(state: McpServersState): boolean {
  return (
    state.access === "admin" &&
    state.connection === "connected" &&
    state.pending === null &&
    state.list.phase === "listed" &&
    state.inspection?.phase !== "running"
  )
}

export function canRemoveByName(state: McpServersState): boolean {
  return (
    state.access === "admin" &&
    state.connection === "connected" &&
    state.pending === null &&
    state.list.phase === "tooLarge" &&
    state.list.name !== ""
  )
}

const sameArgs = (a: readonly string[], b: readonly string[]) =>
  a.length === b.length && a.every((each, at) => each === b[at])

const argsOf = (form: ServerForm) => form.args.map((row) => row.value)

const sent = (row: VariableRow) => row.stored || row.name !== "" || row.value !== ""

export function namesKept(form: ServerForm, listed: ListedServer | undefined): boolean {
  if (form.editing === undefined || listed === undefined) return true
  const stored = form.env.filter((row) => row.stored).map((row) => row.name)
  return (
    form.command === listed.command &&
    sameArgs(argsOf(form), listed.args) &&
    form.env.every((row) => row.stored || !sent(row)) &&
    listed.envNames.every((name) => stored.includes(name))
  )
}

export function launchChanged(
  form: ServerForm,
  listed: ListedServer | undefined,
): boolean {
  if (form.editing === undefined || listed === undefined) return false
  return !namesKept(form, listed) || form.env.some((row) => row.stored && row.edited)
}

export function valuesWaiting(
  form: ServerForm,
  listed: ListedServer | undefined,
): "again" | "cleared" | null {
  if (!launchChanged(form, listed) || listed === undefined) return null
  const emptied = form.env.some((row) => row.stored && row.edited && row.value === "")
  const unentered = form.env.some((row) => row.stored && !row.edited)
  if (!namesKept(form, listed)) return unentered || emptied ? "again" : null
  const replaced = form.env.some((row) => row.stored && row.edited && row.value !== "")
  if (replaced && unentered) return "again"
  return emptied ? "cleared" : null
}

export function valuesNeeded(
  form: ServerForm,
  listed: ListedServer | undefined,
): boolean {
  return valuesWaiting(form, listed) !== null
}

export function commandLine(
  command: string,
  args: readonly string[],
  short = false,
): string {
  const shown = (part: string) =>
    part === "" || /[\s"]/.test(part) ? `"${part.replaceAll('"', '\\"')}"` : part
  const program = short
    ? (command.split(/[\\/]/).filter(Boolean).pop() ?? command)
    : command
  return [program, ...args].map(shown).join(" ")
}

export function formReady(form: ServerForm, listed: ListedServer | undefined): boolean {
  if (form.name.trim() === "") return false
  if (form.kind === "remote") return form.url.trim() !== ""
  return form.command.trim() !== "" && !valuesNeeded(form, listed)
}

export function authorizationLabel(server: ListedServer): string | undefined {
  const auth = server.authorization
  if (!server.url || !auth) return undefined
  if (auth.phase === "revocation_incomplete" || auth.phase === "revoking")
    return sentences.revocationIncomplete
  if (auth.scopeRequired || auth.phase === "scope_required")
    return sentences.scopeRequired
  if (auth.tokenExpired) return sentences.tokenExpired
  if (auth.refreshFailing && auth.phase === "authorization_incomplete")
    return sentences.refreshFailing
  if (auth.phase === "pending_consent") return sentences.pendingConsent
  if (auth.phase === "consent_needed") return sentences.consentNeeded
  if (auth.phase === "authorization_incomplete") return sentences.authorizationIncomplete
  return undefined
}

export function editedServer(state: McpServersState): ListedServer | undefined {
  const editing = state.form?.editing
  return editing === undefined ? undefined : server(state, editing)
}

export function storedServers(list: ServerList) {
  return {
    stored: list.servers.filter((server) => !server.managed),
    managed: list.servers.filter((server) => server.managed),
  }
}

function countIn(list: ServerList, name: string): number {
  return storedServers(list).stored.filter((each) => each.name === name).length
}

export function sharesName(state: McpServersState, name: string): boolean {
  const list = listed(state)
  return list !== undefined && countIn(list, name) > 1
}

export interface ListedRow {
  readonly id: number
  readonly server: ListedServer
}

export interface ServerGroup {
  readonly name: string
  readonly rows: readonly ListedRow[]
}

export function groupsOf(list: Extract<ListState, { phase: "listed" }>) {
  const groups: { name: string; rows: ListedRow[] }[] = []
  const managed: ListedRow[] = []
  list.list.servers.forEach((server, at) => {
    const row = { id: list.ids[at], server }
    if (server.managed) return managed.push(row)
    const group = groups.find((each) => each.name === server.name)
    if (group) group.rows.push(row)
    else groups.push({ name: server.name, rows: [row] })
  })
  return {
    groups: groups as readonly ServerGroup[],
    managed: managed as readonly ListedRow[],
  }
}

export type ServerPlace = "managed" | "remote" | "local"

export function serverPlace(server: ListedServer): ServerPlace {
  return server.managed ? "managed" : server.url ? "remote" : "local"
}

export function serverLabel(server: ListedServer): string {
  return server.managed ? "Nessa" : server.name
}

export function hostOf(url: string): string {
  try {
    return new URL(url).host || url
  } catch {
    return url
  }
}

export function rowDetail(server: ListedServer): string {
  if (server.managed) return sentences.managed
  if (server.url) return authorizationLabel(server) ?? hostOf(server.url)
  return server.envNames.length === 0
    ? sentences.local
    : `${sentences.local} · ${sentences.variables(server.envNames.length)}`
}

export function sharedRowDetail(server: ListedServer): string {
  return [
    sentences.variables(server.envNames.length),
    ...(server.enabled ? [] : [sentences.notOffered]),
  ].join(" · ")
}

export type ListStanding =
  | { readonly kind: "reading" }
  | { readonly kind: "none" }
  | { readonly kind: "unread"; readonly text: string }
  | ({ readonly kind: "read" } & ReturnType<typeof groupsOf>)

export function listStanding(state: McpServersState): ListStanding {
  if (state.access === "notAdmin") return { kind: "unread", text: sentences.notAdmin }
  const list = state.list
  switch (list.phase) {
    case "listed":
      return { kind: "read", ...groupsOf(list) }
    case "notConfigured":
      return { kind: "none" }
    case "tooLarge":
      return { kind: "unread", text: sentences.listTooLarge }
    case "failed":
      return {
        kind: "unread",
        text: state.notice?.from === "list" ? state.notice.text : sentences.listFailed,
      }
    case "loading":
      return state.connection === "unreachable"
        ? { kind: "unread", text: sentences.unreachable }
        : { kind: "reading" }
  }
}

const lineBreak = /\r\n|\r|\n/g
const trailingBreak = /(?:\r\n|\r|\n)$/

export const hasLineBreak = (value: string) => /[\r\n]/.test(value)

export const lineBreaks = (value: string) => value.match(lineBreak)?.length ?? 0

export const endsWithLineBreak = (value: string) => trailingBreak.test(value)

export const linesOf = (value: string) =>
  lineBreaks(value) - (endsWithLineBreak(value) ? 1 : 0) + 1

export function saveRequestOf(form: ServerForm, revision: string): SaveRequest {
  const renamed = form.editing !== undefined && form.editing !== form.name
  const previousName = renamed ? { previousName: form.editing } : {}
  if (form.kind === "remote") {
    return {
      revision,
      ...previousName,
      server: {
        kind: "remote",
        name: form.name,
        url: form.url,
        enabled: form.enabled,
      },
    }
  }
  return {
    revision,
    ...previousName,
    server: {
      kind: "stdio",
      name: form.name,
      command: form.command,
      args: argsOf(form),
      env: form.env.filter(sent).map((row) => ({
        name: row.name,
        value: row.stored && !row.edited ? null : row.value,
      })),
      enabled: form.enabled,
    },
  }
}

export function toggleRequestOf(server: ListedServer, revision: string): SaveRequest {
  if (server.url !== undefined) {
    return {
      revision,
      server: {
        kind: "remote",
        name: server.name,
        url: server.url,
        enabled: !server.enabled,
      },
    }
  }
  return {
    revision,
    server: {
      kind: "stdio",
      name: server.name,
      command: server.command,
      args: [...server.args],
      env: server.envNames.map((name) => ({ name, value: null })),
      enabled: !server.enabled,
    },
  }
}

function listAgain(state: McpServersState): McpServersState {
  const seq = state.seq + 1
  return { ...state, seq, pending: { kind: "list", seq } }
}

function listed(state: McpServersState): ServerList | undefined {
  return state.list.phase === "listed" ? state.list.list : undefined
}

function server(state: McpServersState, name: string): ListedServer | undefined {
  return listed(state)?.servers.find((each) => each.name === name)
}

function managedName(state: McpServersState): string | undefined {
  return listed(state)?.servers.find((each) => each.managed)?.name
}

const said = (text: string, from: Notice["from"]): Notice => ({ text, from })

function inspectionOfStored(state: McpServersState): McpServersState {
  const inspection = state.inspection
  if (!inspection || inspection.phase === "running" || !listed(state)) return state
  if (server(state, inspection.name)) return state
  return {
    ...state,
    inspection: {
      phase: "failed",
      name: inspection.name,
      text: sentences.gone(inspection.name),
    },
  }
}

const storedRow = (key: number, name: string): VariableRow => ({
  key,
  name,
  value: "",
  stored: true,
  edited: false,
  held: false,
})

function rowsOf(rows: number, args: readonly string[], envNames: readonly string[]) {
  return {
    args: args.map((value) => ({ key: ++rows, value })),
    env: envNames.map((variable) => storedRow(++rows, variable)),
    rows,
  }
}

function editForm(state: McpServersState, name: string): McpServersState {
  const found = server(state, name)
  if (!found || found.managed) return state
  const { args, env, rows } = rowsOf(state.rows, found.args, found.envNames)
  return {
    ...state,
    rows,
    notice: null,
    confirming: null,
    form: {
      editing: found.name,
      base: found,
      name: found.name,
      command: found.command,
      args,
      env,
      enabled: found.enabled,
      kind: found.url === undefined ? "stdio" : "remote",
      url: found.url ?? "",
    },
  }
}

function refilled(state: McpServersState): McpServersState {
  const form = state.form
  if (!form || form.editing === undefined || !form.base) return state
  const now = server(state, form.editing)
  if (!now || now.managed)
    return {
      ...state,
      form: null,
      notice: form.unconfirmed
        ? state.notice
        : said(sentences.formGone(form.editing), "write"),
    }
  if (sharesName(state, form.editing))
    return {
      ...state,
      form: null,
      notice: said(sentences.formShared(form.editing), "write"),
    }
  const base = form.base
  const clashes: string[] = []
  let rows = state.rows
  let { command, args, enabled, env, url } = form
  if (form.kind === "remote" && now.url !== base.url) {
    if (form.url === (base.url ?? "")) url = now.url ?? ""
  }
  if (now.command !== base.command) {
    if (form.command === base.command) command = now.command
    else if (form.command !== now.command) clashes.push("the command")
  }
  if (!sameArgs(now.args, base.args)) {
    if (sameArgs(argsOf(form), base.args)) {
      args = now.args.map((value) => ({ key: ++rows, value }))
    } else if (!sameArgs(argsOf(form), now.args)) clashes.push("the arguments")
  }
  if (now.enabled !== base.enabled) {
    if (form.enabled === base.enabled) enabled = now.enabled
    else if (form.enabled !== now.enabled) clashes.push("whether it is offered")
  }
  if (!sameArgs(now.envNames, base.envNames)) {
    let typedGone = false
    env = form.env.flatMap((row) => {
      if (!row.stored || now.envNames.includes(row.name)) return [row]
      if (!row.edited) return []
      typedGone = true
      return [{ ...row, stored: false }]
    })
    const addedThere = now.envNames.filter((name) => !base.envNames.includes(name))
    const typedBoth = addedThere.some((name) =>
      env.some((row) => !row.stored && row.name === name),
    )
    const added = addedThere
      .filter((name) => !env.some((row) => row.name === name))
      .map((name) => storedRow(++rows, name))
    env = [...env, ...added]
    if (typedGone || typedBoth) clashes.push("the variables")
  }
  const notice =
    clashes.length === 0
      ? state.notice
      : said(
          [state.notice?.text, sentences.changedThere(clashes)].filter(Boolean).join(" "),
          "write",
        )
  return {
    ...state,
    rows,
    notice,
    form: {
      ...form,
      base: now,
      command,
      args,
      enabled,
      env,
      url,
      unconfirmed: undefined,
    },
  }
}

function stillAsked(confirming: Confirming | null, list: ServerList): Confirming | null {
  if (confirming === null || confirming.count === null) return confirming
  return countIn(list, confirming.name) === confirming.count ? confirming : null
}

function idsFor(state: McpServersState, list: ServerList) {
  const before = state.list.phase === "listed" ? state.list : undefined
  const place = (server: ListedServer) => `${server.managed}:${server.name}`
  const previous = new Map<string, number[]>()
  before?.list.servers.forEach((server, at) => {
    const ids = previous.get(place(server)) ?? []
    previous.set(place(server), [...ids, before.ids[at]])
  })
  const seen = new Map<string, number>()
  let rows = state.rows
  const ids = list.servers.map((server) => {
    const k = seen.get(place(server)) ?? 0
    seen.set(place(server), k + 1)
    return previous.get(place(server))?.[k] ?? ++rows
  })
  return { ids, rows }
}

function forbidden(state: McpServersState): McpServersState {
  return {
    ...state,
    access: "notAdmin",
    pending: null,
    form: null,
    confirming: null,
    inspection: null,
    notice: null,
  }
}

function answeredList(
  state: McpServersState,
  outcome: Outcome<unknown>,
): McpServersState {
  const done = { ...state, pending: null }
  if (outcome.ok) {
    const list = outcome.value as ServerList
    const { ids, rows } = idsFor(state, list)
    return refilled(
      inspectionOfStored({
        ...done,
        rows,
        access: "admin",
        list: { phase: "listed", list, ids },
        confirming: stillAsked(state.confirming, list),
        notice: state.notice?.from === "list" ? null : state.notice,
      }),
    )
  }
  const { failure } = outcome
  if (failure.kind === "not_allowed") return forbidden(state)
  if (failure.kind === "notConfigured")
    return { ...done, list: { phase: "notConfigured" }, form: null, notice: null }
  if (failure.kind === "configTooLarge" && failure.revision !== undefined)
    return {
      ...done,
      access: "admin",
      list: {
        phase: "tooLarge",
        revision: failure.revision,
        name: state.list.phase === "tooLarge" ? state.list.name : "",
      },
      form: null,
      confirming: null,
      notice: state.notice?.from === "list" ? null : state.notice,
    }
  return {
    ...done,
    list: { phase: "failed" },
    notice: said(listSentence(failure, state), "list"),
  }
}

const unconfirmedIf = (form: ServerForm | null, unknown: boolean): ServerForm | null =>
  form && unknown ? { ...form, unconfirmed: true } : form

function authRequest(
  state: McpServersState,
  name: string,
  kind: "authorize" | "revoke",
): McpServersState {
  const list = listed(state)
  const found = server(state, name)
  if (!canWrite(state) || !list || !found?.remoteId) return state
  const seq = state.seq + 1
  return {
    ...state,
    seq,
    notice: null,
    pending: { kind, seq, id: found.remoteId, name, revision: list.revision },
  }
}

function answeredAuth(
  state: McpServersState,
  pending: Extract<PendingRequest, { kind: "authorize" | "revoke" }>,
  outcome: Outcome<unknown>,
): McpServersState {
  const done = { ...state, pending: null }
  if (!outcome.ok) {
    if (outcome.failure.kind === "not_allowed") return forbidden(state)
    return {
      ...done,
      notice: said(failureText(outcome.failure), "write"),
    }
  }
  if (pending.kind === "authorize") {
    const value = outcome.value as AuthorizeResult
    if (value.status === "pending_consent" && value.consentUrl)
      return {
        ...done,
        consent: { name: pending.name, url: value.consentUrl },
        notice: said(sentences.pendingConsent, "write"),
      }
    return listAgain({
      ...done,
      consent: null,
      notice: said(
        value.status === "not_required"
          ? sentences.authorizeNotRequired
          : sentences.authorizeReady,
        "write",
      ),
    })
  }
  const value = outcome.value as RevokeResult
  return listAgain({
    ...done,
    consent: state.consent?.name === pending.name ? null : state.consent,
    notice: said(
      value.settled ? sentences.revokeSettled : sentences.revokeIncomplete,
      "write",
    ),
  })
}

function failureText(failure: Failure): string {
  switch (failure.kind) {
    case "authorizationHeld":
      return sentences.authorizationHeld
    case "storeUnavailable":
      return sentences.storeUnavailable
    case "registrationUnsupported":
      return sentences.registrationUnsupported
    case "discoveryFailed":
      return sentences.discoveryFailed
    case "authorizationIncomplete":
      return sentences.authorizationIncomplete
    case "busy":
      return sentences.busy
    case "notFound":
      return sentences.notFound
    case "revisionConflict":
      return sentences.conflict
    default:
      return sentences.unanswered
  }
}

function answeredWrite(
  state: McpServersState,
  pending: Extract<PendingRequest, { kind: "save" | "remove" }>,
  outcome: Outcome<unknown>,
): McpServersState {
  const done = { ...state, pending: null }
  const fromForm = pending.kind === "save" && pending.toggled === undefined
  if (outcome.ok)
    return listAgain({
      ...done,
      notice: (outcome.value as WriteResult).live
        ? null
        : said(
            pending.kind === "remove"
              ? sentences.notLiveRemoved
              : sentences.notLiveSaved(fromForm ? "save" : "change"),
            "write",
          ),
      form: fromForm ? null : state.form,
      confirming: pending.kind === "remove" ? null : state.confirming,
      list: state.list.phase === "tooLarge" ? { ...state.list, name: "" } : state.list,
    })
  const { failure } = outcome
  switch (failure.kind) {
    case "not_allowed":
      return forbidden(state)
    case "notConfigured":
      return { ...done, list: { phase: "notConfigured" }, form: null, notice: null }
    case "invalid":
      return fromForm &&
        state.form &&
        (failure.server === undefined || failure.server === pending.request.server.name)
        ? {
            ...done,
            notice: null,
            form: {
              ...state.form,
              problem:
                failure.problem === "environmentValueMissing" &&
                launchChanged(state.form, editedServer(state))
                  ? { field: "env", text: sentences.valuesAgain }
                  : problemAt(failure),
            },
          }
        : { ...done, notice: said(writeSentence(failure, state), "write") }
    case "configTooLarge":
      return fromForm && state.form
        ? {
            ...done,
            notice: null,
            form: {
              ...state.form,
              problem: { field: "form", text: sentences.saveTooLarge },
            },
          }
        : {
            ...done,
            notice: said(
              pending.kind === "save"
                ? sentences.saveTooLarge
                : writeSentence(failure, state),
              "write",
            ),
          }
    case "notFound":
      return listAgain({
        ...done,
        notice: said(
          state.list.phase === "tooLarge" && pending.kind === "remove"
            ? sentences.noSuchServer(pending.request.name)
            : sentences.notFound,
          "write",
        ),
        confirming: null,
      })
    case "busy":
    case "stopping":
    case "reservedName":
      return { ...done, notice: said(writeSentence(failure, state), "write") }
    case "auditUnavailable":
      return listAgain({
        ...done,
        notice: said(writeSentence(failure, state), "write"),
        form:
          failure.applied === true && fromForm
            ? null
            : unconfirmedIf(state.form, fromForm && failure.applied === undefined),
        confirming: null,
      })
    case "authorizationHeld":
      return listAgain({
        ...done,
        notice: said(sentences.authorizationHeld, "write"),
        form: fromForm ? null : state.form,
        confirming: null,
      })
    case "storageUnavailable":
      return listAgain({
        ...done,
        notice: said(
          failure.applied === true
            ? sentences.notDurable(pending.kind)
            : writeSentence(failure, state),
          "write",
        ),
        form:
          failure.applied === true && fromForm
            ? null
            : unconfirmedIf(state.form, fromForm && failure.applied === undefined),
        confirming: null,
      })
    default:
      return listAgain({
        ...done,
        notice: said(writeSentence(failure, state), "write"),
        form: unconfirmedIf(
          state.form,
          fromForm &&
            failure.kind !== "revisionConflict" &&
            failure.kind !== "configInvalid",
        ),
        confirming: null,
      })
  }
}

function withVariable(
  state: McpServersState,
  key: number,
  change: (row: VariableRow) => VariableRow,
): McpServersState {
  if (!state.form || state.pending) return state
  return {
    ...state,
    form: {
      ...state.form,
      env: state.form.env.map((row) => (row.key === key ? change(row) : row)),
    },
  }
}

export function mcpServersReducer(
  state: McpServersState,
  event: McpServersEvent,
): McpServersState {
  switch (event.type) {
    case "connected": {
      const next: McpServersState = { ...state, connection: "connected" }
      return next.pending === null ? listAgain(next) : next
    }
    case "unreachable":
      return { ...state, connection: "unreachable" }
    case "answered": {
      const pending = state.pending
      if (pending === null || pending.seq !== event.seq) return state
      if (pending.kind === "authorize" || pending.kind === "revoke")
        return answeredAuth(state, pending, event.outcome)
      return pending.kind === "list"
        ? answeredList(state, event.outcome)
        : answeredWrite(state, pending, event.outcome)
    }
    case "retry":
      if (
        state.access === "notAdmin" ||
        state.connection !== "connected" ||
        state.pending
      )
        return state
      return listAgain({ ...state, notice: null })
    case "add":
      if (!canWrite(state)) return state
      return {
        ...state,
        notice: null,
        confirming: null,
        form: {
          name: "",
          command: "",
          args: [],
          env: [],
          enabled: true,
          kind: "stdio",
          url: "",
        },
      }
    case "edit":
      return canWrite(state) && !sharesName(state, event.name)
        ? editForm(state, event.name)
        : state
    case "change":
      if (!state.form || state.pending) return state
      return { ...state, form: { ...state.form, ...event.patch } }
    case "addArgument": {
      if (!state.form || state.pending) return state
      const row = { key: state.rows + 1, value: "" }
      const after = state.form.args.findIndex((each) => each.key === event.after)
      const args =
        after === -1
          ? [...state.form.args, row]
          : [
              ...state.form.args.slice(0, after + 1),
              row,
              ...state.form.args.slice(after + 1),
            ]
      return { ...state, rows: row.key, form: { ...state.form, args } }
    }
    case "changeArgument":
      if (!state.form || state.pending) return state
      return {
        ...state,
        form: {
          ...state.form,
          args: state.form.args.map((row) =>
            row.key === event.key ? { ...row, value: event.value } : row,
          ),
        },
      }
    case "removeArgument":
      if (!state.form || state.pending) return state
      return {
        ...state,
        form: {
          ...state.form,
          args: state.form.args.filter((row) => row.key !== event.key),
        },
      }
    case "addVariable":
      if (!state.form || state.pending) return state
      return {
        ...state,
        rows: state.rows + 1,
        form: {
          ...state.form,
          env: [
            ...state.form.env,
            {
              key: state.rows + 1,
              name: "",
              value: "",
              stored: false,
              edited: false,
              held: false,
            },
          ],
        },
      }
    case "changeVariable": {
      const { name, value } = event.patch
      return withVariable(state, event.key, (row) => ({
        ...row,
        ...(name === undefined || row.stored ? {} : { name }),
        ...(value === undefined ? {} : { value, edited: true, held: false }),
      }))
    }
    case "pasteVariable":
      return withVariable(state, event.key, (row) => ({
        ...row,
        value: event.value,
        edited: true,
        held: true,
      }))
    case "trimVariable":
      return withVariable(state, event.key, (row) =>
        row.held && endsWithLineBreak(row.value)
          ? { ...row, value: row.value.replace(trailingBreak, "") }
          : row,
      )
    case "clearVariable":
      return withVariable(state, event.key, (row) => ({
        ...row,
        value: "",
        edited: true,
        held: false,
      }))
    case "keepVariable":
      return withVariable(state, event.key, (row) =>
        row.stored ? { ...row, value: "", edited: false, held: false } : row,
      )
    case "removeVariable":
      if (!state.form || state.pending) return state
      return {
        ...state,
        form: {
          ...state.form,
          env: state.form.env.filter((row) => row.key !== event.key),
        },
      }
    case "cancelForm":
      if (state.pending) return state
      return { ...state, form: null }
    case "save": {
      const list = listed(state)
      if (
        !state.form ||
        !list ||
        !canWrite(state) ||
        !formReady(state.form, editedServer(state))
      )
        return state
      const seq = state.seq + 1
      const form = { ...state.form, problem: undefined, unconfirmed: undefined }
      return {
        ...state,
        seq,
        notice: null,
        form,
        pending: { kind: "save", seq, request: saveRequestOf(form, list.revision) },
      }
    }
    case "toggle": {
      const list = listed(state)
      const found = server(state, event.name)
      if (
        !list ||
        !found ||
        found.managed ||
        sharesName(state, found.name) ||
        !canWrite(state)
      )
        return state
      const seq = state.seq + 1
      return {
        ...state,
        seq,
        notice: null,
        pending: {
          kind: "save",
          seq,
          toggled: found.name,
          request: toggleRequestOf(found, list.revision),
        },
      }
    }
    case "askRemove": {
      const list = listed(state)
      const count = list ? countIn(list, event.name) : 0
      if (count === 0 || !canWrite(state)) return state
      return { ...state, confirming: { name: event.name, count }, notice: null }
    }
    case "cancelRemove":
      if (state.pending) return state
      return { ...state, confirming: null }
    case "changeRemoveName":
      if (state.list.phase !== "tooLarge" || state.pending) return state
      return {
        ...state,
        confirming: null,
        list: { ...state.list, name: event.name },
      }
    case "askRemoveByName":
      if (state.list.phase !== "tooLarge" || !canRemoveByName(state)) return state
      return {
        ...state,
        confirming: { name: state.list.name, count: null },
        notice: null,
      }
    case "confirmRemove": {
      const revision =
        state.list.phase === "tooLarge" ? state.list.revision : listed(state)?.revision
      const may =
        state.list.phase === "tooLarge" ? canRemoveByName(state) : canWrite(state)
      if (revision === undefined || state.confirming === null || !may) return state
      const seq = state.seq + 1
      return {
        ...state,
        seq,
        pending: {
          kind: "remove",
          seq,
          request: { revision, name: state.confirming.name },
        },
      }
    }
    case "authorize":
      return authRequest(state, event.name, "authorize")
    case "revoke":
      return authRequest(state, event.name, "revoke")
    case "inspect": {
      const found = server(state, event.name)
      if (!found || found.managed || sharesName(state, found.name) || !canInspect(state))
        return state
      const seq = state.seq + 1
      return { ...state, seq, inspection: { phase: "running", seq, name: found.name } }
    }
    case "inspected": {
      const running = state.inspection
      if (running?.phase !== "running" || running.seq !== event.seq) return state
      const { outcome } = event
      if (outcome.ok)
        return inspectionOfStored({
          ...state,
          inspection: { phase: "done", name: running.name, result: outcome.value },
        })
      if (outcome.failure.kind === "not_allowed") return forbidden(state)
      const failed: McpServersState = {
        ...state,
        inspection: {
          phase: "failed",
          name: running.name,
          text: inspectSentence(running.name, outcome.failure, state),
        },
      }
      return outcome.failure.kind === "notFound" && failed.pending === null
        ? listAgain(failed)
        : failed
    }
    case "closeInspection":
      if (state.inspection?.phase === "running") return state
      return { ...state, inspection: null }
  }
}
