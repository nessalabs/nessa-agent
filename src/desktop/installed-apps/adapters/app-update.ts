import type { PluginReview, PluginRight, InstalledPlugin } from "@nessa/client/internal"

export type AppSetupChoice = {
  readonly turnedOff?: readonly PluginRight[]
  readonly mountedSidebar?: boolean
}

export type AppUpdateApproval = {
  readonly reviewedDigest: string
  readonly turnedOff: readonly PluginRight[]
}

export type AppUpdate =
  | {
      readonly kind: "updated"
      readonly app: InstalledPlugin
      readonly review: PluginReview
    }
  | {
      readonly kind: "asked"
      readonly review: PluginReview
      readonly turnedOff: readonly PluginRight[]
      readonly added: readonly PluginRight[]
    }
