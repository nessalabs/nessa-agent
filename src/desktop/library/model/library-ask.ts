import { channelOnGateway } from "../../workspace/model/project-join"
import { parseQualifiedId, qualifyEntityId } from "../../workspace/model/gateway-id"
import type { Channel } from "../../workspace/model/workspace-index"
import type {
  LibraryAsk,
  LibraryCursor,
  LibraryKind,
  LibraryReach,
} from "../../workspace/model/artifact-library"
import type { LibraryRow } from "./library-row"

export type LibraryFrom = "anyone" | "mine" | "shared"

export type LibraryType = "any" | LibraryKind

export type LibraryScope =
  { readonly kind: "all" } | { readonly kind: "project"; readonly project: string }

export interface LibraryQuestion {
  readonly scope: LibraryScope
  readonly from: LibraryFrom
  readonly type: LibraryType
  readonly query: string
}

export type { LibraryAsk, LibraryCursor }

export const LIBRARY_PAGE = 60

export const QUERY_MAX = 128

export const everything: LibraryQuestion = {
  scope: { kind: "all" },
  from: "anyone",
  type: "any",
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

export const fromChoices = Object.keys(fromNames) as readonly LibraryFrom[]

export function queryOf(typed: string): string {
  return [...typed.trim()].slice(0, QUERY_MAX).join("")
}

export function sameQuestion(a: LibraryQuestion, b: LibraryQuestion): boolean {
  return (
    a.from === b.from &&
    a.type === b.type &&
    a.query === b.query &&
    a.scope.kind === b.scope.kind &&
    (a.scope.kind === "all" ||
      (b.scope.kind === "project" && a.scope.project === b.scope.project))
  )
}

export function askFor(
  question: LibraryQuestion,
  gatewayId: string,
  channels: readonly Pick<Channel, "id" | "places">[],
  cursor?: LibraryCursor,
): LibraryAsk | null {
  let channelId: string | undefined
  if (question.scope.kind === "project") {
    const project = question.scope.project
    const channel = channels.find((each) => each.id === project)
    const placed = channel ? channelOnGateway(channel, gatewayId) : undefined
    if (placed === undefined) return null
    channelId = parseQualifiedId(placed).rawId
  }
  const reach = reachOf[question.from]
  const query = queryOf(question.query)
  return {
    sort: "newest",
    limit: LIBRARY_PAGE,
    ...(cursor ? { cursor } : {}),
    ...(channelId !== undefined ? { channelId } : {}),
    ...(reach ? { reach } : {}),
    ...(question.type !== "any" ? { kind: question.type } : {}),
    ...(query !== "" ? { query } : {}),
  }
}

export function projectOf(
  row: Pick<LibraryRow, "gatewayId" | "channelId">,
  channels: readonly Pick<Channel, "id" | "name" | "places">[],
): Pick<Channel, "id" | "name"> | undefined {
  if (row.channelId === undefined) return undefined
  const placed = qualifyEntityId(row.gatewayId, row.channelId)
  return channels.find(
    (channel) =>
      channel.id === placed || channelOnGateway(channel, row.gatewayId) === placed,
  )
}
