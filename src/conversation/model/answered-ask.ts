export interface AnsweredAsk {
  readonly message: string
  readonly questions: readonly {
    readonly key: string
    readonly prompt: string
    readonly options: readonly { readonly value: string; readonly label: string }[]
  }[]
  readonly choices: readonly {
    readonly key: string
    readonly values: readonly string[]
    readonly ownWords?: string | null
  }[]
}

export interface AnsweredField {
  readonly key: string
  readonly prompt: string
  readonly options: readonly { readonly label: string; readonly picked: boolean }[]
  readonly ownWords?: string
  readonly skipped: boolean
}

export function answeredFields(ask: AnsweredAsk): AnsweredField[] {
  return ask.questions.map(({ key, prompt, options }) => {
    const choice = ask.choices.find((each) => each.key === key)
    const picked = new Set(choice?.values)
    const ownWords = choice?.ownWords?.trim()
    return {
      key,
      prompt,
      options: options.map(({ value, label }) => ({ label, picked: picked.has(value) })),
      ...(ownWords ? { ownWords } : {}),
      skipped: picked.size === 0 && !ownWords,
    }
  })
}

export function answeredFraming({ message, questions }: AnsweredAsk): string | undefined {
  return questions.some(({ prompt }) => prompt === message) ? undefined : message
}
