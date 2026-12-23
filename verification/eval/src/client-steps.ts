import assert from "node:assert/strict"
import type {
  AppPackage,
  ClientChat,
  ClientGroups,
  ConversationCreateResult,
  PreparedSubmission,
  SubmissionInput,
} from "@nessa/client/internal"
import { loadClient } from "./person.ts"

type Calls<Group extends keyof ClientGroups> = {
  readonly calls: Pick<ClientGroups, Group>
}
type Params<Call extends (...args: never[]) => unknown> = NonNullable<Parameters<Call>[0]>
type SameRequest = { readonly requestId?: string }

export type NewChat = Partial<Params<ClientGroups["sessions"]["create"]>> & SameRequest
export type ForkChat = Partial<
  Omit<Params<ClientGroups["sessions"]["fork"]>, "sourceConversationId">
> &
  SameRequest
export type Said = Partial<Omit<SubmissionInput, "conversationId" | "text">>

const sameRequest = (requestId: string | undefined) =>
  requestId === undefined ? {} : { requestId }

export function newChat(
  { calls }: Calls<"sessions">,
  { requestId, conversationId = crypto.randomUUID(), ...chat }: NewChat = {},
): Promise<ConversationCreateResult> {
  return calls.sessions.create({ ...chat, conversationId }, sameRequest(requestId))
}

export function forkChat(
  { calls }: Calls<"sessions">,
  sourceConversationId: string,
  { requestId, conversationId = crypto.randomUUID(), ...fork }: ForkChat = {},
): Promise<ConversationCreateResult> {
  return calls.sessions.fork(
    { ...fork, conversationId, sourceConversationId },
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
  { calls }: Calls<"sessions">,
  { conversationId, executionId }: { conversationId: string; executionId: string },
) {
  return calls.sessions.stopTurn({ conversationId, executionId })
}

export function sameAsk<Params extends { readonly requestId: string }>({
  requestId,
  ...params
}: Params) {
  return [params, { requestId }] as const
}

export async function sentPackage(
  { calls }: Calls<"plugins">,
  pkg: AppPackage,
): Promise<string> {
  return (await loadClient()).sendAppPackage(calls.plugins, pkg)
}

export async function approveVersion(
  client: Calls<"plugins">,
  appId: string,
  digest: string,
  pkg: AppPackage,
) {
  const transfer = await sentPackage(client, pkg)
  const { changed } = await client.calls.plugins.setVersionApproved({
    appId,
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
  const pageTransfer = await sendAppPage(client.calls.plugins, page)
  return openedPackage(
    client,
    client.calls.plugins.createStarter({ appId, packageVersion, pageTransfer }),
  )
}

export async function openSlot(
  { calls }: Calls<"issues" | "plugins">,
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
  { calls }: Calls<"plugins">,
  answer: ReturnType<ClientGroups["plugins"]["getPackage"]>,
) {
  return (await loadClient()).openAppPackage(calls.plugins, await answer)
}

export async function everyProject({ calls }: Calls<"projects">) {
  let page = await calls.projects.list({})
  const channels = [...page.channels]
  while (!page.complete) {
    const after = page.cursor
    page = await calls.projects.list({ after })
    assert.ok(page.complete || page.cursor !== after, "the list of projects moves on")
    channels.push(...page.channels)
  }
  return { channels }
}

export async function everyVersion(
  { calls }: Calls<"artifacts">,
  params: Omit<Params<ClientGroups["artifacts"]["listVersions"]>, "after">,
) {
  let page = await calls.artifacts.listVersions(params)
  const versions = [...page.versions]
  while (page.more && page.versions.length > 0) {
    page = await calls.artifacts.listVersions({
      ...params,
      after: page.versions[page.versions.length - 1].version,
    })
    versions.push(...page.versions)
  }
  return { ...page, versions }
}

export async function everyCredential({ calls }: Calls<"organization">) {
  let page = await calls.organization.listCredentials({})
  const credentials = [...page.credentials]
  const outdated = new Set(page.outdated)
  while (page.next !== undefined) {
    page = await calls.organization.listCredentials({ after: page.next })
    credentials.push(...page.credentials)
    for (const id of page.outdated ?? []) outdated.add(id)
  }
  return { credentials, outdated }
}
