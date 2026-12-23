/**
 * Model: `docs/state/tla/services/desktop/workspace/OutsideAppKeys.tla`.
 * Every issue carries the dialog's version. An answer for a dialog closed or
 * opened again since changes nothing here; its key is listed by the next
 * read. Only the first answer to a request carries the secret, and it is
 * shown once: closing the dialog forgets it.
 */
/** A gateway grant, as the gateway's credential calls take it. */
export interface KeyGrant {
  readonly action: string
  readonly resource: { readonly organizationId: string; readonly id: string }
}

/** The parts of a listed gateway credential that make an outside key. */
export interface ListedCredential {
  readonly id: string
  readonly principalId: string
  readonly revokedAt: number | null
  readonly issuedAt: number
  readonly grants: readonly { readonly action: string }[]
}

/** What a key may do. Each is a fixed set of gateway grants. */
export type OutsideScope = "health" | "chats"

export const OUTSIDE_SCOPES: readonly OutsideScope[] = ["health", "chats"]

const ACTIONS: Record<OutsideScope, readonly string[]> = {
  health: ["machines.read", "agents.read"],
  chats: [
    "agents.read",
    "artifacts.read",
    "docs.read",
    "machines.read",
    "plugins.read",
    "records.read",
    "sessions.history",
    "voice.read",
    "agents.change",
    "artifacts.change",
    "docs.change",
    "issues.change",
    "issues.read",
    "organization.change",
    "organization.read",
    "organization.visit",
    "plugins.change",
    "projects.change",
    "projects.read",
    "records.change",
    "sessions.change",
    "sessions.read",
    "sharing.change",
    "sharing.read",
    "voice.change",
    "window.change",
    "window.read",
  ],
}

/** Principals of outside keys start with this; nothing else does. */
export const OUTSIDE_PRINCIPAL = "outside-app:"

export const MAX_NAME_CHARS = 60

/** A name as kept: control characters become spaces, trimmed, clipped. */
export function cleanName(name: string): string {
  return Array.from(name.replace(/\p{Cc}/gu, " ").trim())
    .slice(0, MAX_NAME_CHARS)
    .join("")
    .trim()
}

const bytes = (text: string) => new TextEncoder().encode(text).length

/**
 * The principal a new key authenticates: its request's id and its name,
 * the name clipped so the whole id fits `maxBytes`, the limit the gateway
 * publishes for a principal id.
 */
export function outsidePrincipal(id: string, name: string, maxBytes: number): string {
  const head = `${OUTSIDE_PRINCIPAL}${id}:`
  let budget = maxBytes - bytes(head)
  const kept: string[] = []
  for (const char of cleanName(name)) {
    budget -= bytes(char)
    if (budget < 0) break
    kept.push(char)
  }
  return `${head}${kept.join("").trim()}`
}

export function isOutsidePrincipal(principalId: string): boolean {
  return principalId.startsWith(OUTSIDE_PRINCIPAL)
}

export function grantsFor(
  scope: OutsideScope,
  organizationId: string,
  gatewayId: string,
): KeyGrant[] {
  return ACTIONS[scope].map((action) => ({
    action,
    resource: { organizationId, id: gatewayId },
  }))
}

/** A key as Settings lists it. */
export interface OutsideKey {
  readonly credentialId: string
  readonly name: string
  readonly scope: OutsideScope | "other" | "outdated"
  readonly issuedAt: number
}

/** The live outside keys in a credential list, newest first. */
export function outsideKeysOf(
  credentials: readonly ListedCredential[],
  outdated: ReadonlySet<string>,
): OutsideKey[] {
  return credentials
    .filter(
      (credential) =>
        credential.revokedAt === null && isOutsidePrincipal(credential.principalId),
    )
    .map((credential): OutsideKey => {
      const rest = credential.principalId.slice(OUTSIDE_PRINCIPAL.length)
      const at = rest.indexOf(":")
      const actions = credential.grants
        .map((grant) => grant.action)
        .sort()
        .join(" ")
      const scope = outdated.has(credential.id)
        ? "outdated"
        : (OUTSIDE_SCOPES.find(
            (each) => [...ACTIONS[each]].sort().join(" ") === actions,
          ) ?? "other")
      return {
        credentialId: credential.id,
        name: at < 0 ? "" : rest.slice(at + 1),
        scope,
        issuedAt: credential.issuedAt,
      }
    })
    .sort(
      (a, b) => b.issuedAt - a.issuedAt || a.credentialId.localeCompare(b.credentialId),
    )
}

/** The dialog that makes a key. */
export type KeyDialog =
  | { readonly phase: "closed"; readonly version: number }
  | {
      readonly phase: "naming"
      readonly version: number
      readonly name: string
      readonly scope: OutsideScope
      readonly failure?: string
      /** The last request, kept so Make again retries it rather than making a second key. */
      readonly requestId?: string
    }
  | {
      readonly phase: "issuing"
      readonly version: number
      readonly name: string
      readonly scope: OutsideScope
      readonly requestId: string
    }
  | {
      readonly phase: "showing"
      readonly version: number
      readonly name: string
      /** Absent when the gateway had already answered this request once. */
      readonly secret?: string
    }

export type KeyDialogEvent =
  | { readonly type: "open" }
  | { readonly type: "close" }
  | { readonly type: "named"; readonly name: string }
  | { readonly type: "scoped"; readonly scope: OutsideScope }
  | { readonly type: "make"; readonly requestId: string }
  | {
      readonly type: "issued"
      readonly version: number
      readonly requestId: string
      readonly secret?: string
    }
  | {
      readonly type: "refused"
      readonly version: number
      readonly requestId: string
      readonly words: string
    }

export const closedDialog: KeyDialog = { phase: "closed", version: 0 }

export function keyDialog(state: KeyDialog, event: KeyDialogEvent): KeyDialog {
  switch (event.type) {
    case "open":
      return state.phase === "closed"
        ? { phase: "naming", version: state.version + 1, name: "", scope: "health" }
        : state
    case "close":
      return state.phase === "closed"
        ? state
        : { phase: "closed", version: state.version + 1 }
    case "named":
      return state.phase === "naming"
        ? {
            phase: "naming",
            version: state.version,
            name: event.name,
            scope: state.scope,
          }
        : state
    case "scoped":
      return state.phase === "naming"
        ? {
            phase: "naming",
            version: state.version,
            name: state.name,
            scope: event.scope,
          }
        : state
    case "make":
      if (state.phase !== "naming" || cleanName(state.name) === "") return state
      return {
        phase: "issuing",
        version: state.version,
        name: cleanName(state.name),
        scope: state.scope,
        requestId: state.requestId ?? event.requestId,
      }
    case "issued":
      if (!current(state, event)) return state
      return {
        phase: "showing",
        version: state.version,
        name: state.name,
        ...(event.secret === undefined ? {} : { secret: event.secret }),
      }
    case "refused":
      if (!current(state, event)) return state
      return {
        phase: "naming",
        version: state.version,
        name: state.name,
        scope: state.scope,
        failure: event.words,
        requestId: state.requestId,
      }
  }
}

function current(
  state: KeyDialog,
  event: { readonly version: number; readonly requestId: string },
): state is Extract<KeyDialog, { phase: "issuing" }> {
  return (
    state.phase === "issuing" &&
    state.version === event.version &&
    state.requestId === event.requestId
  )
}
