export const differentFlight = { status: "different" } as const

export interface QuestionFlights {
  join<Result>(
    key: string,
    stamp: string,
    start: () => Promise<Result>,
  ): Promise<Result | typeof differentFlight>
}

export function createQuestionFlights(): QuestionFlights {
  const flights = new Map<
    string,
    { readonly stamp: string; readonly result: Promise<unknown> }
  >()
  return {
    join<Result>(key: string, stamp: string, start: () => Promise<Result>) {
      const current = flights.get(key)
      if (current) {
        return (
          current.stamp === stamp ? current.result : Promise.resolve(differentFlight)
        ) as Promise<Result | typeof differentFlight>
      }
      const result = start().finally(() => {
        if (flights.get(key)?.result === result) flights.delete(key)
      })
      flights.set(key, { stamp, result })
      return result
    },
  }
}
