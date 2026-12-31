import {
  bounds,
  maxLibraryPage,
  maxLibraryQueryCharacters,
  ProductMethod,
  simulatorLimits,
} from "../generated/product.js"
import { fieldShapes } from "../generated/field-shapes.js"
import { longestWait, ordinaryWaitMs } from "../domain/method-waits.js"
import { mismatch } from "../protocol/product-shape.js"

export const docPieceBytes = 32 * 1024
export const terminalInputLimit = 32 * 1024

export const credentialBounds = {
  principalIdBytes: bounds.maxPrincipalIdBytes,
} as const

export const issueBounds = {
  titleBytes: bounds.maxIssueTitleBytes,
  textBytes: bounds.maxIssueTextBytes,
} as const

export const browserPageBounds = {
  pages: bounds.maxBrowserPages,
  idCharacters: bounds.maxBrowserPageIdCharacters,
  titleCharacters: bounds.maxBrowserPageTitleCharacters,
  addressCharacters: bounds.maxBrowserPageAddressCharacters,
  isProject(id: string): boolean {
    return mismatch(id, fieldShapes["Project.projectId"], "projectId") === undefined
  },
} as const

export const bookmarkBounds = {
  stepsAtOnce: bounds.maxBookmarkSteps,
  foldersDeep: bounds.maxBookmarkFoldersDeep,
  nameCharacters: bounds.maxBookmarkNameCharacters,
  addressCharacters: bounds.maxBookmarkAddressCharacters,
} as const

export const artifactBounds = {
  nameBytes: bounds.maxArtifactNameBytes,
  quoteBytes: bounds.maxArtifactQuoteBytes,
  anchorContextCharacters: bounds.maxArtifactAnchorContextCharacters,
  versions: bounds.maxArtifactVersions,
  commentTextBytes: bounds.maxArtifactCommentTextBytes,
  commentTextPattern: bounds.artifactCommentTextPattern,
  libraryPage: maxLibraryPage,
  libraryQueryCharacters: maxLibraryQueryCharacters,
} as const

export const simulatorBounds = simulatorLimits

export const mcpAppDeadlines = Object.freeze({
  callToolMs: longestWait(ProductMethod.McpAppsCallTool, {}) ?? ordinaryWaitMs,
  readResourceMs: longestWait(ProductMethod.McpAppsGetResource, {}) ?? ordinaryWaitMs,
  fetchResourceMs: bounds.mcpResourceTicketMs,
})

export const copiesBounds = {
  foundAtOnce: fieldShapes["CopiesFindParams.artifactIds"].maxItems,
} as const

export const pageBounds = {
  nameCharacters: fieldShapes["PageFirst.name"].maxLength,
} as const

export const viewBounds = {
  messageCharacters: fieldShapes["SessionViewPress.words"].maxLength,
} as const

export const localPageBounds = {
  messageBytes: bounds.maxRequestFrameBytes,
  pathCharacters: fieldShapes["LocalPagesRequestParams.path"].maxLength,
  headers: fieldShapes["LocalPagesRequestParams.headers"].maxItems,
  headerNameCharacters: fieldShapes["LocalPageHeader.name"].maxLength,
  headerValueCharacters: fieldShapes["LocalPageHeader.value"].maxLength,
  bodyBytes:
    Math.floor(fieldShapes["LocalPagesRequestParams.body"].maxLength / 4) * 3 - 1,
} as const

type PersonInviteFault = "email" | "displayName"
const inviteFields = [
  ["email", fieldShapes["InvitesCreateParams.email"]],
  ["displayName", fieldShapes["InvitesCreateParams.displayName"]],
] as const

export function personInviteFault(invite: {
  readonly email: string
  readonly displayName?: string
}): PersonInviteFault | undefined {
  const faulty = inviteFields.find(
    ([field, shape]) =>
      invite[field] !== undefined && mismatch(invite[field], shape, field) !== undefined,
  )
  return faulty?.[0]
}

export function conversationTitle(text: string): string | null {
  const line = text.replace(/[\s\p{Cc}]+/gu, " ").trim()
  const cut = Array.from(line).slice(0, bounds.maxConversationRenameCharacters)
  return cut.join("").trimEnd() || null
}
