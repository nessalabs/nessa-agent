export interface EvaluationBudget {
  readonly parts: number
  readonly depth: number
  readonly nesting: number
  readonly largest: number
  readonly columns: number
}

export const evaluationBudget: EvaluationBudget = {
  parts: 1_000,
  depth: 32,
  nesting: 32,
  largest: 1e13,
  columns: 50,
}
