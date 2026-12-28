import { validHttpUrl } from "../browser-address"

export interface OpenTab {
  readonly key: string
  readonly project: string
  readonly url: string
  readonly title: string
}

export interface VisitedPage {
  readonly id: string
  readonly url: string
  readonly title: string
  readonly at: number
}

interface ToldPage {
  readonly pageId: string
  readonly title: string
  readonly address: string
  readonly visitedAtMs: number
}

export interface ToldPages {
  readonly tabs: readonly (ToldPage & { readonly projectId: string })[]
  readonly visits: readonly ToldPage[]
  readonly complete: boolean
}

export interface PageLimits {
  readonly pages: number
  readonly idCharacters: number
  readonly titleCharacters: number
  readonly addressCharacters: number
  readonly isProject: (id: string) => boolean
}

const roomBytes = 56 * 1024

const encoder = new TextEncoder()

function cut(title: string, most: number): string {
  const letters = [...title]
  return letters.length > most ? letters.slice(0, most).join("") : title
}

export function toldPages(options: {
  readonly windowId: string
  readonly tabs: readonly OpenTab[]
  readonly visits: readonly VisitedPage[]
  readonly more: boolean
  readonly firstSeen: (tab: OpenTab) => number
  readonly limits: PageLimits
}): ToldPages {
  const { limits } = options
  let complete = !options.more
  const canBeTold = (url: string) => {
    if (validHttpUrl(url) === null) return false
    if (url.length > limits.addressCharacters) complete = false
    return url.length <= limits.addressCharacters
  }
  const latest = new Map<string, VisitedPage>()
  for (const visit of options.visits) {
    const known = latest.get(visit.url)
    if (canBeTold(visit.url) && (!known || known.at < visit.at))
      latest.set(visit.url, visit)
  }
  let room = roomBytes
  const fitting = <Page extends ToldPage>(pages: readonly Page[]): Page[] => {
    const kept: Page[] = []
    for (const page of pages) {
      room -= encoder.encode(JSON.stringify(page)).length + 1
      if (room < 0 || kept.length === limits.pages) {
        complete = false
        break
      }
      kept.push(page)
    }
    return kept
  }
  const tabs = options.tabs
    .filter((tab) => limits.isProject(tab.project) && canBeTold(tab.url))
    .map((tab) => ({
      projectId: tab.project,
      pageId: `${options.windowId}:${tab.key}`.slice(0, limits.idCharacters),
      title: cut(tab.title, limits.titleCharacters),
      address: tab.url,
      visitedAtMs: Math.round(latest.get(tab.url)?.at ?? options.firstSeen(tab)),
    }))
    .sort((left, right) => right.visitedAtMs - left.visitedAtMs)
  const visits = [...latest.values()]
    .sort((left, right) => right.at - left.at)
    .map((visit) => ({
      pageId: `${options.windowId}:visit:${visit.id}`.slice(0, limits.idCharacters),
      title: cut(visit.title, limits.titleCharacters),
      address: visit.url,
      visitedAtMs: Math.round(visit.at),
    }))
  return { tabs: fitting(tabs), visits: fitting(visits), complete }
}
