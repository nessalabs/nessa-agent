export interface EvaluationBudget {
  readonly parts: number
  readonly depth: number
  readonly nesting: number
}

export const evaluationBudget: EvaluationBudget = { parts: 1_000, depth: 32, nesting: 32 }
