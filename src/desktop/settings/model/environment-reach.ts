import type { SettingsCategoryId } from "./settings-catalogue"

export type EnvironmentReach = "every" | "one" | "window"

const reaches = {
  appearance: "window",
  workspace: "window",
  chat: "every",
  definitions: "one",
  tools: "every",
  plugins: "window",
  terminal: "window",
  browser: "window",
  accounts: "one",
  security: "window",
  devices: "window",
  spaces: "window",
  privacy: "window",
  advanced: "window",
  about: "window",
  agents: "one",
  integrations: "one",
  webhooks: "one",
  people: "window",
  teams: "window",
  organization: "window",
  enterprise: "window",
  usage: "window",
} as const satisfies Record<SettingsCategoryId, EnvironmentReach>

export function environmentReach(category: SettingsCategoryId): EnvironmentReach {
  return reaches[category]
}

export interface Environment {
  readonly id: string
  readonly name: string
  readonly online: boolean
  readonly isOrganization?: boolean
}

export type EnvironmentChoice =
  { readonly kind: "all" } | { readonly kind: "one"; readonly id: string }

export const allEnvironments: EnvironmentChoice = { kind: "all" }

export interface EnvironmentPick {
  readonly shown: EnvironmentChoice
  readonly offersAll: boolean
  readonly options: readonly Environment[]
}

export function environmentPick(
  reach: EnvironmentReach,
  environments: readonly Environment[],
  choice: EnvironmentChoice,
  startsOn: string,
): EnvironmentPick | undefined {
  if (reach === "window") return undefined
  if (environments.length < 2) return undefined
  const offersAll = reach === "every"
  if (choice.kind === "one" && environments.some((each) => each.id === choice.id))
    return { shown: choice, offersAll, options: environments }
  if (offersAll) return { shown: allEnvironments, offersAll, options: environments }
  const start = environments.find((each) => each.id === startsOn) ?? environments[0]
  return { shown: { kind: "one", id: start.id }, offersAll, options: environments }
}
