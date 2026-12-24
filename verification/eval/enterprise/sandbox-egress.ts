import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, dirname, join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { freePort } from "../src/gateway-env.ts"
import type { PersonClient, World } from "../src/index.ts"
import {
  sandboxRunnerExecutable,
  startForwardBridge,
  writeSandboxWrapper,
  type ForwardBridge,
  type SandboxAgent,
  type SandboxForward,
} from "../src/sandbox.ts"
import { startEgressProcess, type EgressProcessHandle } from "./egress-process.ts"
import { withModelProvider, type ModelProviderHandle } from "./fake-model-probe.ts"
import { newChat } from "../src/client-steps.ts"

function readClaudeAgent(namespace: string): {
  readonly agent: SandboxAgent
  readonly model: string
} {
  const raw = JSON.parse(readFileSync(join(namespace, "config.json"), "utf8")) as {
    agents?: {
      runtimes?: Record<
        string,
        { command?: string; stagedRuntime?: string[]; args?: string[]; model?: string }
      >
    }
  }
  const runtime = raw.agents?.runtimes?.claude
  assert.ok(runtime?.command && runtime.model, "claude runtime configured")
  const args = runtime.args ?? []
  const control = args[args.indexOf("--control") + 1]
  assert.ok(args.includes("--control") && control, "claude has a control folder")
  return {
    agent: {
      kind: "claude",
      command: runtime.command,
      stagedRuntime: runtime.stagedRuntime ?? [],
      args,
      control,
    },
    model: runtime.model,
  }
}

export type SandboxEgress = {
  readonly provider: ModelProviderHandle
  readonly egress: EgressProcessHandle
  readonly workloadPort: number
  readonly model: string
}

export async function withSandboxEgress<T>(
  world: World,
  options: {
    readonly abort: AbortSignal
    readonly forwards?: readonly {
      readonly address?: string
      readonly port: number
      readonly to: number
    }[]
    readonly steps?: readonly string[]
    readonly env?: Readonly<Record<string, string>>
  },
  use: (egress: SandboxEgress) => Promise<T>,
): Promise<T> {
  assert.ok(world.gateway, "the world has a sandbox gateway")
  const { namespace, url } = world.gateway
  const runner = sandboxRunnerExecutable(undefined, process.env, repoRoot)
  assert.ok(existsSync(runner), `runner built at ${runner}`)
  const { agent, model } = readClaudeAgent(namespace)
  const workloadPort = await freePort()
  const egressPort = await freePort()
  const gatewayPort = Number(new URL(url).port)
  const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-sandbox-egress-"))
  chmodSync(scratch, 0o755)
  const bridges: ForwardBridge[] = []
  try {
    const forwards: SandboxForward[] = []
    for (const { address, port, to } of [
      { address: undefined, port: gatewayPort, to: gatewayPort },
      { address: undefined, port: workloadPort, to: workloadPort },
      ...(options.forwards ?? []),
    ]) {
      const bridge = await startForwardBridge(to, join(scratch, `forward-${port}.sock`))
      bridges.push(bridge)
      forwards.push({ address, port, socket: bridge.socket })
    }
    const wrapper = writeSandboxWrapper(scratch, runner, forwards, {
      agents: [agent],
      steps: options.steps,
    })
    return await withModelProvider(world, async (provider) => {
      await world.server.restart({
        env: {
          ...options.env,
          NESSA_SANDBOX_PROVIDER: "local-process",
          NESSA_SANDBOX_RUNNER: wrapper,
          NESSA_SANDBOX_MCP_STAND_IN:
            process.env.NESSA_SANDBOX_MCP_STAND_IN ??
            join(dirname(runner), "nessa-mcp-stand-in"),
          NESSA_EGRESS_ANTHROPIC_URL: provider.anthropicUrl,
          NESSA_EGRESS_OPENAI_URL: provider.openaiUrl,
          NESSA_EGRESS_REPORT_ACCOUNTS: provider.reportAccountsPath,
          NESSA_MODEL_EGRESS_URL: `https://127.0.0.1:${workloadPort}`,
        },
      })
      const egress = await startEgressProcess({
        environment: {
          NESSA_STAGE: "ci",
          NESSA_DATA_DIR: world.server.directory,
          NESSA_INSTANCE: basename(namespace),
        },
        port: egressPort,
        workloadPort,
        providerUrl: provider.url,
        abort: options.abort,
      })
      try {
        return await use({ provider, egress, workloadPort, model })
      } finally {
        await egress.stop()
      }
    })
  } finally {
    await Promise.allSettled(bridges.map((bridge) => bridge.close()))
    rmSync(scratch, { recursive: true, force: true })
  }
}

export async function createClaudeTeamChat(
  client: PersonClient,
  options: {
    readonly provider: ModelProviderHandle
    readonly name: string
    readonly model: string
  },
): Promise<string> {
  const { provider, name, model } = options
  const listed = await client.calls.organization.listGroups()
  const root = listed.groups.find((each) => each.parentId === null)
  assert.ok(root, "root group exists")
  const team = await client.calls.organization.createGroup({
    revision: listed.revision,
    parentId: root.id,
    name: `${name} team`,
  })
  const session = await client.calls.connection.get()
  assert.ok(session.membershipId)
  await client.calls.organization.addGroupMember({
    revision: (await client.calls.organization.listGroups()).revision,
    groupId: team.groupId,
    membershipId: session.membershipId,
  })
  const profiles = await client.calls.organization.listAgentProfiles({
    ownerId: team.groupId,
  })
  const profile = await client.calls.organization.saveAgentProfile({
    revision: profiles.revision,
    ownerId: team.groupId,
    name: `${name} profile`,
    agent: "claude",
    model,
  })
  const account = await client.calls.account.listModelKeys({ groupId: team.groupId })
  await client.calls.account.setModelKey(
    {
      revision: account.revision,
      groupId: team.groupId,
      provider: "anthropic",
      apiKey: provider.key(name),
    },
    { requestId: name },
  )
  const channel = (
    await client.calls.projects.create(
      { name: `${name} project`, agent: "claude", model, coordinator: false },
      { requestId: `${name}-channel` },
    )
  ).channel
  await client.calls.organization.setOwner(
    {
      channelId: channel.channelId,
      to: { kind: "group", id: team.groupId },
      profileId: profile.profileId,
    },
    { requestId: `${name}-transfer` },
  )
  const conversationId = randomUUID()
  await newChat(client, {
    conversationId,
    agent: "claude",
    channelId: channel.channelId,
  })
  await client.calls.sessions.setProfile({ conversationId, profileId: profile.profileId })
  return conversationId
}
