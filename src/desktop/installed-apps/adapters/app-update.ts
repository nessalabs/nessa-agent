import type { AppReview, AppRight, InstalledApp } from "@nessa/client/internal"

export type AppSetupChoice = {
  readonly turnedOff?: readonly AppRight[]
  readonly mountedSidebar?: boolean
}

export type AppUpdateApproval = {
  readonly reviewedDigest: string
  readonly turnedOff: readonly AppRight[]
}

export type AppUpdate =
  | {
      readonly kind: "updated"
      readonly app: InstalledApp
      readonly review: AppReview
    }
  | {
      readonly kind: "asked"
      readonly review: AppReview
      readonly turnedOff: readonly AppRight[]
      readonly added: readonly AppRight[]
    }
