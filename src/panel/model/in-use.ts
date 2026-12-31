interface UsedChat {
  readonly draft: readonly unknown[]
  readonly phase: string
  readonly remote?: { readonly running: boolean } | undefined
}

export function isPanelInUse(conversations: readonly UsedChat[]): boolean {
  return conversations.some(
    ({ draft, phase, remote }) =>
      draft.length > 0 || phase !== "idle" || remote?.running === true,
  )
}
