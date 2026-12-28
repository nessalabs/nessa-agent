export interface QuestionField {
  readonly key: string
  readonly required: boolean
}

export function questionFieldReady(
  field: QuestionField,
  values: readonly string[],
): boolean {
  return !field.required || values.length > 0
}

export function questionAnswerReady(
  questions: readonly QuestionField[],
  chosen: ReadonlyMap<string, readonly string[]>,
  ownWords: ReadonlyMap<string, string>,
): boolean {
  const answered = (question: QuestionField) =>
    Boolean(chosen.get(question.key)?.length || ownWords.get(question.key)?.trim())
  return (
    questions.some(answered) &&
    questions.every((question) =>
      questionFieldReady(question, chosen.get(question.key) ?? []),
    )
  )
}

export function questionChoicesReady(
  questions: readonly QuestionField[],
  choices: readonly {
    readonly key: string
    readonly values: readonly string[]
    readonly ownWords?: string
  }[],
): boolean {
  return questionAnswerReady(
    questions,
    new Map(choices.map((choice) => [choice.key, choice.values])),
    new Map(choices.map((choice) => [choice.key, choice.ownWords ?? ""])),
  )
}

export function questionChoices<Field extends { readonly key: string }>(
  questions: readonly Field[],
  chosen: ReadonlyMap<string, readonly string[]>,
  ownWords: ReadonlyMap<string, string>,
): { key: string; values: string[]; ownWords?: string }[] {
  return questions.flatMap((question) => {
    const values = [...(chosen.get(question.key) ?? [])]
    const words = ownWords.get(question.key)?.trim()
    if (values.length === 0 && !words) return []
    return [{ key: question.key, values, ...(words ? { ownWords: words } : {}) }]
  })
}
