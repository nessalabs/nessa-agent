import { useCallback, useContext, useEffect, useRef, useState } from "react"
import type { Environment } from "../model/environment-reach"
import { EnvironmentTarget, useEnvironments } from "./environment-context"
import { EnvironmentsContext, type EnvironmentGateways } from "./environments-provider"

export type EnvironmentList<T> =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "offline" }
  | { readonly kind: "ready"; readonly list: T }

export interface ListHere<T> {
  readonly environment: Environment
  readonly gateways: EnvironmentGateways
  readonly state: EnvironmentList<T>
  readAgain(): Promise<void>
}

const reading = { kind: "reading" } as const

export function useListsFrom<T>(
  ids: readonly string[],
  read: (id: string) => Promise<T>,
  asOf = 0,
): { stateOf(id: string): EnvironmentList<T>; readAgain(id: string): Promise<void> } {
  const [states, setStates] = useState<ReadonlyMap<string, EnvironmentList<T>>>(new Map())
  const asked = useRef(new Map<string, number>())
  const readOne = useCallback(
    async (id: string) => {
      const turn = (asked.current.get(id) ?? 0) + 1
      asked.current.set(id, turn)
      let next: EnvironmentList<T>
      try {
        next = { kind: "ready", list: await read(id) }
      } catch {
        next = { kind: "unread" }
      }
      if (asked.current.get(id) !== turn) return
      setStates((held) => new Map(held).set(id, next))
    },
    [read],
  )
  const reachable = ids.join("\n")
  useEffect(() => {
    const turns = asked.current
    const readAll = () => {
      for (const id of reachable.split("\n")) if (id !== "") void readOne(id)
    }
    readAll()
    window.addEventListener("focus", readAll)
    return () => {
      window.removeEventListener("focus", readAll)
      for (const [id, turn] of turns) turns.set(id, turn + 1)
    }
  }, [reachable, readOne, asOf])
  return { stateOf: (id) => states.get(id) ?? reading, readAgain: readOne }
}

export function useEnvironmentLists<T>(
  read: (gateways: EnvironmentGateways) => Promise<T>,
  asOf = 0,
): { readonly lists: readonly ListHere<T>[]; readonly areSeveral: boolean } {
  const source = useContext(EnvironmentsContext)?.source
  const target = useContext(EnvironmentTarget)
  const own = useEnvironments().filter((each) => !each.isOrganization)
  const readFrom = useCallback(
    async (id: string) => {
      if (!source) throw new Error("No environments")
      return read(source.gatewaysOf(id))
    },
    [source, read],
  )
  const { stateOf, readAgain } = useListsFrom(
    source ? own.filter((each) => each.online).map((each) => each.id) : [],
    readFrom,
    asOf,
  )
  if (!source) return { lists: [], areSeveral: false }
  return {
    areSeveral: target === undefined && own.length > 1,
    lists: own
      .filter((each) => target === undefined || each.id === target)
      .map((environment) => ({
        environment,
        gateways: source.gatewaysOf(environment.id),
        state: environment.online ? stateOf(environment.id) : { kind: "offline" },
        readAgain: () => readAgain(environment.id),
      })),
  }
}
