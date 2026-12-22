export interface VisitDay {
  readonly day: string
  readonly opens: number
}

export type VisitSpan = 7 | 30

export function visitTotal(days: readonly VisitDay[]): number {
  return days.reduce((total, day) => total + day.opens, 0)
}
