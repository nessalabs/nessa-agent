import {
  earlierGuide,
  type ChangedFile,
  type ChangeGuide,
} from "../../workspace/model/changes"

export interface PullGuide {
  readonly guide: ChangeGuide | null
  readonly current: boolean
}

export interface PullAt {
  readonly head: string
  readonly base: string
}

export interface HeldGuide {
  readonly at: PullAt
  readonly guide: PullGuide | null
}

export type GuideWork = "none" | "writing" | "asking" | "ended"

export type GuideStep = "write" | "openChat" | "readAgain"

export interface GuideOffer {
  readonly title?: string
  readonly message: string
  readonly actions?: readonly { readonly label: string; readonly step: GuideStep }[]
}

export function guideRequest(repository: string, number: number): string {
  return [
    `Write the guide for pull request ${repository}#${number}.`,
    "",
    "Read its changes with read_pull_changes, then save the guide with set_pull_guide. Only write the guide: don’t change any files and don’t post anything on GitHub.",
  ].join("\n")
}

export function heldFor(held: HeldGuide, { head, base }: PullAt): boolean {
  return held.at.head === head && held.at.base === base
}

export function guideAt(held: HeldGuide, at: PullAt | null): PullGuide | null {
  return (
    held.guide && {
      ...held.guide,
      current: held.guide.current && at !== null && heldFor(held, at),
    }
  )
}

export function shownPullGuide(
  held: PullGuide | null,
  files: readonly ChangedFile[],
): { readonly guide: ChangeGuide | null; readonly stale: boolean } {
  if (!held?.guide) return { guide: null, stale: false }
  return held.current
    ? { guide: held.guide, stale: false }
    : { guide: earlierGuide(held.guide, files), stale: true }
}

const openChat = { label: "Open chat", step: "openChat" } as const

export const guideSought: GuideOffer = {
  title: "Looking for a guide…",
  message: "Guides are kept on this computer.",
}

export const newerGuideSought: GuideOffer = {
  message: "Looking for a guide to these changes…",
}

export function guideOffer({
  held,
  work,
  failure,
  refused,
  canWrite,
}: {
  readonly held: PullGuide | null
  readonly work: GuideWork
  readonly failure: string | null
  readonly refused: boolean
  readonly canWrite: boolean
}): GuideOffer | null {
  const earlier = held?.guide != null
  if (earlier && held.current) return null
  if (work === "writing")
    return {
      message: earlier
        ? "An agent is updating the guide."
        : "An agent is reading the changes and writing the guide.",
      actions: [openChat],
    }
  if (work === "asking")
    return {
      message: "The agent writing the guide is waiting for you.",
      actions: [openChat],
    }
  if (failure)
    return {
      title: "The guide could not be read",
      message: failure,
      actions: [{ label: "Try again", step: "readAgain" }],
    }
  const write = canWrite
    ? [{ label: earlier ? "Update guide" : "Create guide", step: "write" as const }]
    : []
  const actions = work === "ended" ? [...write, openChat] : write
  if (refused)
    return {
      message: "No agent on this computer can write it yet. Set one up in Settings.",
      actions,
    }
  if (earlier)
    return {
      message:
        work === "ended"
          ? "The agent stopped. This guide was written for earlier changes."
          : "This guide was written for earlier changes.",
      actions,
    }
  return {
    message:
      work === "ended"
        ? "The agent stopped without saving a guide."
        : "An agent on this computer can write a guide to this pull request.",
    actions,
  }
}
