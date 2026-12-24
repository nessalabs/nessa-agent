import assert from "node:assert/strict"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { CheckContext } from "../src/api.ts"
import { sendText } from "../src/client-steps.ts"
import { systemProcesses } from "../src/process.ts"
import { replyText, seedConversation, waitForTurn } from "../turns/turns.ts"
import { pretendBoxCloud, type PretendBoxCloud } from "./pretend-box-cloud.ts"

export const TOLD = "Told: "
export const AWAY_WORK = { access: "auto", agent: "claude", message: "do the work" }

export const agentTool = (tool: string, save: string, args: object) => ({
  do: "tool",
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export function filesWith(folder: string, text: string): string[] {
  const found: string[] = []
  for (const entry of readdirSync(folder, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue
    const file = join(entry.parentPath, entry.name)
    if (existsSync(file) && readFileSync(file).includes(text)) found.push(file)
  }
  return found
}

export async function withOtherMachines(
  context: CheckContext,
  run: (there: Awaited<ReturnType<typeof chatOn>>) => Promise<void>,
) {
  assert.ok(context.world.gateway)
  const cloud = pretendBoxCloud(context.world.gateway.namespace)
  try {
    await run(await chatOn(cloud, context))
  } finally {
    await cloud.close()
  }
}

async function chatOn(cloud: PretendBoxCloud, context: CheckContext) {
  return {
    ...(await chatWith(context, cloud.environment, { machineIdleSeconds: 2 })),
    cloud,
  }
}

export async function chatWith(
  { world, people, abort }: CheckContext,
  environment: Readonly<Record<string, string>>,
  subagents: { readonly machineIdleSeconds: number; readonly maxMachines?: number },
) {
  assert.ok(world.gateway)
  const project = join(world.gateway.directory, "workspace")
  const git = (...args: string[]) => {
    const ran = systemProcesses().run(
      "git",
      ["-C", project, "-c", "user.name=T", "-c", "user.email=t@example.com", ...args],
      { PATH: process.env.PATH ?? "" },
      `eval-away-thread-${process.pid}`,
    )
    assert.equal(ran.status, 0, ran.stderr)
    return ran.stdout.trim()
  }
  git("init", "-q", "-b", "main")
  writeFileSync(join(project, "kept.txt"), "as committed\n")
  git("add", "-A")
  git("commit", "-qm", "First")
  writeFileSync(join(project, "kept.txt"), "not committed\n")

  const configPath = join(world.gateway.namespace, "config.json")
  writeFileSync(
    configPath,
    JSON.stringify({
      ...JSON.parse(readFileSync(configPath, "utf8")),
      subagents,
    }),
  )
  await world.server.restart({ env: environment })
  const client = await people.owner.app()
  await client.account.createVault({ passphrase: "eval pass phrase" })
  const codex = world.agent("codex")
  const claude = world.agent("claude")
  const { conversationId: parentId } = await seedConversation(
    client,
    (turn) => codex.queueTurn(turn),
    "codex",
    "seed a chat that hands work to another machine",
    abort,
    "auto",
  )
  const ask = async (prompt: string, steps: readonly object[]) => {
    await codex.queueTurn({ steps: [...steps, { do: "end" }] })
    await sendText(client, parentId, prompt)
    const { turn } = await waitForTurn(
      client,
      parentId,
      new Set(),
      prompt,
      abort,
      `${prompt} to complete`,
    )
    assert.equal(turn.status, "completed", JSON.stringify(turn))
    const said = replyText(turn)
    assert.ok(said.includes(TOLD), said)
    return said.slice(said.indexOf(TOLD) + TOLD.length).split(" | ")
  }
  return { ask, claude, client, git, project }
}
