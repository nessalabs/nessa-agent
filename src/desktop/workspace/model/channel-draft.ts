import type { AccessMode } from "./access"
import type { ChannelOwner, ModelRef } from "./workspace-index"

export interface OwnerOption {
  readonly owner: ChannelOwner
  readonly name: string | null
  readonly people: number
}

export interface ChannelIssues {
  readonly kind: "github"
  readonly repository: string
}

export type ResourceKind = "file" | "folder"

export const channelRules = {
  maxNameChars: 80,
  maxNotesBytes: 8_192,
  maxResources: 32,
  maxResourceBytes: 16_384,
  maxPathBytes: 4_096,
} as const

export interface ChannelDraft {
  readonly name: string
  readonly folder: string | null
  readonly model: ModelRef
  readonly access: AccessMode
  readonly coordinator: boolean
  readonly notes: string
  readonly resources: readonly string[]
  readonly twinOf?: {
    readonly gateway: string
    readonly channel: string
    readonly coordinator?: string
  }
  readonly gatewayId?: string
  readonly issues?: ChannelIssues
  readonly owner?: ChannelOwner
}

export function emptyDraft(model: ModelRef): ChannelDraft {
  return {
    name: "",
    folder: null,
    coordinator: true,
    model,
    access: "ask",
    notes: "",
    resources: [],
  }
}

const bytes = (text: string) => new TextEncoder().encode(text).length

export function channelName(text: string): string | null {
  const name = text.trim()
  if (name === "" || /\p{Cc}/u.test(name)) return null
  return nameFits(name) ? name : null
}

export function nameFits(text: string): boolean {
  return [...text.trim()].length <= channelRules.maxNameChars
}

export function notesFit(notes: string): boolean {
  return bytes(notes) <= channelRules.maxNotesBytes
}

export function withResources(
  resources: readonly string[],
  added: readonly string[],
): { readonly resources: readonly string[]; readonly leftOut: number } {
  const kept = [...resources]
  let total = kept.reduce((sum, path) => sum + bytes(path), 0)
  let leftOut = 0
  for (const path of added) {
    if (kept.includes(path)) continue
    const size = bytes(path)
    if (
      kept.length >= channelRules.maxResources ||
      size > channelRules.maxPathBytes ||
      total + size > channelRules.maxResourceBytes
    ) {
      leftOut += 1
      continue
    }
    kept.push(path)
    total += size
  }
  return { resources: kept, leftOut }
}

export function canCreate(draft: ChannelDraft): boolean {
  return channelName(draft.name) !== null && notesFit(draft.notes)
}

export function pathName(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "")
  return trimmed.split(/[\\/]/).pop() || path
}

export type ChannelFailure =
  | "folder-not-found"
  | "folder-not-a-directory"
  | "folder-refused"
  | "resource-not-found"
  | "issues-source-not-found"
  | "issues-source-not-connected"
  | "issues-source-unauthorized"
  | "issues-source-unreachable"
  | "limit"
  | "conflict"
  | "invalid"
  | "not_allowed"
  | "unavailable"
  | "place-changed"
  | "box-not-found"
  | "folder-too-large"
  | "copy-lost"
  | "holds-issues"

export function failureText(failure: ChannelFailure): string {
  switch (failure) {
    case "folder-not-found":
      return "That folder isn’t there any more. Choose another, or use a new folder."
    case "folder-not-a-directory":
      return "That’s a file, not a folder. Choose a folder."
    case "folder-refused":
      return "Agents can’t work there. Choose a folder inside your projects instead."
    case "resource-not-found":
      return "One of the files or folders isn’t there any more. Remove it and try again."
    case "issues-source-not-found":
      return "GitHub has no such repository for this sign-in. Choose another, or keep issues in Nessa."
    case "issues-source-not-connected":
      return "Connect GitHub in Settings first, or keep issues in Nessa."
    case "issues-source-unauthorized":
      return "GitHub refused this sign-in for that repository. Choose another, or keep issues in Nessa."
    case "issues-source-unreachable":
      return "GitHub didn’t answer. Try again, or keep issues in Nessa."
    case "limit":
      return "You have as many projects as Nessa keeps."
    case "conflict":
      return "This project was already made differently. Close this and start again."
    case "invalid":
      return "Something here isn’t one a project can hold. Check the name and instructions."
    case "not_allowed":
      return "This window can’t make projects, or give one to that group."
    case "unavailable":
      return "Nessa didn’t answer. Try again."
    case "place-changed":
      return "Where it runs changed elsewhere. Look again and pick."
    case "box-not-found":
      return "That cloud box isn’t yours any more."
    case "folder-too-large":
      return "This project’s folder is too big to copy to the cloud box."
    case "copy-lost":
      return "The project’s files didn’t arrive whole. Try again."
    case "holds-issues":
      return "Its issues can’t move with it yet."
  }
}
