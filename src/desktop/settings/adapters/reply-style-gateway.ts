import type {
  ClientGroups,
  ReplyStyleChoice,
  ReplyStyleRole,
  ReplyStyles,
} from "@nessa/client/internal"

/** How agents talk, as Settings reads and saves it. */
export interface ReplyStyleGateway {
  read(channelId?: string): Promise<ReplyStyles>
  set(
    role: ReplyStyleRole,
    choice: ReplyStyleChoice | undefined,
    channelId?: string,
  ): Promise<ReplyStyles>
}

export function nessaChoice(
  nessa: ReplyStyles["nessa"],
  role: ReplyStyleRole,
): ReplyStyleChoice {
  return nessa[role] ?? { mode: "plain" }
}

export function replyStyleGateway(
  connected: () => Promise<Pick<ClientGroups, "projects">>,
): ReplyStyleGateway {
  return {
    read: async (channelId) =>
      (await connected()).projects.getReplyStyle(
        channelId === undefined ? {} : { projectId: channelId },
      ),
    set: async (role, choice, channelId) =>
      (await connected()).projects.setReplyStyle({
        ...(channelId === undefined ? {} : { projectId: channelId }),
        role,
        ...(choice === undefined ? { mode: "default" } : choice),
      }),
  }
}
