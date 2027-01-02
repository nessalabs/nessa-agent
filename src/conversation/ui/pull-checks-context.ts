import { createContext } from "react"
import type { PullChecks, PullPlace } from "../application/pull-checks"

export type ReadsPullChecks = {
  readonly checks: PullChecks
  readonly placeOf: (sessionId: string | undefined) => PullPlace
}

export const PullChecksContext = createContext<ReadsPullChecks | undefined>(undefined)

export const PullChecksProvider = PullChecksContext.Provider
