import type { Answered } from "./answered"
import { localPage } from "./service"

export interface FoundServer {
  readonly port: number
  readonly program: string
  readonly folder?: string
  readonly onLocalhost: boolean
}

export interface FoundServers {
  readonly items: readonly FoundServer[]
  readonly hasMore: boolean
}

export interface FoundNow extends FoundServers {
  readonly couldNotLook: boolean
}

export const noServers: FoundServers = { items: [], hasMore: false }

export function afterLook(
  before: FoundServers | undefined,
  answer: Answered<FoundServers>,
): FoundNow {
  if (answer.ok) return { ...answer.value, couldNotLook: false }
  const isOver = answer.why !== "unanswered"
  return { ...(isOver ? noServers : (before ?? noServers)), couldNotLook: !isOver }
}

export function whereOf({ folder, onLocalhost }: FoundServer): string {
  const where = folder === undefined ? "In this chat’s folder" : `In ${folder}`
  return onLocalhost ? where : `${where}, not on localhost`
}

export const foundPageOf = ({ port, onLocalhost }: FoundServer): string | undefined =>
  onLocalhost ? localPage(port) : undefined
