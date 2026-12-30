export function keepsUnsent(
  chat: {
    readonly id: string
    readonly draft: readonly unknown[]
    readonly turns: readonly { readonly from: string; readonly receipt?: string }[]
    readonly error?: string
  },
  activeId: string,
): boolean {
  if (chat.id === activeId || chat.error === undefined) return false
  return chat.draft.length > 0 || chat.turns.some((turn) => turn.receipt === "unknown")
}
