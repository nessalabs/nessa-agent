import { decodeId, encodeId } from "../../model/id-encoding"
import { isGeneral } from "./general-tabs"
import type { ProjectTab, ProjectTabs } from "./project-tabs"

export type OpenKind = ProjectTab["kind"]

export type Space =
  | { readonly kind: "project"; readonly project: string }
  | { readonly kind: "general" }
  | { readonly kind: "library" }
  | { readonly kind: "app"; readonly appId: string | null }

export type SpaceHome = "lead" | "none" | "library" | "app"

export type AppOpening = Exclude<OpenKind, "new" | "history">

export type AppOpenings = Readonly<Record<string, readonly AppOpening[]>>

export const noAppOpenings: AppOpenings = {}

export const librarySpace = "~library"

const appPrefix = "~app/"

export function appSpaceOf(appId: string): string {
  return `${appPrefix}${encodeId(appId)}`
}

export function spaceOf(id: string): Space {
  if (isGeneral(id)) return { kind: "general" }
  if (id === librarySpace) return { kind: "library" }
  if (id.startsWith(appPrefix))
    return { kind: "app", appId: decodeId(id.slice(appPrefix.length)) || null }
  return { kind: "project", project: id }
}

const homes: Readonly<Record<Space["kind"], SpaceHome>> = {
  project: "lead",
  general: "none",
  library: "library",
  app: "app",
}

export function homeOf(id: string): SpaceHome {
  return homes[spaceOf(id).kind]
}

export function hasHome(id: string): boolean {
  return homeOf(id) !== "none"
}

const everything: Readonly<Record<OpenKind, boolean>> = {
  tasks: true,
  task: true,
  chats: true,
  artifacts: true,
  history: true,
  chat: true,
  terminal: true,
  browser: true,
  artifact: true,
  new: true,
}

const opens: Readonly<
  Record<Exclude<Space["kind"], "app">, Readonly<Record<OpenKind, boolean>>>
> = {
  project: everything,
  general: { ...everything, artifacts: false },
  library: { ...everything, tasks: false, task: false, chats: false, terminal: false },
}

export function mayOpen(id: string, kind: OpenKind, apps: AppOpenings): boolean {
  const space = spaceOf(id)
  if (space.kind !== "app") return opens[space.kind][kind]
  const { appId } = space
  const allowed = appId !== null && Object.hasOwn(apps, appId) ? (apps[appId] ?? []) : []
  return kind !== "new" && allowed.includes(kind === "history" ? "browser" : kind)
}

export function mayBecome(
  id: string,
  before: ProjectTabs,
  after: ProjectTabs,
  apps: AppOpenings,
  returning: string | null = null,
): boolean {
  if (after.tabs === before.tabs) return true
  const held = new Set([...before.tabs.map((tab) => tab.id), returning])
  return after.tabs.every((tab) => held.has(tab.id) || mayOpen(id, tab.kind, apps))
}
