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

type BrowserList = "history" | "bookmarks"

export type AppOpening = Exclude<OpenKind, "new" | BrowserList>

export type AppOpenings = Readonly<Record<string, readonly AppOpening[]>>

export const noAppOpenings: AppOpenings = {}

export interface AppProject {
  readonly appId: string
  readonly project: string
  readonly keepsChats: boolean
}

export type AppProjects = readonly AppProject[]

export const noAppProjects: AppProjects = []

export interface AppPlaces {
  readonly apps: AppOpenings
  readonly appProjects: AppProjects
}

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
  handoffs: true,
  history: true,
  workflows: true,
  bookmarks: true,
  chat: true,
  terminal: true,
  browser: true,
  artifact: true,
  view: true,
  new: true,
}

const opens: Readonly<
  Record<Exclude<Space["kind"], "app">, Readonly<Record<OpenKind, boolean>>>
> = {
  project: everything,
  general: { ...everything, artifacts: false },
  library: {
    ...everything,
    tasks: false,
    task: false,
    chats: false,
    handoffs: false,
    terminal: false,
  },
}

const opensWithChats: Readonly<Record<OpenKind, boolean>> = {
  ...everything,
  tasks: false,
  task: false,
}

const appOf = (projects: AppProjects, id: string): AppProject | undefined => {
  const space = spaceOf(id)
  return space.kind === "app"
    ? projects.find((each) => each.appId === space.appId)
    : undefined
}

export function keepsChats(id: string, projects: AppProjects): boolean {
  return appOf(projects, id)?.keepsChats === true
}

export function placeOfProject(project: string, projects: AppProjects): string {
  const app = projects.find((each) => each.keepsChats && each.project === project)
  return app ? appSpaceOf(app.appId) : project
}

export function projectOfPlace(id: string, projects: AppProjects): string | null {
  return spaceOf(id).kind === "project" ? id : (appOf(projects, id)?.project ?? null)
}

export function appWasAllowed(appId: string, kind: OpenKind, apps: AppOpenings): boolean {
  const allowed = Object.hasOwn(apps, appId) ? (apps[appId] ?? []) : []
  const list = kind === "history" || kind === "bookmarks"
  return kind !== "new" && allowed.includes(list ? "browser" : kind)
}

export function mayOpen(id: string, kind: OpenKind, places: AppPlaces): boolean {
  const space = spaceOf(id)
  if (space.kind !== "app") return opens[space.kind][kind]
  if (keepsChats(id, places.appProjects)) return opensWithChats[kind]
  return space.appId !== null && appWasAllowed(space.appId, kind, places.apps)
}

export function mayBecome(
  id: string,
  before: ProjectTabs,
  after: ProjectTabs,
  places: AppPlaces,
  returning: string | null = null,
): boolean {
  if (after.tabs === before.tabs) return true
  const held = new Set([...before.tabs.map((tab) => tab.id), returning])
  return after.tabs.every((tab) => held.has(tab.id) || mayOpen(id, tab.kind, places))
}
