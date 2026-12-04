/**
 * A channel being made: what the "New channel" flow asks, one question at a
 * time, before it asks the source to make it. A channel holds what a new
 * conversation in it starts with (its model and access), the folder its
 * agents work in, and notes and files every agent in it is told.
 *
 * The flow asks in a fixed order (`channelSteps`). An answered step folds into
 * a line that can be clicked to change it; the next unanswered one is asked.
 * Only the name must be given: a channel with no chosen folder gets one made
 * for it, and notes and resources may be left empty.
 */
import type { AccessMode } from "./access"
import type { Channel, ChannelOwner, ModelRef } from "./workspace-index"

/** The questions, in the order they are asked. */
export const channelSteps = [
  "name",
  "owner",
  "folder",
  "coordinator",
  "issues",
  "model",
  "notes",
  "resources",
] as const
export type ChannelStep = (typeof channelSteps)[number]

/**
 * The questions a window asks: all of them where it has the system's pickers
 * and its gateway takes an issue source; without pickers, no folder or
 * resources, since only a picker names a path, and the channel works in a
 * folder made for it; without issue sources, the channel keeps its own.
 */
export function channelStepsFor(
  making: {
    readonly pickable: boolean
    readonly sources: boolean
  },
  owners: number = 0,
): readonly ChannelStep[] {
  return channelSteps.filter(
    (step) =>
      (making.pickable || (step !== "folder" && step !== "resources")) &&
      (making.sources || step !== "issues") &&
      (owners > 1 || step !== "owner"),
  )
}

/**
 * One owner the gateway says the person may give a new channel to
 * (`owner.choices`): themself (`name` null), then each team they reach.
 * The window offers these as they are and never filters them.
 */
export interface OwnerOption {
  readonly owner: ChannelOwner
  readonly name: string | null
  readonly people: number
}

/**
 * Where a new channel takes its issues from: absent, Nessa keeps them; a
 * GitHub repository (owner/name) makes them a read-only mirror of its issues.
 */
export interface ChannelIssues {
  readonly kind: "github"
  readonly repository: string
}

/** What a resource is, as the picker that chose it said. */
export type ResourceKind = "file" | "folder"

/**
 * The protocol's bounds (`x-channelRules`), as the flow checks them before
 * asking. The model does not import the client, so the gateway adapter's
 * test holds these equal to the client's published `channelRules`.
 */
export const channelRules = {
  maxNameChars: 80,
  maxNotesBytes: 8_192,
  maxResources: 32,
  maxResourceBytes: 16_384,
  maxPathBytes: 4_096,
} as const

export interface ChannelDraft {
  readonly name: string
  /** A folder the person chose; null has the source make one. */
  readonly folder: string | null
  readonly model: ModelRef
  readonly access: AccessMode
  /** Whether the channel starts with a coordinator; on unless turned off. */
  readonly coordinator: boolean
  readonly notes: string
  /** Absolute files and folders, in the order they were added, none twice. */
  readonly resources: readonly string[]
  /** Owning gateway ID when creating a channel in a multi-gateway workspace. */
  /**
   * The project this channel is the twin of on a box: the Mac gateway's
   * identity and the root's index id there (project-place.md).
   */
  readonly twinOf?: {
    readonly gateway: string
    readonly channel: string
    readonly coordinator?: string
  }
  readonly gatewayId?: string
  /** Absent: the channel keeps its own issues. */
  readonly issues?: ChannelIssues
  /** Who owns it; absent, the person making it. */
  readonly owner?: ChannelOwner
}

/** A draft before anything is answered, starting on `model`. */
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

/** The name as it is kept: trimmed; null when it is not one a channel can have. */
export function channelName(text: string): string | null {
  const name = text.trim()
  // eslint-disable-next-line no-control-regex
  if (name === "" || /[\u0000-\u001f\u007f-\u009f]/.test(name)) return null
  return nameFits(name) ? name : null
}

/** Whether a name, once trimmed, is short enough: counted in characters, not UTF-16 units. */
export function nameFits(text: string): boolean {
  return [...text.trim()].length <= channelRules.maxNameChars
}

/** Whether the notes fit what a channel keeps. */
export function notesFit(notes: string): boolean {
  return bytes(notes) <= channelRules.maxNotesBytes
}

/**
 * `resources` with `added` after them: each path once, in order, as many as
 * fit. What did not fit is left out and counted.
 */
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

/** Whether the draft can be made: it has a name, and notes that fit. */
export function canCreate(draft: ChannelDraft): boolean {
  return channelName(draft.name) !== null && notesFit(draft.notes)
}

/** The channels already working in `folder`, besides any being made. */
export function channelsIn(
  channels: readonly Channel[],
  folder: string | null,
): readonly Channel[] {
  return folder === null ? [] : channels.filter((channel) => channel.folder === folder)
}

/** The last part of a path, as a row names a file or folder. */
export function pathName(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "")
  return trimmed.split(/[\\/]/).pop() || trimmed
}

/** A path under the person's home, written from `~`. */
export function homeShort(path: string, home: string | null): string {
  if (!home) return path
  const base = home.replace(/[\\/]+$/, "")
  return path === base || path.startsWith(`${base}/`) || path.startsWith(`${base}\\`)
    ? `~${path.slice(base.length)}`
    : path
}

/**
 * Why a source did not make a channel, by kind. The flow says each in its own
 * words, at the step it is about.
 */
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
  | "forbidden"
  | "unavailable"
  /** Where it runs changed since the window read it (`channel.setHome`). */
  | "place-changed"
  /** The box it would start on is not the person's any more. */
  | "box-not-found"
  | "folder-too-large"
  | "copy-lost"
  /** A project whose issues stay with its owner: it cannot move yet. */
  | "holds-issues"

/** The step a failure sends the person back to; null when it is no one step's. */
export function failureStep(failure: ChannelFailure): ChannelStep | null {
  switch (failure) {
    case "folder-not-found":
    case "folder-not-a-directory":
    case "folder-refused":
      return "folder"
    case "resource-not-found":
      return "resources"
    case "issues-source-not-found":
    case "issues-source-not-connected":
    case "issues-source-unauthorized":
    case "issues-source-unreachable":
      return "issues"
    case "invalid":
    case "limit":
    case "conflict":
    case "forbidden":
    case "unavailable":
    case "place-changed":
    case "box-not-found":
    case "folder-too-large":
    case "copy-lost":
    case "holds-issues":
      return null
  }
}

/** What the flow says about a failure. */
export function failureText(failure: ChannelFailure): string {
  switch (failure) {
    case "folder-not-found":
      return "That folder isn’t there any more. Choose another, or have one made."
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
      return "You have as many channels as Nessa keeps."
    case "conflict":
      return "This channel was already made differently. Close this and start again."
    case "invalid":
      return "Something here isn’t one a channel can hold. Check the name and notes."
    case "forbidden":
      return "This window can’t make channels, or give one to that team."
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
