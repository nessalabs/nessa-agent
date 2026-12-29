import {
  earlierGuide,
  type ChangedFile,
  type ChangeGuide,
} from "../../workspace/model/changes"

export interface PullGuide {
  readonly guide: ChangeGuide | null
  readonly current: boolean
}

export type GuideWork = "none" | "writing" | "asking" | "ended"

export type GuideStep = "write" | "openChat" | "readAgain"

export interface GuideOffer {
  readonly message: string
  readonly action?: { readonly label: string; readonly step?: GuideStep }
}

export function guideRequest(repository: string, number: number): string {
  return [
    `Write the guide for pull request ${repository}#${number}.`,
    "",
    "Read its changes with read_pull_changes, then save the guide with set_pull_guide. Only write the guide: don’t change any files and don’t post anything on GitHub.",
  ].join("\n")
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
      action: { label: earlier ? "Updating guide" : "Writing guide" },
    }
  if (work === "asking")
    return {
      message: "The agent writing the guide is waiting for you.",
      action: { label: "Open chat", step: "openChat" },
    }
  if (failure)
    return { message: failure, action: { label: "Try again", step: "readAgain" } }
  const write = canWrite
    ? {
        action: {
          label: earlier ? "Update guide" : "Create guide",
          step: "write" as const,
        },
      }
    : {}
  if (refused)
    return {
      message: "No agent on this computer can write it yet. Set one up in Settings.",
      ...write,
    }
  if (work === "ended")
    return { message: "The agent stopped without saving a guide.", ...write }
  return {
    message: earlier
      ? "This guide was written for earlier changes."
      : "An agent on this computer can write a guide to this pull request.",
    ...write,
  }
}
