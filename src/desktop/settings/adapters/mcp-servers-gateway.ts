import { MCP_SERVERS_LIMITS } from "./gateway-defaults"
import {
  McpServerKind,
  mcpServersRefusal,
  refusalCode,
  type ClientGroups,
  type ConnectionState,
  type McpInspectedTool,
  type McpInspectedUi,
  type McpServerProblemCode,
  type McpServersErrorCode,
  type McpServersCheckResult,
  type McpServersListResult,
  type McpServersRefusal,
  type McpUiCsp,
  type McpUiPermissions,
} from "@nessa/client/internal"
import type {
  Failure,
  InspectedTool,
  Inspection,
  McpServersLimits,
  Outcome,
  Problem,
  RefusalCode,
  RemoveRequest,
  AuthorizeResult,
  RevokeResult,
  SaveRequest,
  ServerList,
  WriteResult,
} from "../model/mcp-servers"

export interface McpServersClient extends Pick<ClientGroups, "plugins"> {
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

export type McpServersConnection =
  { readonly type: "connected" } | { readonly type: "unreachable" }

export interface McpServersGateway {
  readonly limits: McpServersLimits
  follow(handler: (connection: McpServersConnection) => void): () => void
  list(): Promise<Outcome<ServerList>>
  save(request: SaveRequest): Promise<Outcome<WriteResult>>
  remove(request: RemoveRequest): Promise<Outcome<WriteResult>>
  inspect(name: string): Promise<Outcome<Inspection>>
  authorize(id: string, revision: string): Promise<Outcome<AuthorizeResult>>
  revoke(id: string, revision: string): Promise<Outcome<RevokeResult>>
}

type Detailed =
  | "mcp_server_invalid"
  | "audit_unavailable"
  | "mcp_config_unavailable"
  | "mcp_server_remote_error"
  | "mcp_config_too_large"

const refusalCodes: Record<
  Exclude<McpServersErrorCode, Detailed>,
  Exclude<
    RefusalCode,
    | "invalid"
    | "auditUnavailable"
    | "storageUnavailable"
    | "remoteError"
    | "configTooLarge"
  >
> = {
  not_supported: "notConfigured",
  mcp_server_reserved_name: "reservedName",
  mcp_server_not_found: "notFound",
  mcp_config_moved: "revisionConflict",
  busy: "busy",
  mcp_server_stopping: "stopping",
  mcp_config_invalid: "configInvalid",
  mcp_server_start_failed: "startFailed",
  mcp_server_timed_out: "timedOut",
  mcp_server_gone: "gone",
  mcp_server_malformed: "malformed",
  mcp_server_unreachable: "unreachable",
  mcp_server_unauthorized: "not_signed_in",
  mcp_server_insufficient_scope: "insufficientScope",
  mcp_server_connection_collision: "sessionCollision",
  mcp_server_authorization_held: "authorizationHeld",
  unavailable: "storeUnavailable",
  mcp_server_registration_unsupported: "registrationUnsupported",
  mcp_server_discovery_failed: "discoveryFailed",
  mcp_server_authorization_incomplete: "authorizationIncomplete",
}

const causeCodes: Record<McpServersErrorCode, RefusalCode> = {
  ...refusalCodes,
  mcp_server_invalid: "invalid",
  audit_unavailable: "auditUnavailable",
  mcp_config_unavailable: "storageUnavailable",
  mcp_server_remote_error: "remoteError",
  mcp_config_too_large: "configTooLarge",
}

const problems: Record<McpServerProblemCode, Problem> = {
  too_many: "tooMany",
  duplicate_name: "duplicateName",
  name: "name",
  command: "command",
  arguments: "arguments",
  environment_name: "environmentName",
  reserved_environment_name: "reservedEnvironmentName",
  environment_value: "environmentValue",
  environment_value_missing: "environmentValueMissing",
  environment_name_repeated: "environmentNameRepeated",
  url: "url",
  duplicate_server_id: "duplicateServerId",
}

function refused(refusal: McpServersRefusal): Failure {
  switch (refusal.code) {
    case "mcp_server_invalid":
      return {
        kind: "invalid",
        ...(refusal.details
          ? {
              problem: problems[refusal.details.problem],
              ...(refusal.details.server === undefined
                ? {}
                : { server: refusal.details.server }),
              ...(refusal.details.name === undefined
                ? {}
                : { name: refusal.details.name }),
            }
          : {}),
      }
    case "audit_unavailable":
      return {
        kind: "auditUnavailable",
        ...(refusal.details
          ? {
              applied: refusal.details.applied,
              ...(refusal.details.code
                ? { cause: causeCodes[refusal.details.code] }
                : {}),
            }
          : {}),
      }
    case "mcp_config_unavailable":
      return {
        kind: "storageUnavailable",
        ...(refusal.details ? { applied: refusal.details.applied } : {}),
      }
    case "mcp_server_remote_error":
      return { kind: "remoteError", ...(refusal.details ?? {}) }
    case "mcp_config_too_large":
      return {
        kind: "configTooLarge",
        ...(refusal.details ? { revision: refusal.details.revision } : {}),
      }
    default:
      return { kind: refusalCodes[refusal.code] }
  }
}

export function failureOf(error: unknown): Failure {
  if (refusalCode(error) === "not_allowed") return { kind: "not_allowed" }
  const refusal = mcpServersRefusal(error)
  return refusal ? refused(refusal) : { kind: "unanswered" }
}

function serverList(result: McpServersListResult): ServerList {
  return {
    revision: result.revision,
    servers: result.items.map((server) => ({
      name: server.name,
      command: server.command ?? "",
      args: server.args ?? [],
      envNames: server.envNames ?? [],
      enabled: server.enabled,
      managed: server.managed,
      ...(server.url === undefined ? {} : { url: server.url }),
      ...(server.mcpServerId === undefined ? {} : { remoteId: server.mcpServerId }),
      ...(server.authorization === undefined
        ? {}
        : {
            authorization: {
              phase: server.authorization.phase,
              tokenExpired: server.authorization.tokenExpired,
              refreshFailing: server.authorization.refreshFailing,
              scopeRequired: server.authorization.scopeRequired,
            },
          }),
    })),
  }
}

const cspNames: Record<keyof McpUiCsp, string> = {
  connectDomains: "connect",
  resourceDomains: "resource",
  frameDomains: "frame",
  baseUriDomains: "base-uri",
}

const permissionNames: Record<keyof McpUiPermissions, string> = {
  camera: "camera",
  microphone: "microphone",
  geolocation: "geolocation",
  clipboardWrite: "clipboardWrite",
}

const keysOf = <K extends string>(table: Record<K, string>) => Object.keys(table) as K[]

function inspectedUi(ui: McpInspectedUi): NonNullable<InspectedTool["ui"]> {
  return {
    uri: ui.uri,
    csp: keysOf(cspNames)
      .map((key) => ({ name: cspNames[key], origins: ui.csp[key] }))
      .filter((each) => each.origins.length > 0),
    permissions: keysOf(permissionNames)
      .filter((key) => ui.permissions[key])
      .map((key) => permissionNames[key]),
  }
}

function inspectedTool(tool: McpInspectedTool): InspectedTool {
  return {
    name: tool.name,
    ...(tool.readOnlyHint === undefined ? {} : { readOnly: tool.readOnlyHint }),
    ...(tool.destructiveHint === undefined ? {} : { destructive: tool.destructiveHint }),
    ...(tool.ui ? { ui: inspectedUi(tool.ui) } : {}),
  }
}

function inspection(result: McpServersCheckResult): Inspection {
  return {
    complete: result.complete,
    ...(result.cut ? { cut: result.cut } : {}),
    tools: result.tools.map(inspectedTool),
  }
}

async function outcome<T>(run: () => Promise<T>): Promise<Outcome<T>> {
  try {
    return { ok: true, value: await run() }
  } catch (error) {
    return { ok: false, failure: failureOf(error) }
  }
}

export function mcpServersGateway(options: {
  readonly connected: () => Promise<McpServersClient>
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs?: number
}): McpServersGateway {
  const { connected, after } = options
  const retryMs = options.retryMs ?? 2_000
  const api = () => connected().then((client) => client.plugins)
  return {
    limits: MCP_SERVERS_LIMITS,
    follow(handler) {
      let stopped = false
      let off = () => {}
      let cancelRetry = () => {}
      const retry = () => {
        cancelRetry = after(retryMs, attempt)
      }
      function attempt() {
        connected().then(
          (client) => {
            if (stopped) return
            const tell = (state: ConnectionState) => {
              if (stopped) return
              if (state.status === "connected") {
                handler({ type: "connected" })
                return
              }
              handler({ type: "unreachable" })
              if (state.status === "closed") {
                off()
                retry()
              }
            }
            off = client.onConnectionStateChange(tell)
            tell(client.connectionState)
          },
          () => {
            if (stopped) return
            handler({ type: "unreachable" })
            retry()
          },
        )
      }
      attempt()
      return () => {
        stopped = true
        off()
        cancelRetry()
      }
    },
    list: () => outcome(async () => serverList(await (await api()).listMcpServers())),
    save: (request) =>
      outcome(async () => {
        const { live } = await (
          await api()
        ).saveMcpServer({
          ifRevision: request.revision,
          ...(request.previousName === undefined
            ? {}
            : { previousName: request.previousName }),
          server:
            request.server.kind === "remote"
              ? {
                  kind: McpServerKind.Remote,
                  name: request.server.name,
                  url: request.server.url,
                  enabled: request.server.enabled,
                }
              : {
                  kind: McpServerKind.Stdio,
                  name: request.server.name,
                  command: request.server.command,
                  args: [...request.server.args],
                  env: request.server.env.map(({ name, value }) => ({ name, value })),
                  enabled: request.server.enabled,
                },
        })
        return { live }
      }),
    remove: (request) =>
      outcome(async () => {
        const { live } = await (
          await api()
        ).deleteMcpServer({ ifRevision: request.revision, name: request.name })
        return { live }
      }),
    inspect: (name) =>
      outcome(async () => inspection(await (await api()).checkMcpServer({ name }))),
    authorize: (id, revision) =>
      outcome(async () => {
        const result = await (
          await api()
        ).authorizeMcpServer({ ifRevision: revision, mcpServerId: id })
        return {
          status: result.status,
          ...(result.consentUrl === undefined ? {} : { consentUrl: result.consentUrl }),
        }
      }),
    revoke: (id, revision) =>
      outcome(async () => {
        const result = await (
          await api()
        ).revokeMcpServer({ ifRevision: revision, mcpServerId: id })
        return { settled: result.settled }
      }),
  }
}
