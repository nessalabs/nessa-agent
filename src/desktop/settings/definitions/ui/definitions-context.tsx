import { createContext, useCallback, useContext, useState, type ReactNode } from "react"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import type { Changed, DefinitionsGateway } from "../application/ports"
import type { Saved } from "../model/definition"
import { refusalWords } from "../model/refusal-words"

export const DefinitionsContext = createContext<DefinitionsGateway | undefined>(undefined)

export function DefinitionsProvider({
  gateway,
  children,
}: {
  gateway: DefinitionsGateway | undefined
  children: ReactNode
}) {
  return (
    <DefinitionsContext.Provider value={gateway}>{children}</DefinitionsContext.Provider>
  )
}

export interface SavedHere {
  readonly gateway: DefinitionsGateway
  readonly all: readonly Saved[]
  readonly busy: boolean
  readAgain(): Promise<void>
  act(title: string, steps: () => Promise<Changed>): Promise<Changed>
}

const failureKey = "agents-and-skills"

export function useSavedHere(
  gateway: DefinitionsGateway,
  all: readonly Saved[],
  readAgain: () => Promise<void>,
): SavedHere {
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const [acting, setActing] = useState(0)
  const act = useCallback(
    async (title: string, steps: () => Promise<Changed>) => {
      setActing((count) => count + 1)
      resolve(failureKey)
      const answer = await steps()
      if (!answer.ok)
        raise({
          key: failureKey,
          title,
          body: refusalWords(answer.why, answer.problem),
        })
      await readAgain()
      setActing((count) => count - 1)
      return answer
    },
    [raise, resolve, readAgain],
  )
  return { gateway, all, busy: acting > 0, readAgain, act }
}

export const SavedHereContext = createContext<SavedHere | undefined>(undefined)

export function useSaved(): SavedHere {
  const here = useContext(SavedHereContext)
  if (!here) throw new Error("useSaved outside the agents and skills page")
  return here
}
