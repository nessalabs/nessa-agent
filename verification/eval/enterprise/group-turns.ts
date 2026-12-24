import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import type { AgentHandle, Person, PersonClient } from "../src/index.ts"
import { waitFor } from "../src/index.ts"
import { setOrgOpenAiKey } from "./fake-model-probe.ts"
import { sendText } from "../src/client-steps.ts"

const ENDED: readonly string[] = ["completed", "failed", "cancelled"]
const TURN_TIMEOUT_MS = 60_000
const PRICED_MODELS = new Set<string>(
  (
    JSON.parse(readFileSync(join(repoRoot, "catalog/model-prices.json"), "utf8")) as {
      readonly models?: readonly { readonly model?: string }[]
    }
  ).models
    ?.map((entry) => entry.model)
    .filter((model): model is string => typeof model === "string") ?? [],
)

export type TeamFixture = {
  readonly rootId: string
  readonly groupId: string
  readonly owner: { readonly kind: "group"; readonly id: string }
  readonly profileId: string
  readonly model: string
}

export async function defaultModelOf(
  client: PersonClient,
  agent: AgentHandle,
): Promise<string> {
  const listed = (await client.calls.agents.list()).agents.find(
    (each) => each.agent === agent.kind,
  )
  assert.ok(listed?.defaultModel, `the gateway offers ${agent.kind} with a model`)
  if (PRICED_MODELS.has(listed.defaultModel)) return listed.defaultModel
  const priced = listed.models?.find((each) => PRICED_MODELS.has(each.modelId))
  return priced?.modelId ?? listed.defaultModel
}

export async function setupTeamWithMembers(options: {
  readonly admin: PersonClient
  readonly members: readonly Person[]
  readonly agent: AgentHandle
  readonly name: string
  readonly seed: number
}): Promise<TeamFixture> {
  const { admin, members, agent, name, seed } = options
  const listed = await admin.calls.organization.listGroups()
  const root = listed.groups.find((each) => each.parentId === null)
  assert.ok(root, "the organization has a root group")
  await setOrgOpenAiKey(admin, root.id, `${name}-payer-${seed}`)

  const current = await admin.calls.organization.listGroups()
  const created = await admin.calls.organization.createGroup({
    revision: current.revision,
    parentId: root.id,
    name: `${name}-${seed}`,
  })
  let revision = created.revision
  for (const member of members) {
    assert.ok(member.membershipId, `${member.name} has a membership id`)
    const added = await admin.calls.organization.addGroupMember({
      revision,
      groupId: created.groupId,
      membershipId: member.membershipId,
    })
    revision = added.revision
  }
  assert.ok(
    agent.kind === "claude" || agent.kind === "codex",
    `team profile supports claude or codex, not ${agent.kind}`,
  )
  const model = await defaultModelOf(admin, agent)
  const profiles = await admin.calls.organization.listAgentProfiles({
    ownerId: created.groupId,
  })
  const saved = await admin.calls.organization.saveAgentProfile({
    revision: profiles.revision,
    ownerId: created.groupId,
    name: `${name} profile`,
    agent: agent.kind,
    model,
  })
  return {
    rootId: root.id,
    groupId: created.groupId,
    owner: { kind: "group", id: created.groupId },
    profileId: saved.profileId,
    model,
  }
}

export async function settleTurn(
  client: PersonClient,
  conversationId: string,
  userText: string,
  abort: AbortSignal,
): Promise<string | undefined> {
  const limit = AbortSignal.any([abort, AbortSignal.timeout(TURN_TIMEOUT_MS)])
  const turn = await waitFor(
    async () =>
      (await client.calls.sessions.get({ conversationId })).messages.find(
        (each) => each.userText === userText,
      ),
    (found) => found?.status !== undefined && ENDED.includes(found.status),
    limit,
    `turn ${JSON.stringify(userText)} in ${conversationId} to settle`,
  )
  return turn?.status
}

export async function replyTurn(options: {
  readonly client: PersonClient
  readonly agent: AgentHandle
  readonly conversationId: string
  readonly prompt: string
  readonly reply: string
  readonly abort: AbortSignal
}): Promise<void> {
  const { client, agent, conversationId, prompt, reply, abort } = options
  await agent.queueTurn({
    steps: [{ do: "text", chunks: [reply] }, { do: "end" }],
  })
  await sendText(client, conversationId, prompt)
  const status = await settleTurn(client, conversationId, prompt, abort)
  assert.equal(status, "completed", `turn ${JSON.stringify(prompt)} completed`)
}

export async function refusalCode(promise: Promise<unknown>): Promise<string> {
  try {
    await promise
    return "allowed"
  } catch (error) {
    for (let each: unknown = error; each; each = (each as { cause?: unknown }).cause) {
      const closeReason = (each as { closeReason?: unknown }).closeReason
      if (typeof closeReason === "string" && closeReason.length > 0) return closeReason
      const code = (each as { code?: unknown }).code
      if (typeof code === "string") return code
    }
    return error instanceof Error ? error.message : String(error)
  }
}
