import type { SettingsCategoryId } from "./settings-catalogue"

export type EnvironmentReach = "every" | "one" | "workspace" | "window"

const reaches = {
  appearance: "window",
  workspace: "window",
  chat: "every",
  plugins: "window",
  terminal: "window",
  browser: "window",
  accounts: "one",
  security: "window",
  devices: "window",
  privacy: "window",
  advanced: "window",
  about: "window",
  agents: "one",
  integrations: "one",
  gateways: "window",
  webhooks: "one",
  people: "workspace",
  teams: "workspace",
  organization: "workspace",
  enterprise: "workspace",
  usage: "workspace",
} as const satisfies Record<SettingsCategoryId, EnvironmentReach>

export function environmentReach(category: SettingsCategoryId): EnvironmentReach {
  return reaches[category]
}

export interface Environment {
  readonly id: string
  readonly name: string
  readonly online: boolean
  readonly keepsPeople: boolean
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
  const options =
    reach === "workspace" ? environments.filter((each) => each.keepsPeople) : environments
  if (options.length < 2) return undefined
  const offersAll = reach === "every"
  if (choice.kind === "one" && options.some((each) => each.id === choice.id))
    return { shown: choice, offersAll, options }
  if (offersAll) return { shown: allEnvironments, offersAll, options }
  const start = options.find((each) => each.id === startsOn) ?? options[0]
  return { shown: { kind: "one", id: start.id }, offersAll, options }
}
