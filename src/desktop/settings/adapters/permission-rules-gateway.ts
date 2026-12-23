import type { ClientGroups, PermissionRule } from "@nessa/client/internal"

export type PermissionRulesCalls = Pick<ClientGroups, "sessions" | "plugins">

/** The apps the person always allows, or the word that they could not be read. */
export type TrustedAppsRead =
  { readonly ok: true; readonly servers: readonly string[] } | { readonly ok: false }

/** A read, or the word that it could not be done. */
export type PermissionRulesRead =
  | { readonly ok: true; readonly rules: readonly PermissionRule[] }
  | { readonly ok: false }

/** A revoke, or the word that it could not be done. */
export type PermissionRulesRevoke =
  { readonly ok: true; readonly applied: boolean } | { readonly ok: false }

/** The remembered rules, as Settings › Access lists and revokes them. */
export interface PermissionRulesGateway {
  /** The stored rules. A refusal leaves the list unread. */
  read(): Promise<PermissionRulesRead>
  /**
   * Delete `ruleId`. `requestId` names this attempt. `applied` is false when
   * no rule had that id.
   */
  revoke(ruleId: string, requestId: string): Promise<PermissionRulesRevoke>
  /**
   * The apps answered "Always allow this app", by server. Absent where the
   * window cannot list them.
   */
  readonly trustedApps?: {
    read(): Promise<TrustedAppsRead>
    /** Stop always allowing `server`'s app; `applied` is false when it was not. */
    untrust(server: string, requestId: string): Promise<PermissionRulesRevoke>
  }
}

export function permissionRulesGateway(options: {
  connected: () => Promise<PermissionRulesCalls>
  newId: () => string
}): PermissionRulesGateway {
  return {
    read: async () => {
      try {
        const { sessions } = await options.connected()
        const listed = await sessions.listPermissionRules({
          requestId: options.newId(),
        })
        return { ok: true, rules: listed.rules }
      } catch {
        return { ok: false }
      }
    },
    revoke: async (ruleId, requestId) => {
      try {
        const { sessions } = await options.connected()
        const result = await sessions.revokePermissionRule({ ruleId }, { requestId })
        return { ok: true, applied: result.applied }
      } catch {
        return { ok: false }
      }
    },
    trustedApps: {
      read: async () => {
        try {
          const { plugins } = await options.connected()
          return { ok: true, servers: (await plugins.listTrusted()).servers }
        } catch {
          return { ok: false }
        }
      },
      untrust: async (server, requestId) => {
        try {
          const { plugins } = await options.connected()
          const { applied } = await plugins.revokeTrust({ server }, { requestId })
          return { ok: true, applied }
        } catch {
          return { ok: false }
        }
      },
    },
  }
}
