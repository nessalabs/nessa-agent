export interface EvaluationBudget {
  readonly weeks: number
  readonly depth: number
}

export const evaluationBudget: EvaluationBudget = { weeks: 1_000, depth: 32 }
