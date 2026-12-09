import { existsSync, mkdirSync, rmSync } from "node:fs"
import { dirname, join } from "node:path"
import type {
  HarnessVariant,
  PersonRole,
  ProcessContext,
  RecordRow,
  RecordSource,
} from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import type { LocalGatewayOptions } from "./gateway.ts"
import {
  appTokenOf,
  EVAL_BUILD_COMMAND,
  freePort,
  gatewayEnvironment,
  gatewayExecutable,
  keptByGateway,
  provisionOwner,
  STOP_GRACE_MS,
  writeAgentConfig,
} from "./gateway-env.ts"
import { healthRecords, waitHealthy } from "./gateway-health.ts"
import {
  startHostedOidc,
  type HostedIdentityProvider,
  type HostedProviderKind,
} from "./hosted-oidc.ts"
import { displayNameOf, loadClient, principalOf } from "./person.ts"
import { mergeRecordSources } from "./records.ts"
import { realTimer, type Timer } from "./time.ts"

export type { HostedIdentityProvider } from "./hosted-oidc.ts"

export const HOSTED_IDENTITY_RECORD = "hosted.identity"
export const HOSTED_DIRECTORY_RECORD = "hosted.directory"
const DIRECTORY_SYNC_MS = 15_000
const SIGN_IN_CALLBACK = "http://127.0.0.1:9/callback"

export type HostedGatewayOptions = LocalGatewayOptions & {
  readonly provider?: HostedProviderKind
  readonly ttl?: number
  readonly organization?: boolean
  readonly groupsClaim?: string
  readonly pageSize?: number
  readonly timer?: Timer
  readonly onIdp?: (idp: HostedIdentityProvider) => void
}

export type HostedIdentityRow = {
  readonly status: number
  readonly issuer?: string
  readonly clientId?: string
  readonly organizationId?: string
}

export type HostedDirectoryRow = {
  readonly provider: HostedProviderKind
  readonly issuer: string
  readonly members: readonly { readonly userId: string; readonly role: string }[]
  readonly asked: {
    readonly events: number
    readonly memberships: number
    readonly users: number
    readonly token: number
  }
}

export function hostedRecords(url: string, idp: HostedIdentityProvider): RecordSource {
  return {
    records: [HOSTED_IDENTITY_RECORD, HOSTED_DIRECTORY_RECORD],
    async rows(record): Promise<readonly RecordRow[]> {
      if (record === HOSTED_IDENTITY_RECORD) {
        try {
          const response = await fetch(`${url}/.well-known/nessa-identity`)
          if (!response.ok)
            return [
              {
                record: HOSTED_IDENTITY_RECORD,
                key: [0],
                value: { status: response.status } satisfies HostedIdentityRow,
              },
            ]
          const body = (await response.json()) as {
            issuer?: unknown
            clientId?: unknown
            authorizeParameters?: unknown
          }
          const params = Array.isArray(body.authorizeParameters)
            ? (body.authorizeParameters as readonly { name?: unknown; value?: unknown }[])
            : []
          const org = params.find((each) => each.name === "organization_id")
          const value: HostedIdentityRow = {
            status: response.status,
            ...(typeof body.issuer === "string" ? { issuer: body.issuer } : {}),
            ...(typeof body.clientId === "string" ? { clientId: body.clientId } : {}),
            ...(typeof org?.value === "string" ? { organizationId: org.value } : {}),
          }
          return [{ record: HOSTED_IDENTITY_RECORD, key: [0], value }]
        } catch {
          return [
            {
              record: HOSTED_IDENTITY_RECORD,
              key: [0],
              value: { status: 0 } satisfies HostedIdentityRow,
            },
          ]
        }
      }
      if (record === HOSTED_DIRECTORY_RECORD) {
        const value: HostedDirectoryRow = {
          provider: idp.provider,
          issuer: idp.issuer,
          members: idp
            .activeMembers()
            .map((each) => ({ userId: each.user_id, role: each.role.slug }))
            .sort((a, b) => a.userId.localeCompare(b.userId)),
          asked: {
            events: idp.asked.events,
            memberships: idp.asked.memberships,
            users: idp.asked.users,
            token: idp.asked.token,
          },
        }
        return [{ record: HOSTED_DIRECTORY_RECORD, key: [0], value }]
      }
      return []
    },
  }
}

export async function waitForDirectorySync(
  idp: HostedIdentityProvider,
  timer: Timer,
  timeoutMs: number = DIRECTORY_SYNC_MS,
): Promise<void> {
  if (idp.provider !== "workos") return
  const from = idp.asked.events
  const deadline = timer.now() + timeoutMs
  while (idp.asked.events < from + 2) {
    if (timer.now() > deadline)
      throw new Error(
        `the hosted gateway did not sync the provider directory within ${timeoutMs} ms`,
      )
    await timer.sleep(50)
  }
}

export async function hostedSignInToken(
  gatewayUrl: string,
  userId: string,
  timer: Timer,
): Promise<string> {
  const { HostedSignIn } = await loadClient()
  const signIn = await HostedSignIn.forGateway(gatewayUrl, {
    now: () => (timer.wallNow ? timer.wallNow() : timer.now()),
  })
  if (!signIn) throw new Error("the hosted gateway does not describe a hosted sign-in")
  const pending = await signIn.begin(SIGN_IN_CALLBACK)
  const authorize = new URL(pending.url)
  authorize.searchParams.set("login_hint", userId)
  const approved = await fetch(authorize, { redirect: "manual" })
  const location = approved.headers.get("location")
  if (approved.status !== 302 || !location)
    throw new Error(`the hosted identity provider answered ${approved.status}`)
  await pending.complete(location)
  const tokens = await signIn.tokens()
  if (!tokens?.token) throw new Error(`hosted sign-in returned no token for ${userId}`)
  return tokens.token
}

export function hosted(options: HostedGatewayOptions = {}): HarnessVariant {
  return {
    name: "hosted",
    provides: ["world.hosted", "world.local", "records.read", "fault.kill", "clock.real"],
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: false,
      hasPostgres: false,
    },
    async prepare(context: ProcessContext) {
      const host = options.host ?? process.env
      const timer = options.timer ?? realTimer()
      const executable = gatewayExecutable(
        options.executable,
        host,
        repoRoot,
        context.build,
      )
      if (!existsSync(executable))
        throw new Error(
          context.build === "eval"
            ? `build the eval binary first (${EVAL_BUILD_COMMAND}), or set NESSA_EVAL_BINARY`
            : "build the gateway first (cargo build -p nessa-server), or set MCP_LIVE_NESSA",
        )
      const directory = join(dirname(context.controlDir), "gateway")
      mkdirSync(directory, { mode: 0o700 })
      const idp = await startHostedOidc({
        provider: options.provider,
        ttl: options.ttl,
        organization: options.organization,
        groupsClaim: options.groupsClaim,
        pageSize: options.pageSize,
        timer,
      })
      options.onIdp?.(idp)
      const dispose = async () => {
        try {
          await idp.close()
        } finally {
          rmSync(directory, { recursive: true, force: true })
        }
      }
      try {
        const port = await freePort()
        const env = gatewayEnvironment(
          {
            environment: {
              ...idp.environment(),
              ...options.environment,
              NESSA_EVAL_CONTROL: context.controlDir,
            },
            port,
            instance: options.instance ?? "eval-hosted",
          },
          directory,
          host,
        )
        const ownerTokenFile = provisionOwner(executable, env, directory, context.run)
        const namespace = join(
          directory,
          env.NESSA_STAGE,
          "instances",
          env.NESSA_INSTANCE,
        )
        const appTokenFile = appTokenOf(namespace)
        if (context.agents !== undefined && context.agents.length > 0)
          writeAgentConfig(
            join(namespace, "config.json"),
            join(directory, "workspace"),
            context.agents,
            repoRoot,
          )
        const url = `http://127.0.0.1:${port}`
        return {
          gateway: { url, ownerTokenFile, appTokenFile, directory, namespace },
          records: mergeRecordSources([healthRecords(url), hostedRecords(url, idp)]),
          command: { process: "gateway", executable, env },
          async issuePerson(
            name: string,
            role: Exclude<PersonRole, "owner">,
            gatewayUrl: string,
          ) {
            const userId = principalOf(name)
            idp.person(userId, { name: displayNameOf(name) })
            idp.member(userId, role)
            await waitForDirectorySync(idp, timer)
            const secret = await hostedSignInToken(gatewayUrl, userId, timer)
            return { secret }
          },
          dispose,
          processes: [
            {
              name: "gateway",
              needs: [],
              command: executable,
              args: [
                "server",
                ...(context.webWindow === undefined ? [] : ["--web", context.webWindow]),
                ...(options.serverArgs ?? []),
              ],
              env,
              startTimeoutMs: 60_000,
              acknowledges: context.build === "eval",
              graceMs: STOP_GRACE_MS,
              leaves: () => keptByGateway(directory),
              ready: (_child, abort) => waitHealthy(url, abort),
            },
          ],
        }
      } catch (error) {
        await dispose()
        throw error
      }
    },
  }
}
