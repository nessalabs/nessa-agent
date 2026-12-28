import type { SettingsCategoryId } from "./settings-catalogue"
import { settingsCategory } from "./settings-catalogue"
import type { SettingsScopeId } from "./settings-shape"

export type Belonging = "alone" | "organization" | "enterprise"

export type Membership = "nobody" | "gateway" | "provider" | "withheld"

export interface BelongingReads {
  readonly onThisDevice: boolean
  readonly membership: Membership | undefined
  readonly inEnterprise: boolean
}

export function belongingOf({
  onThisDevice,
  membership,
  inEnterprise,
}: BelongingReads): Belonging {
  if (membership === undefined ? onThisDevice : membership === "nobody") return "alone"
  return inEnterprise ? "enterprise" : "organization"
}

export function organizationName(
  belonging: Belonging,
  workspace:
    | {
        readonly isLocal: boolean
        readonly activeGateway: { readonly label: string } | undefined
      }
    | undefined,
): string | undefined {
  return belonging === "alone" || !workspace || workspace.isLocal
    ? undefined
    : workspace.activeGateway?.label
}

export function placeOf(
  category: SettingsCategoryId,
  belonging: Belonging,
): SettingsScopeId | undefined {
  switch (category) {
    case "people":
    case "usage":
      return belonging === "alone" ? "general" : settingsCategory(category).scope
    case "teams":
    case "organization":
      return belonging === "alone" ? undefined : settingsCategory(category).scope
    case "enterprise":
      return belonging === "enterprise" ? settingsCategory(category).scope : undefined
    default:
      return settingsCategory(category).scope
  }
}
