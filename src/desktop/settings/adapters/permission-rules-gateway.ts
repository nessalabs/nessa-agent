import type { ClientGroups, PermissionRule } from "@nessa/client/internal"

export type PermissionRulesCalls = Pick<ClientGroups, "sessions" | "plugins">

export type TrustedAppsRead =
  { readonly ok: true; readonly servers: readonly string[] } | { readonly ok: false }

export type PermissionRulesRead =
  | { readonly ok: true; readonly rules: readonly PermissionRule[] }
  | { readonly ok: false }

export type PermissionRulesRevoke =
  { readonly ok: true; readonly applied: boolean } | { readonly ok: false }

export interface PermissionRulesGateway {
  read(): Promise<PermissionRulesRead>
  revoke(ruleId: string, requestId: string): Promise<PermissionRulesRevoke>
  readonly trustedApps?: {
    read(): Promise<TrustedAppsRead>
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
        return { ok: true, rules: listed.items }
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
          return { ok: true, servers: (await plugins.listTrusted()).items }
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
