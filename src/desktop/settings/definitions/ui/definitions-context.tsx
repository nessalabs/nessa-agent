import { createContext, useCallback, useContext, useState, type ReactNode } from "react"
import type { DefinitionsGetResult } from "@nessa/client/internal"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import { needsUse } from "../application/changes"
import type { Changed, DefinitionsGateway, ToSave } from "../application/ports"
import type { Ref, Saved } from "../model/definition"
import type { Look } from "../model/look"
import { refusalWords, type Refusal } from "../model/refusal-words"

export type OneTab = "text" | "skills" | "versions" | "turns"

export type Place =
  | { readonly at: "list" }
  | { readonly at: "one"; readonly ref: Ref; readonly tab: OneTab }
  | { readonly at: "new"; readonly ref: Ref; readonly look: Look }

export interface Draft {
  readonly description: string
  readonly body: string
}

export interface VersionText {
  readonly about: DefinitionsGetResult
  readonly file: string
  readonly header: string
  readonly body: string
}

export interface Work {
  readonly draft: Draft
  readonly from?: {
    readonly version: number
    readonly latest: number
    readonly text: VersionText
  }
}

export interface Desk {
  kept?: { readonly place: Place; readonly work: Work }
}

const DesksContext = createContext<WeakMap<DefinitionsGateway, Desk> | undefined>(
  undefined,
)

export function useDesk(gateway: DefinitionsGateway): Desk {
  const desks = useContext(DesksContext)
  const [own] = useState<Desk>(() => desks?.get(gateway) ?? {})
  desks?.set(gateway, own)
  return own
}

export const DefinitionsContext = createContext<DefinitionsGateway | undefined>(undefined)

export function DefinitionsProvider({
  gateway,
  children,
}: {
  gateway: DefinitionsGateway | undefined
  children: ReactNode
}) {
  const around = useContext(DesksContext)
  const [own] = useState(() => around ?? new WeakMap<DefinitionsGateway, Desk>())
  return (
    <DesksContext.Provider value={own}>
      <DefinitionsContext.Provider value={gateway}>
        {children}
      </DefinitionsContext.Provider>
    </DesksContext.Provider>
  )
}

export interface SavedHere {
  readonly gateway: DefinitionsGateway
  readonly all: readonly Saved[]
  readonly desk: Desk
  readonly busy: boolean
  readAgain(): Promise<void>
  act(title: string, steps: () => Promise<Changed>, own?: OwnWords): Promise<Changed>
  tell(title: string, answer: Changed): void
  saveAndUse(title: string, item: Saved, what: ToSave): Promise<Changed>
}

export type OwnWords = Readonly<Partial<Record<Refusal, string>>>

const failureKey = "agents-and-skills"

export function useSavedHere(
  gateway: DefinitionsGateway,
  all: readonly Saved[],
  desk: Desk,
  readAgain: () => Promise<void>,
): SavedHere {
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const [count, setActing] = useState(0)
  const tell = useCallback(
    (title: string, answer: Changed, own?: OwnWords) => {
      if (answer.ok) return
      const body = own?.[answer.why] ?? refusalWords(answer.why, answer.problem)
      raise({ key: failureKey, title, body })
    },
    [raise],
  )
  const acting = useCallback(async <T,>(work: () => Promise<T>): Promise<T> => {
    setActing((count) => count + 1)
    try {
      return await work()
    } finally {
      setActing((count) => count - 1)
    }
  }, [])
  const act = useCallback(
    (title: string, steps: () => Promise<Changed>, own?: OwnWords) =>
      acting(async () => {
        resolve(failureKey)
        const answer = await steps()
        tell(title, answer, own)
        await readAgain()
        return answer
      }),
    [acting, resolve, tell, readAgain],
  )
  const saveAndUse = useCallback(
    (title: string, item: Saved, what: ToSave) =>
      acting(async () => {
        const saved = await act(title, () => gateway.save(item, what))
        if (!needsUse(saved)) return saved
        const { version } = saved.now
        await act(`Version ${version} is saved, but not in use`, () =>
          gateway.use(item, version, item.inUse),
        )
        return saved
      }),
    [acting, act, gateway],
  )
  return { gateway, all, desk, busy: count > 0, readAgain, act, tell, saveAndUse }
}

export const SavedHereContext = createContext<SavedHere | undefined>(undefined)

export function useSaved(): SavedHere {
  const here = useContext(SavedHereContext)
  if (!here) throw new Error("useSaved outside the agents and skills page")
  return here
}
