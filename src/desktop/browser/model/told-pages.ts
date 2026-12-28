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

export const mostPages = 200
const longestTitle = 256
const longestAddress = 2048
const longestId = 256
const roomBytes = 56 * 1024

const project = /^(default|ch_[a-z2-7]{10})$/
const encoder = new TextEncoder()

function cut(title: string): string {
  const letters = [...title]
  return letters.length > longestTitle ? letters.slice(0, longestTitle).join("") : title
}

export function toldPages(options: {
  readonly windowId: string
  readonly tabs: readonly OpenTab[]
  readonly visits: readonly VisitedPage[]
  readonly more: boolean
  readonly firstSeen: (tab: OpenTab) => number
}): ToldPages {
  let complete = !options.more
  const canBeTold = (url: string) => {
    if (validHttpUrl(url) === null) return false
    if (url.length > longestAddress) complete = false
    return url.length <= longestAddress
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
      if (room < 0 || kept.length === mostPages) {
        complete = false
        break
      }
      kept.push(page)
    }
    return kept
  }
  const tabs = options.tabs
    .filter((tab) => project.test(tab.project) && canBeTold(tab.url))
    .map((tab) => ({
      projectId: tab.project,
      pageId: `${options.windowId}:${tab.key}`.slice(0, longestId),
      title: cut(tab.title),
      address: tab.url,
      visitedAtMs: Math.round(latest.get(tab.url)?.at ?? options.firstSeen(tab)),
    }))
    .sort((left, right) => right.visitedAtMs - left.visitedAtMs)
  const visits = [...latest.values()]
    .sort((left, right) => right.at - left.at)
    .map((visit) => ({
      pageId: `${options.windowId}:visit:${visit.id}`.slice(0, longestId),
      title: cut(visit.title),
      address: visit.url,
      visitedAtMs: Math.round(visit.at),
    }))
  return { tabs: fitting(tabs), visits: fitting(visits), complete }
}
