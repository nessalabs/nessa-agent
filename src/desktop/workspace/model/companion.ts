import { toolIds, type ProjectTool } from "../../tools/model/tools.ts"

export interface CompanionRef {
  readonly appId: string | null
  readonly view: string
}

export interface CompanionToRemove extends CompanionRef {
  readonly at?: string
}

export type CompanionLends = "everything" | "reading" | "nothing"

export interface CompanionUse {
  readonly number: number
  readonly tool: string
  readonly sent: readonly CompanionUseNumber[]
  readonly answered?: readonly CompanionUseNumber[]
}

export interface CompanionUseNumber {
  readonly name: string
  readonly value: number
}

export interface Companion extends CompanionRef {
  readonly at?: string
  readonly title: string
  readonly status?: string
  readonly lends?: CompanionLends
  readonly lastUse?: CompanionUse
}

export const simulatorView = "simulator"
export const servicesView = "services"
export const keysView = "keys"
export const databaseView = "database"
export const requestsView = "requests"

export const toolViews: Readonly<Record<ProjectTool, string>> = {
  services: servicesView,
  keys: keysView,
  database: databaseView,
  api: requestsView,
}

export const toolOf = ({ appId, view }: CompanionRef): ProjectTool | undefined =>
  appId === null ? toolIds.find((tool) => toolViews[tool] === view) : undefined

export const isServices = ({ appId, view }: CompanionRef) =>
  appId === null && view === servicesView

export const isKeys = ({ appId, view }: CompanionRef) =>
  appId === null && view === keysView

export const isDatabase = ({ appId, view }: CompanionRef) =>
  appId === null && view === databaseView

export const isRequests = ({ appId, view }: CompanionRef) =>
  appId === null && view === requestsView

export function companionKey({ appId, view }: CompanionRef): string {
  return `${appId ?? ""}/${view}`
}

export function companionNamed(
  companions: readonly Companion[] | undefined,
  ref: CompanionRef,
): Companion | undefined {
  const key = companionKey(ref)
  return companions?.find((each) => companionKey(each) === key)
}

export function companionLabel({ title, status }: Companion): string {
  return status === undefined ? title : `${title}, ${status}`
}

export function withCompanion(
  companions: readonly Companion[] | undefined,
  companion: Companion,
): readonly Companion[] {
  const all = companions ?? []
  const key = companionKey(companion)
  return companionNamed(all, companion)
    ? all.map((each) => (companionKey(each) === key ? companion : each))
    : [...all, companion]
}

export function opensFrom(
  companions: readonly Companion[],
  { isHere }: { isHere: boolean },
): readonly Companion[] {
  return companions.filter((each) => isHere && !isServices(each))
}

export const servicesAt = (
  companions: readonly Companion[] | undefined,
): string | undefined => companions?.find(isServices)?.at
