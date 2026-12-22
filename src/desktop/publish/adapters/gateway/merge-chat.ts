import type { ConversationApi } from "@nessa/client"
import { CloudRefused } from "../../../cloud/model/refusal"
import type { ArtifactHere } from "./artifact-here"

export type MergeChatClient = Pick<ConversationApi, "list" | "prepare" | "submit">

export interface MergeAsk {
  readonly theirs: number
  readonly yours: number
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
  conversation: MergeChatClient,
  here: ArtifactHere,
  ask: MergeAsk,
  executionId: string,
): Promise<void> {
  try {
    await conversation.submit(
      conversation.prepare(here.conversationId, mergeWords(here, ask), [], [], {
        executionId,
      }),
    )
  } catch {
    throw new CloudRefused({ kind: "unanswered" })
  }
}

export async function isChatRunning(
  { list }: MergeChatClient,
  { conversationId }: ArtifactHere,
): Promise<boolean> {
  const { conversations } = await list()
  return conversations.some(
    (each) => each.conversationId === conversationId && each.running,
  )
}
