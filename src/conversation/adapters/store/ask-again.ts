import type { ThunkConfig } from "./slice"

export const askAgain =
  (id: string, turnId: string) =>
  async (
    _dispatch: unknown,
    getState: () => ThunkConfig["state"],
    { conversation: effects }: ThunkConfig["extra"],
  ): Promise<void> => {
    const held = getState().conversation.conversations.find((one) => one.id === id)
    if (!held?.serverConversationId) throw new Error("This chat is not on the gateway")
    await effects.askAgain(held.serverConversationId, turnId)
  }
