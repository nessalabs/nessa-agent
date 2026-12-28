import {
  boardCards,
  type CardShape,
  type FeedPhase,
  type ProjectCopy,
} from "./issue-copy"

export interface GatewayCopy<C extends CardShape & { readonly projectId: string }, D> {
  readonly gatewayId: string
  readonly copy: ProjectCopy<C, D>
}

export type ProjectOf = (gatewayId: string, projectId: string) => string

export interface ProjectCounts {
  readonly byProject: Readonly<Record<string, number>>
  readonly total: number
  readonly known: boolean
}

export function projectCounts<C extends CardShape & { readonly projectId: string }, D>(
  copies: readonly GatewayCopy<C, D>[],
  projectOf: ProjectOf,
): ProjectCounts {
  const byProject: Record<string, number> = {}
  let total = 0
  const open = copies.filter(({ copy }) => copy.phase !== "ended")
  let known = open.length > 0
  for (const { gatewayId, copy } of open) {
    if (!copy.counts) {
      known = false
      continue
    }
    for (const [projectId, open] of Object.entries(copy.counts)) {
      byProject[projectOf(gatewayId, projectId)] = open
      total += open
    }
  }
  return { byProject, total, known }
}

export interface EveryCard<C> {
  readonly card: C
  readonly gatewayId: string
  readonly project: string
}

export function everyCards<C extends CardShape & { readonly projectId: string }, D>(
  copies: readonly GatewayCopy<C, D>[],
  projectOf: ProjectOf,
): EveryCard<C>[] {
  const cards: EveryCard<C>[] = []
  for (const { gatewayId, copy } of copies) {
    const counts = copy.counts
    for (const card of boardCards(copy)) {
      if (counts && !Object.hasOwn(counts, card.projectId)) continue
      cards.push({ card, gatewayId, project: projectOf(gatewayId, card.projectId) })
    }
  }
  return cards
}

const phaseOrder: readonly FeedPhase[] = ["down", "catchingUp", "loading", "idle", "live"]

export function everyPhase<C extends CardShape & { readonly projectId: string }, D>(
  copies: readonly GatewayCopy<C, D>[],
): FeedPhase {
  const open = copies.filter(({ copy }) => copy.phase !== "ended")
  if (open.length === 0) return copies.length > 0 ? "ended" : "idle"
  let worst: FeedPhase = "live"
  for (const { copy } of open) {
    if (phaseOrder.indexOf(copy.phase) < phaseOrder.indexOf(worst)) worst = copy.phase
  }
  return worst
}
