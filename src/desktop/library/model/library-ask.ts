import { appName } from "../../installed-apps/model/app-name"
import { channelOnGateway, rootsOf } from "../../workspace/model/project-join"
import { parseQualifiedId, qualifyEntityId } from "../../workspace/model/gateway-id"
import type { Channel } from "../../workspace/model/workspace-index"
import type {
  LibraryAsk,
  LibraryKind,
  LibraryReach,
  LibrarySort,
} from "../../workspace/model/artifact-library"
import type { FolderRef } from "./library-place"
import type { LibraryRow } from "./library-row"

export type LibraryFrom = "anyone" | "mine" | "shared"

export type LibraryType = "any" | LibraryKind

export type LibraryScope =
  { readonly kind: "all" } | { readonly kind: "project"; readonly project: string }

export interface LibraryQuestion {
  readonly sort: LibrarySort
  readonly scope: LibraryScope
  readonly folder: FolderRef | null
  readonly from: LibraryFrom
  readonly type: LibraryType
  readonly app: string | null
  readonly query: string
}

export type { LibraryAsk }

export const LIBRARY_PAGE = 60

export const everything: LibraryQuestion = {
  sort: "newest",
  scope: { kind: "all" },
  folder: null,
  from: "anyone",
  type: "any",
  app: null,
  query: "",
}

export const fromNames: Readonly<Record<LibraryFrom, string>> = {
  anyone: "Anyone",
  mine: "Made for me",
  shared: "Shared with me",
}

const reachOf: Readonly<Record<LibraryFrom, LibraryReach | undefined>> = {
  anyone: undefined,
  mine: "own",
  shared: "share",
}

export const typeNames: Readonly<Record<LibraryType, string>> = {
  any: "Any type",
  document: "Documents",
  page: "Pages",
  dashboard: "Dashboards",
  investigation: "Investigations",
  text: "Text",
  word: "Word",
  spreadsheet: "Spreadsheets",
  slides: "Slides",
  pdf: "PDFs",
  image: "Images",
  video: "Video",
  audio: "Audio",
  code: "Code",
  data: "Data",
  archive: "Archives",
  other: "Other files",
}

export const kindNames: Readonly<Record<LibraryKind, string>> = {
  document: "Document",
  page: "Page",
  dashboard: "Dashboard",
  investigation: "Investigation",
  text: "Text",
  word: "Word",
  spreadsheet: "Spreadsheet",
  slides: "Slides",
  pdf: "PDF",
  image: "Image",
  video: "Video",
  audio: "Audio",
  code: "Code",
  data: "Data",
  archive: "Archive",
  other: "File",
}

export const typeChoices = Object.keys(typeNames) as readonly LibraryType[]

export function typeOffers(
  kinds: readonly LibraryKind[] | null,
  chosen: LibraryType,
): readonly LibraryType[] {
  if (kinds === null) return typeChoices
  return typeChoices.filter(
    (choice) => choice === "any" || choice === chosen || kinds.includes(choice),
  )
}

export const fromChoices = Object.keys(fromNames) as readonly LibraryFrom[]

export const anyApp = "*"

export function appOffers(
  apps: readonly string[] | null,
  rows: readonly Pick<LibraryRow, "app">[],
  chosen: string | null,
): readonly string[] {
  const known = apps ?? rows.flatMap((row) => (row.app === undefined ? [] : [row.app]))
  const offered = new Set(chosen === null ? known : [...known, chosen])
  return offered.size === 0 ? [] : [anyApp, ...[...offered].sort()]
}

export function appChoiceName(choice: string): string {
  return choice === anyApp ? "Any app" : appName(choice)
}

export function appOfChoice(choice: string): string | null {
  return choice === anyApp ? null : choice
}

export function queryOf(typed: string, queryCharacters: number): string {
  return [...typed.trim()].slice(0, queryCharacters).join("")
}

export function askFor(
  question: LibraryQuestion,
  gatewayId: string,
  channels: readonly Pick<Channel, "id" | "places">[],
  queryCharacters: number,
): LibraryAsk | null {
  const { folder } = question
  if (folder !== null && folder.gatewayId !== gatewayId) return null
  let channelId: string | undefined
  if (question.scope.kind === "project") {
    const project = question.scope.project
    const channel = channels.find((each) => each.id === project)
    const placed = channel ? channelOnGateway(channel, gatewayId) : undefined
    if (placed === undefined) return null
    channelId = parseQualifiedId(placed).rawId
  }
  const reach = reachOf[question.from]
  const query = queryOf(question.query, queryCharacters)
  return {
    sort: question.sort,
    limit: LIBRARY_PAGE,
    ...(channelId !== undefined ? { channelId } : {}),
    ...(folder !== null ? { folderId: folder.folderId } : {}),
    ...(reach ? { reach } : {}),
    ...(question.type !== "any" ? { kind: question.type } : {}),
    ...(question.app !== null ? { app: question.app } : {}),
    ...(query !== "" ? { query } : {}),
  }
}

export function projectOf(
  row: { readonly gatewayId: string; readonly channelId?: string },
  channels: readonly Channel[],
): Channel | undefined {
  if (row.channelId === undefined) return undefined
  const placed = qualifyEntityId(row.gatewayId, row.channelId)
  const root = rootsOf(channels).get(placed) ?? placed
  return channels.find((channel) => channel.id === root)
}
