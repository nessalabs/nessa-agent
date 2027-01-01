export const appModes = ["simple", "advanced"] as const

export type AppMode = (typeof appModes)[number]

interface AppFeatureShape {
  id: string
  label: string
  detail?: string
  simple: boolean
  advanced: boolean
  ownChoice?: true
}

export const appFeatures = [
  {
    id: "auto-approval-start",
    label: "Start chats in Auto approval",
    simple: true,
    advanced: false,
    ownChoice: true,
  },
  {
    id: "terminal-settings",
    label: "Terminal settings",
    simple: false,
    advanced: true,
  },
  {
    id: "ssh-hosts",
    label: "SSH hosts",
    detail: "Machines from ~/.ssh/config.",
    simple: true,
    advanced: true,
  },
  {
    id: "teams",
    label: "Sharing outside a team",
    detail: "Share chats and projects from Personal, and link this device to a team.",
    simple: false,
    advanced: true,
  },
  {
    id: "step-agents",
    label: "Who does what",
    detail: "In a project’s settings, which agent plans, works and reviews.",
    simple: false,
    advanced: true,
  },
  {
    id: "services",
    label: "Services",
    detail: "Beside a chat, the servers its agent started and others in its folder.",
    simple: false,
    advanced: true,
  },
  {
    id: "keys",
    label: "Keys",
    detail: "Beside a chat, the keys its agent asks for and may use.",
    simple: false,
    advanced: true,
  },
  {
    id: "database",
    label: "Database",
    detail: "Beside a chat, the tables of its project’s database.",
    simple: false,
    advanced: true,
  },
  {
    id: "api",
    label: "API",
    detail: "Beside a chat, the requests of its project, to try and change.",
    simple: false,
    advanced: true,
  },
  {
    id: "own-worktree",
    label: "Worktrees",
    detail:
      "Give a new chat its own Git worktree, and list them in a project’s settings.",
    simple: false,
    advanced: true,
  },
  {
    id: "branch-names",
    label: "Repositories and branches",
    detail: "On the card shown when you point at a chat.",
    simple: false,
    advanced: true,
  },
] as const satisfies readonly AppFeatureShape[]

export type AppFeature = (typeof appFeatures)[number] &
  Pick<AppFeatureShape, "detail" | "ownChoice">
export type AppFeatureId = AppFeature["id"]

interface AppPresetShape {
  id: string
  label: string
  features: readonly AppFeatureId[]
}

export const appPresets = [
  {
    id: "everything",
    label: "Everything",
    features: [
      "terminal-settings",
      "ssh-hosts",
      "teams",
      "step-agents",
      "services",
      "keys",
      "database",
      "api",
      "own-worktree",
      "branch-names",
    ],
  },
  {
    id: "coding",
    label: "Coding",
    features: [
      "terminal-settings",
      "ssh-hosts",
      "step-agents",
      "services",
      "keys",
      "database",
      "api",
      "own-worktree",
      "branch-names",
    ],
  },
  {
    id: "agents",
    label: "Several agents",
    features: ["step-agents", "own-worktree", "branch-names"],
  },
  {
    id: "team",
    label: "Working as a team",
    features: ["teams", "step-agents", "branch-names"],
  },
] as const satisfies readonly AppPresetShape[]

export type AppPresetId = (typeof appPresets)[number]["id"]

export interface FeatureSettings {
  readonly mode: AppMode
  readonly picks: Readonly<Partial<Record<AppFeatureId, boolean>>>
}

export const defaultFeatureSettings: FeatureSettings = { mode: "simple", picks: {} }

export type FeatureChange =
  | { readonly kind: "mode"; readonly mode: AppMode }
  | { readonly kind: "feature"; readonly id: AppFeatureId; readonly on: boolean }
  | { readonly kind: "preset"; readonly id: AppPresetId }

export const presetFeatures: readonly AppFeature[] = appFeatures.filter(
  (each: AppFeature) => each.ownChoice !== true,
)

function feature(id: AppFeatureId): AppFeature {
  const found = appFeatures.find((each) => each.id === id)
  if (!found) throw new Error(`no app feature ${id}`)
  return found
}

export function featureOn(settings: FeatureSettings, id: AppFeatureId): boolean {
  const { simple, advanced } = feature(id)
  if (settings.mode === "simple") return simple
  return Object.hasOwn(settings.picks, id) ? settings.picks[id] === true : advanced
}

export function applyFeatureChange(
  settings: FeatureSettings,
  change: FeatureChange,
): FeatureSettings {
  switch (change.kind) {
    case "mode":
      return { ...settings, mode: change.mode }
    case "feature": {
      const { [change.id]: _previous, ...rest } = settings.picks
      return {
        ...settings,
        picks:
          change.on === feature(change.id).advanced
            ? rest
            : { ...rest, [change.id]: change.on },
      }
    }
    case "preset":
      return presetFeatures.reduce<FeatureSettings>(
        (next, { id }) =>
          applyFeatureChange(next, { kind: "feature", id, on: shows(change.id, id) }),
        settings,
      )
  }
}

function shows(preset: AppPresetId, id: AppFeatureId): boolean {
  const features: readonly AppFeatureId[] | undefined = appPresets.find(
    (each) => each.id === preset,
  )?.features
  return features?.includes(id) === true
}

export function presetShown(settings: FeatureSettings): AppPresetId | undefined {
  const advanced: FeatureSettings = { ...settings, mode: "advanced" }
  return appPresets.find((preset) =>
    presetFeatures.every(({ id }) => featureOn(advanced, id) === shows(preset.id, id)),
  )?.id
}

export function parseFeatureSettings(stored: unknown): FeatureSettings {
  if (typeof stored !== "string") return defaultFeatureSettings
  let value: unknown
  try {
    value = JSON.parse(stored)
  } catch {
    return defaultFeatureSettings
  }
  if (typeof value !== "object" || value === null) return defaultFeatureSettings
  const record = value as Record<string, unknown>
  const mode =
    appModes.find((each) => each === record.mode) ?? defaultFeatureSettings.mode
  const picks: Partial<Record<AppFeatureId, boolean>> = {}
  const storedPicks = record.picks
  if (typeof storedPicks === "object" && storedPicks !== null)
    for (const { id, advanced } of appFeatures) {
      if (!Object.hasOwn(storedPicks, id)) continue
      const on = (storedPicks as Record<string, unknown>)[id]
      if (typeof on === "boolean" && on !== advanced) picks[id] = on
    }
  return { mode, picks }
}

export function serializeFeatureSettings(settings: FeatureSettings): string {
  return JSON.stringify({ mode: settings.mode, picks: settings.picks })
}
