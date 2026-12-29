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

export function placeOf(
  category: SettingsCategoryId,
  belonging: Belonging,
): SettingsScopeId | undefined {
  switch (category) {
    case "usage":
      return belonging === "alone" ? "general" : settingsCategory(category).scope
    case "people":
    case "teams":
    case "organization":
      return belonging === "alone" ? undefined : settingsCategory(category).scope
    case "enterprise":
      return belonging === "enterprise" ? settingsCategory(category).scope : undefined
    default:
      return settingsCategory(category).scope
  }
}

export function fallbackFor(
  hidden: SettingsCategoryId,
  belonging: Belonging,
): SettingsCategoryId {
  const place = placeOf(hidden, belonging)
  if (place === "teams") return "people"
  if (place !== undefined) return "appearance"
  return belonging === "alone" ? "spaces" : "people"
}
