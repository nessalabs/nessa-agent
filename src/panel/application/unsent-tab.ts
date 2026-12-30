export function keepsUnsent(
  chat: {
    readonly id: string
    readonly draft: readonly unknown[]
    readonly error?: string
  },
  activeId: string,
): boolean {
  return chat.id !== activeId && chat.draft.length > 0 && chat.error !== undefined
}
