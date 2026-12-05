/**
 * One current attempt at a time
 * (`docs/state/services/auth/auth-hosted-token-holder.md`). Every await in an
 * attempt goes through `step`, which answers only while the attempt is still
 * the current one; a newer attempt or `end()` stops it there.
 */
export class Superseded extends Error {
  constructor() {
    super("superseded")
  }
}

export interface Attempt {
  live(): boolean
  step<T>(work: Promise<T>, release?: (late: T) => void): Promise<T>
}

export interface Attempts {
  begin(): Attempt
  end(): void
}

export function attempts(): Attempts {
  let current = 0
  return {
    begin() {
      const id = ++current
      const live = () => id === current
      return {
        live,
        async step<T>(work: Promise<T>, release?: (late: T) => void) {
          const value = await work
          if (live()) return value
          release?.(value)
          throw new Superseded()
        },
      }
    },
    end() {
      current += 1
    },
  }
}
