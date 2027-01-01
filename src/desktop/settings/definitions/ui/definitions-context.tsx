import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import { needsUse } from "../application/changes"
import { newDesk, type Desk, type OnDesk } from "../application/desk"
import type { Changed, DefinitionsGateway, SavedBy, ToSave } from "../application/ports"
import type { Ref, Saved } from "../model/definition"
import { refusalWords, type Refusal } from "../model/refusal-words"

const DesksContext = createContext<Map<string, Desk> | undefined>(undefined)

export function useDesk(gatewayId: string): Desk {
  const desks = useContext(DesksContext)
  const [own] = useState(() => desks?.get(gatewayId) ?? newDesk())
  desks?.set(gatewayId, own)
  return own
}

export const useOnDesk = (desk: Desk): OnDesk =>
  useSyncExternalStore(desk.subscribe, desk.read)

export type GatewayOf = (gatewayId: string) => DefinitionsGateway

export const DefinitionsContext = createContext<GatewayOf | undefined>(undefined)

export function DefinitionsProvider({
  gatewayOf,
  children,
}: {
  gatewayOf: GatewayOf | undefined
  children: ReactNode
}) {
  const [desks] = useState(() => new Map<string, Desk>())
  return (
    <DesksContext.Provider value={desks}>
      <DefinitionsContext.Provider value={gatewayOf}>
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
  act(title: string, steps: () => Promise<Changed>, own?: OwnWords): Promise<Changed>
  tell(title: string, answer: Changed): void
  saveAndUse(
    title: string,
    item: Ref & Pick<Saved, "inUse">,
    what: ToSave,
    by: SavedBy,
    own?: OwnWords,
  ): Promise<Changed>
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
  const { acting } = useOnDesk(desk)
  useEffect(() => desk.shownBy(readAgain), [desk, readAgain])
  const tell = useCallback(
    (title: string, answer: Changed, own?: OwnWords) => {
      if (answer.ok) return
      const body = own?.[answer.why] ?? refusalWords(answer.why, answer.problem)
      raise({ key: failureKey, title, body })
    },
    [raise],
  )
  const act = useCallback(
    (title: string, steps: () => Promise<Changed>, own?: OwnWords) =>
      desk.during(async () => {
        resolve(failureKey)
        const answer = await steps()
        tell(title, answer, own)
        await desk.readAgain()
        return answer
      }),
    [desk, resolve, tell],
  )
  const saveAndUse = useCallback(
    (
      title: string,
      item: Ref & Pick<Saved, "inUse">,
      what: ToSave,
      by: SavedBy,
      own?: OwnWords,
    ) =>
      desk.during(async () => {
        const saved = await act(title, () => gateway.save(item, what, by), own)
        if (!needsUse(saved)) return saved
        const { version } = saved.now
        await act(`Version ${version} is saved, but not in use`, () =>
          gateway.use(item, version, item.inUse),
        )
        return saved
      }),
    [desk, act, gateway],
  )
  return { gateway, all, desk, busy: acting > 0, act, tell, saveAndUse }
}

export const SavedHereContext = createContext<SavedHere | undefined>(undefined)

export function useSaved(): SavedHere {
  const here = useContext(SavedHereContext)
  if (!here) throw new Error("useSaved outside the agents and skills page")
  return here
}
