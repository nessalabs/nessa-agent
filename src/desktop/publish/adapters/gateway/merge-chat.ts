import { CloudRefused } from "../../../cloud/model/refusal"
import type { WorkspaceSource } from "../../../workspace/application/ports"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import type { SessionSummary } from "../../../workspace/model/workspace-index"
import type { ArtifactHere } from "./artifact-here"

export type AppChats = Pick<WorkspaceSource, "index" | "send">

export interface MergeAsk {
  readonly theirs: number
  readonly yours: number
}

export async function chatOf(
  chats: AppChats,
  gatewayId: string,
  { conversationId }: ArtifactHere,
): Promise<SessionSummary | undefined> {
  if (conversationId === undefined) return undefined
  const { sessions } = await chats.index().catch(() => {
    throw new CloudRefused({ kind: "offline" })
  })
  return sessions.find(({ id, gatewayId: now }) => {
    const at = parseQualifiedId(id)
    return at.rawId === conversationId && (now ?? at.gatewayId) === gatewayId
  })
}

export function isAtWork(chat: SessionSummary | undefined): boolean {
  return chat !== undefined && chat.status !== "idle"
}

export async function isChatAtWork(
  chats: AppChats,
  gatewayId: string,
  here: ArtifactHere,
): Promise<boolean> {
  try {
    return isAtWork(await chatOf(chats, gatewayId, here))
  } catch {
    return true
  }
}

export function mergeWords(
  { artifactId, name }: Pick<ArtifactHere, "artifactId" | "name">,
  { theirs, yours }: MergeAsk,
): string {
  return [
    `Someone else published “${name}” before me. Please put both changes together.`,
    `The artifact is \`${artifactId}\`. Version ${theirs} is what people see now, and version ${yours} has my change.`,
    "Read both versions, keep what is live, add my change, and save the result as a new version of the same artifact.",
    "Don’t publish it. If the two changes can’t both be kept, ask me.",
  ].join("\n\n")
}

export async function askForMerge(
  chats: AppChats,
  { id: sessionId, model }: SessionSummary,
  text: string,
  messageId: string,
): Promise<void> {
  try {
    await chats.send({ sessionId, model, text, messageId, initiator: "person" })
  } catch {
    throw new CloudRefused({ kind: "unanswered" })
  }
}
