import assert from "node:assert/strict"
import type {
  PluginPackage,
  ClientChat,
  ClientGroups,
  SessionCreateResult,
  PreparedSubmission,
  SubmissionInput,
} from "@nessa/client/internal"
import { loadClient } from "./person.ts"

type Calls<Group extends keyof ClientGroups> = Pick<ClientGroups, Group>
type Params<Call extends (...args: never[]) => unknown> = NonNullable<Parameters<Call>[0]>
type SameRequest = { readonly requestId?: string }

export type NewChat = Partial<Params<ClientGroups["sessions"]["create"]>> & SameRequest
export type ForkChat = Partial<
  Omit<Params<ClientGroups["sessions"]["fork"]>, "sourceSessionId">
> &
  SameRequest
export type Said = Partial<Omit<SubmissionInput, "sessionId" | "text">>

const sameRequest = (requestId: string | undefined) =>
  requestId === undefined ? {} : { requestId }

export function newChat(
  calls: Calls<"sessions">,
  { requestId, sessionId: conversationId = crypto.randomUUID(), ...chat }: NewChat = {},
): Promise<SessionCreateResult> {
  return calls.sessions.create(
    { ...chat, sessionId: conversationId },
    sameRequest(requestId),
  )
}

export function forkChat(
  calls: Calls<"sessions">,
  sourceConversationId: string,
  { requestId, sessionId: conversationId = crypto.randomUUID(), ...fork }: ForkChat = {},
): Promise<SessionCreateResult> {
  return calls.sessions.fork(
    { ...fork, sessionId: conversationId, sourceSessionId: sourceConversationId },
    sameRequest(requestId),
  )
}

export async function preparedMessage(
  conversationId: string,
  text: string,
  said: Said = {},
): Promise<PreparedSubmission> {
  const { prepareSubmission } = await loadClient()
  return prepareSubmission({
    executionId: crypto.randomUUID(),
    requestId: crypto.randomUUID(),
    mode: "queued",
    ...said,
    conversationId,
    text,
  })
}

export async function sendText(
  { chat }: { readonly chat: Pick<ClientChat, "send"> },
  conversationId: string,
  text: string,
  said?: Said,
) {
  return chat.send(await preparedMessage(conversationId, text, said))
}

export function stopTurnOf(
  calls: Calls<"sessions">,
  { conversationId, executionId }: { conversationId: string; executionId: string },
) {
  return calls.sessions.stopTurn({ sessionId: conversationId, turnId: executionId })
}

export function sameAsk<Params extends { readonly requestId: string }>({
  requestId,
  ...params
}: Params) {
  return [params, { requestId }] as const
}

export async function sentPackage(
  calls: Calls<"plugins">,
  pkg: PluginPackage,
): Promise<string> {
  return (await loadClient()).sendAppPackage(calls.plugins, pkg)
}

export async function approveVersion(
  client: Calls<"plugins">,
  appId: string,
  digest: string,
  pkg: PluginPackage,
) {
  const transfer = await sentPackage(client, pkg)
  const { changed } = await client.plugins.setVersionApproved({
    pluginId: appId,
    digest,
    approved: true,
    transfer,
  })
  return changed
}

export async function starterOf(
  client: Calls<"plugins">,
  appId: string,
  packageVersion: string,
  page: string,
) {
  const { sendAppPage } = await loadClient()
  const pageTransfer = await sendAppPage(client.plugins, page)
  return openedPackage(
    client,
    client.plugins.createStarter({ pluginId: appId, packageVersion, pageTransfer }),
  )
}

export async function openSlot(
  calls: Calls<"issues" | "plugins">,
  slot: Params<ClientGroups["issues"]["openSlot"]>,
) {
  const { openIssueSlot } = await loadClient()
  const { openSlot, closeSlot } = calls.issues
  return openIssueSlot(
    { openSlot, closeSlot, readTransfer: calls.plugins.readTransfer },
    slot,
  )
}

export async function openedPackage(
  calls: Calls<"plugins">,
  answer: ReturnType<ClientGroups["plugins"]["getPackage"]>,
) {
  return (await loadClient()).openAppPackage(calls.plugins, await answer)
}

export async function everyProject(calls: Calls<"projects">) {
  let page = await calls.projects.list({})
  const channels = [...page.items]
  while (!page.complete) {
    const after = page.next
    page = await calls.projects.list({ after })
    assert.ok(page.complete || page.next !== after, "the list of projects moves on")
    channels.push(...page.items)
  }
  return { channels }
}

export async function everyVersion(
  calls: Calls<"artifacts">,
  params: Omit<Params<ClientGroups["artifacts"]["listVersions"]>, "after">,
) {
  let page = await calls.artifacts.listVersions(params)
  const versions = [...page.items]
  while (page.more && page.items.length > 0) {
    page = await calls.artifacts.listVersions({
      ...params,
      after: page.items[page.items.length - 1].version,
    })
    versions.push(...page.items)
  }
  return { ...page, versions }
}

export async function everyCredential(calls: Calls<"organization">) {
  let page = await calls.organization.listCredentials({})
  const credentials = [...page.items]
  const outdated = new Set(page.outdated)
  while (page.next !== undefined) {
    page = await calls.organization.listCredentials({ after: page.next })
    credentials.push(...page.items)
    for (const id of page.outdated ?? []) outdated.add(id)
  }
  return { credentials, outdated }
}
