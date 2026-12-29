export type ComposerLayout = "below" | "line" | "rows"

export type ComposerShape = "line" | "rows"

export const defaultComposerLayout: ComposerLayout = "line"

export interface ComposerContents {
  readonly page: boolean
  readonly attached: boolean
  readonly draft: string
  readonly overflowsLine: boolean
}

export function mayTakeOneLine(
  asked: ComposerLayout,
  { page, attached, draft }: Omit<ComposerContents, "overflowsLine">,
): boolean {
  return asked !== "rows" && !page && !attached && !draft.includes("\n")
}

export function composerShapeFor(
  asked: ComposerLayout,
  contents: ComposerContents,
): ComposerShape {
  return mayTakeOneLine(asked, contents) && !contents.overflowsLine ? "line" : "rows"
}
