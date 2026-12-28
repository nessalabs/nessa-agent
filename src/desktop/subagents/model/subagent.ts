import type { Activity, Message } from "../../workspace/model/transcript"

export const subagentActivities = ["working", "planning", "stuck", "idle"] as const
export type SubagentActivity = (typeof subagentActivities)[number]

export const subagentLifecycles = ["starting", "open", "closing", "closed"] as const
export type SubagentLifecycle = (typeof subagentLifecycles)[number]

export type TagHue = 1 | 2 | 3 | 4 | 5

export interface SubagentTag {
  readonly id: string
  readonly name: string
  readonly hue: TagHue
}

export interface SubagentProgress {
  readonly done: number
  readonly total: number
}

export interface SubagentModel {
  readonly provider: string
  readonly modelId: string
}

export interface Subagent {
  readonly id: string
  readonly name: string
  readonly seed: string
  readonly tags: readonly SubagentTag[]
  readonly headline: string
  readonly activity: SubagentActivity
  readonly lifecycle: SubagentLifecycle
  readonly since: number
  readonly model?: SubagentModel
  readonly progress?: SubagentProgress
  readonly conversation: {
    readonly messages: readonly Message[]
    readonly activity: Activity | null
  }
}

export const activityLabels: Record<SubagentActivity, string> = {
  working: "Working",
  planning: "Planning",
  stuck: "Stuck",
  idle: "Idle",
}

export const activityTones = {
  working: "active",
  planning: "neutral",
  stuck: "warning",
  idle: "neutral",
} as const

export function progressFraction(progress: SubagentProgress | undefined): number {
  if (!progress || progress.total <= 0 || !Number.isFinite(progress.done)) return 0
  return progress.done / progress.total
}

export function byActivity(subagents: readonly Subagent[]): readonly Subagent[] {
  return subagents
    .map((subagent, index) => ({ subagent, index }))
    .sort((a, b) => {
      const byState =
        subagentActivities.indexOf(a.subagent.activity) -
        subagentActivities.indexOf(b.subagent.activity)
      if (byState !== 0) return byState
      if (a.subagent.activity === "working") {
        const byProgress =
          progressFraction(b.subagent.progress) - progressFraction(a.subagent.progress)
        if (byProgress !== 0) return byProgress
      }
      return a.index - b.index
    })
    .map(({ subagent }) => subagent)
}

export function rowStatus(subagent: Subagent): {
  readonly word: string
  readonly tone: "neutral" | "warning" | "active"
} {
  switch (subagent.lifecycle) {
    case "starting":
      return { word: "Starting", tone: "active" }
    case "closing":
      return { word: "Closing", tone: "warning" }
    case "closed":
      return { word: "Closed", tone: "neutral" }
    case "open":
      return {
        word: activityLabels[subagent.activity],
        tone: activityTones[subagent.activity],
      }
  }
}

export interface SubagentGroup {
  readonly id: "ongoing" | "ended"
  readonly label: string
  readonly subagents: readonly Subagent[]
}

export function subagentGroups(subagents: readonly Subagent[]): readonly SubagentGroup[] {
  const ended = (subagent: Subagent) =>
    subagent.lifecycle === "closing" || subagent.lifecycle === "closed"
  const groups: SubagentGroup[] = [
    { id: "ongoing", label: "Ongoing", subagents: subagents.filter((s) => !ended(s)) },
    { id: "ended", label: "Ended", subagents: subagents.filter(ended) },
  ]
  return groups.filter((group) => group.subagents.length > 0)
}
