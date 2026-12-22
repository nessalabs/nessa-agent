export interface VisitDay {
  readonly day: string
  readonly opens: number
}

export interface PageVisits {
  readonly newestFirst: readonly VisitDay[]
}

export function visitTotal(visits: PageVisits, days: number): number {
  return visits.newestFirst.slice(0, days).reduce((total, day) => total + day.opens, 0)
}
