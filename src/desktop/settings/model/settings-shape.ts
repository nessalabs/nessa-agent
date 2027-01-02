import type { AppFeatureId } from "../../app-mode/model/app-mode"
import type { WorkspaceLayoutId } from "../../model/workspace-layout"

export const settingsScopes = [
  { id: "general", label: "General" },
  { id: "agents", label: "Agents" },
  { id: "teams", label: "Team" },
] as const satisfies readonly {
  id: string
  label: string
  feature?: AppFeatureId
}[]

export type SettingsScopeId = (typeof settingsScopes)[number]["id"]

export type SettingsCategoryKind = "device" | "workspace"

export type SettingsGate = "usage" | "mock-agents" | "setup" | "worktrees" | "tools"

export interface SettingShape {
  id: string
  label: string
  detail?: string
  keywords?: string
  layouts?: readonly WorkspaceLayoutId[]
  localOnly?: boolean
}

export interface SettingsTabShape {
  id: string
  label: string
  keywords: string
  gate?: SettingsGate
  settings: readonly SettingShape[]
}

export interface SettingsPageShape {
  id: string
  label: string
  scope: SettingsScopeId
  kind: SettingsCategoryKind
  group?: string
  feature?: AppFeatureId
  gate?: SettingsGate
  tabs: readonly [SettingsTabShape, ...SettingsTabShape[]]
}
