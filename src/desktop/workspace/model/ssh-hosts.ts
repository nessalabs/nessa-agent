import type { GatewayConnectionState } from "./gateway-id"

export type SshHostAction = "add" | "update" | "remove"

export interface HostListing {
  readonly name: string
  readonly resolves?: string
}

export interface SshRegistration {
  readonly remoteGatewayId: string
  readonly sshAlias: string
  readonly gatewayId: string
  readonly buildVersion: string
  readonly localPort: number
}

export type SshForwardPhase =
  | "idle"
  | "starting"
  | "up"
  | "lost"
  | "backoff"
  | "needsAuth"
  | "unreachable"
  | "removing"
  | "removed"

export interface SshForwardView {
  readonly forward: number
  readonly seq: number
  readonly gatewayId: string
  readonly sshAlias: string
  readonly port: number
  readonly phase: SshForwardPhase
  readonly generation: number
  readonly fails: number
  readonly detail: string | null
}

export type SshHostRun =
  | { readonly kind: "running"; readonly action: SshHostAction }
  | {
      readonly kind: "failed"
      readonly action: SshHostAction | "open"
      readonly code: string
      readonly detail: string
    }

export interface SshHostRefusal {
  readonly code: string
  readonly text: string
}

export type SshHostButton = "add" | "addAgain" | "update" | "open" | "retry" | "remove"

export type SshHostState =
  | "notAdded"
  | "busy"
  | "connecting"
  | "connected"
  | "needsAuth"
  | "unreachable"
  | "refused"

export interface SshHostRow {
  readonly alias: string
  readonly added: boolean
  readonly state: SshHostState
  readonly said: string
  readonly resolves?: string
  readonly version?: string
  readonly gatewayId?: string
  readonly detail: string
  readonly command?: string
  readonly afterSignIn?: SshHostButton
  readonly buttons: readonly SshHostButton[]
  readonly updateTo?: string
  readonly busy?: SshHostAction
}

export function newerForward(
  held: SshForwardView | undefined,
  incoming: SshForwardView,
): SshForwardView {
  if (!held || held.gatewayId !== incoming.gatewayId) return incoming
  if (incoming.forward !== held.forward)
    return incoming.forward > held.forward ? incoming : held
  return incoming.seq > held.seq ? incoming : held
}

export function heldForwards(
  reports: ReadonlyMap<string, SshForwardView>,
  answer: readonly SshForwardView[],
): Map<string, SshForwardView> {
  const next = new Map<string, SshForwardView>()
  for (const view of answer) {
    next.set(view.gatewayId, newerForward(reports.get(view.gatewayId), view))
  }
  return next
}

export function olderVersion(version: string, than: string): boolean {
  const parse = (text: string) => {
    const [core = "", pre] = text.trim().replace(/^v/, "").split("-", 2)
    const parts = core.split(".").map((part) => Number.parseInt(part, 10))
    return { parts, pre }
  }
  const a = parse(version)
  const b = parse(than)
  if (a.parts.some(Number.isNaN) || b.parts.some(Number.isNaN)) return false
  for (let index = 0; index < Math.max(a.parts.length, b.parts.length); index += 1) {
    const left = a.parts[index] ?? 0
    const right = b.parts[index] ?? 0
    if (left !== right) return left < right
  }
  if (a.pre !== undefined && b.pre === undefined) return true
  if (a.pre === undefined || b.pre === undefined) return false
  return a.pre < b.pre
}

const busyWords: Record<SshHostAction, (alias: string, version?: string) => string> = {
  add: () => "Installing Nessa…",
  update: (_alias, version) => (version ? `Updating to ${version}…` : "Updating…"),
  remove: () => "Removing…",
}

const failedTitles: Record<SshHostAction | "open", (alias: string) => string> = {
  open: (alias) => `Couldn’t open ${alias}`,
  add: (alias) => `Couldn’t add ${alias}`,
  update: (alias) => `Couldn’t update ${alias}`,
  remove: (alias) => `Couldn’t remove ${alias}`,
}

export const refusalWords: Readonly<Record<string, string>> = {
  unsupported_platform: "Not supported",
  needs_interactive_auth: "Needs sign-in",
  ssh_failed: "Could not reach it",
  forwarding_disabled: "Forwarding is off there",
  bundle_unavailable: "No Nessa build for it",
}

export interface SshHostFailure {
  readonly alias: string
  readonly action: SshHostAction | "open"
  readonly code: string
  readonly detail: string
}

export function failureKey(alias: string, action: SshHostAction | "open"): string {
  return `ssh-host:${alias}:${action}`
}

export function failureNote(failure: SshHostFailure): {
  readonly key: string
  readonly title: string
  readonly body?: string
  readonly details: string
} {
  return {
    key: failureKey(failure.alias, failure.action),
    title: failedTitles[failure.action](failure.alias),
    ...(Object.hasOwn(refusalWords, failure.code)
      ? { body: `${refusalWords[failure.code]}.` }
      : {}),
    details: failure.detail,
  }
}

const stateWords: Record<Exclude<SshHostState, "busy">, string> = {
  notAdded: "Not added",
  connecting: "Connecting…",
  connected: "Connected",
  needsAuth: "Needs sign-in",
  unreachable: "Unreachable",
  refused: "Needs adding again",
}

export function shellWord(word: string): string {
  return /^[A-Za-z0-9._@%+=:,/-]+$/.test(word)
    ? word
    : `'${word.replaceAll("'", `'\\''`)}'`
}

function sshCommand(name: string): string {
  return name.startsWith("-") ? `ssh -- ${shellWord(name)}` : `ssh ${shellWord(name)}`
}

export interface SshHostRowsInput {
  readonly listing: readonly HostListing[]
  readonly registrations: readonly SshRegistration[]
  readonly forwards: ReadonlyMap<string, SshForwardView>
  readonly statuses: ReadonlyMap<string, GatewayConnectionState>
  readonly runs: ReadonlyMap<string, SshHostRun>
  readonly appVersion?: string
}

function joined(...parts: (string | undefined)[]): string {
  return parts.filter((part): part is string => Boolean(part)).join(" · ")
}

function rowOf(
  host: HostListing,
  gateway: SshRegistration | undefined,
  input: SshHostRowsInput,
): SshHostRow {
  const run = input.runs.get(host.name)
  const where = host.resolves
  const known = {
    ...(where ? { resolves: where } : {}),
    ...(gateway ? { version: gateway.buildVersion } : {}),
  }
  if (run?.kind === "running") {
    return {
      ...known,
      alias: host.name,
      added: Boolean(gateway),
      state: "busy",
      said: busyWords[run.action](host.name, input.appVersion),
      gatewayId: gateway?.gatewayId,
      detail: joined(where, busyWords[run.action](host.name, input.appVersion)),
      buttons: [],
      busy: run.action,
    }
  }
  if (!gateway) {
    return {
      ...known,
      alias: host.name,
      added: false,
      state: "notAdded",
      said: stateWords.notAdded,
      detail: joined(where),
      ...(run?.kind === "failed" && run.code === "needs_interactive_auth"
        ? { command: sshCommand(host.name), afterSignIn: "add" as const }
        : {}),
      buttons: ["add"],
    }
  }
  const base = {
    ...known,
    alias: host.name,
    added: true,
    gatewayId: gateway.gatewayId,
  }
  const status = input.statuses.get(gateway.gatewayId)
  if (status === "auth-refused" || status === "refused") {
    return {
      ...base,
      state: "refused",
      said: stateWords.refused,
      detail: joined(
        where,
        status === "refused"
          ? "Another Nessa answers there now. Add it again."
          : "Nessa there was reinstalled and no longer knows this Mac. Add it again.",
      ),
      buttons: ["addAgain", "remove"],
    }
  }
  const forward = input.forwards.get(gateway.gatewayId)
  if (forward?.phase === "needsAuth") {
    return {
      ...base,
      state: "needsAuth",
      said: stateWords.needsAuth,
      detail: joined(where, "Needs you to sign in"),
      command: sshCommand(host.name),
      afterSignIn: "retry",
      buttons: ["retry", "remove"],
    }
  }
  if (forward?.phase === "unreachable") {
    return {
      ...base,
      state: "unreachable",
      said: stateWords.unreachable,
      detail: joined(where, `Not reachable after ${forward.fails} tries`),
      buttons: ["retry", "remove"],
    }
  }
  if (forward?.phase === "up" && status === "connected") {
    const updateTo =
      input.appVersion && olderVersion(gateway.buildVersion, input.appVersion)
        ? input.appVersion
        : undefined
    return {
      ...base,
      state: "connected",
      said: stateWords.connected,
      detail: joined(
        where,
        "Connected",
        updateTo
          ? `Nessa ${gateway.buildVersion}, ${updateTo} is out`
          : `Nessa ${gateway.buildVersion}`,
      ),
      buttons: updateTo ? ["update", "open", "remove"] : ["open", "remove"],
      ...(updateTo ? { updateTo } : {}),
    }
  }
  return {
    ...base,
    state: "connecting",
    said: stateWords.connecting,
    detail: joined(where, "Connecting…"),
    buttons: ["remove"],
  }
}

export function sshHostRows(input: SshHostRowsInput): readonly SshHostRow[] {
  const added = new Map(input.registrations.map((each) => [each.sshAlias, each]))
  const named = new Set(input.listing.map((host) => host.name))
  return [
    ...input.listing.map((host) => rowOf(host, added.get(host.name), input)),
    ...input.registrations
      .filter((each) => !named.has(each.sshAlias))
      .map((each) => rowOf({ name: each.sshAlias }, each, input)),
  ]
}

export function readHostListing(receipt: unknown): readonly HostListing[] {
  if (typeof receipt !== "object" || receipt === null) return []
  const hosts = (receipt as { hosts?: unknown }).hosts
  if (!Array.isArray(hosts)) return []
  const listed: HostListing[] = []
  for (const host of hosts) {
    if (typeof host !== "object" || host === null) continue
    const { name, resolves } = host as Record<string, unknown>
    if (typeof name !== "string" || name === "") continue
    listed.push(
      typeof resolves === "string" && resolves !== "" ? { name, resolves } : { name },
    )
  }
  return listed
}

export function refusalOf(receipt: unknown): SshHostRefusal | undefined {
  if (typeof receipt !== "object" || receipt === null)
    return { code: "no_answer", text: "No answer" }
  const body = receipt as Record<string, unknown>
  if (body.ok === true) return undefined
  const detail =
    typeof body.detail === "string" && body.detail !== "" ? body.detail : undefined
  const advice =
    typeof body.advice === "string" && body.advice !== "" ? body.advice : undefined
  const refusal = typeof body.refusal === "string" ? body.refusal : "refused"
  return { code: refusal, text: detail ?? advice ?? refusal }
}
