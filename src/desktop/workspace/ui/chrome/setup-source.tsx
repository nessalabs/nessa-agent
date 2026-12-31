import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { SetupSource } from "../../application/ports"
import {
  canStep,
  noSetup,
  stepSetup,
  type SetupEvent,
  type SetupState,
  type SetupStep,
} from "../../model/chat-setup"
import { useFreshReads } from "./fresh-reads"

const LOOK_AGAIN_MS = 2_000

export class SetupReads {
  private readonly states = new Map<string, SetupState>()
  private readonly listeners = new Set<() => void>()

  constructor(private readonly source: SetupSource) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(sessionId: string): SetupState {
    return this.states.get(sessionId) ?? noSetup
  }

  refresh(sessionId: string) {
    const ticket = this.get(sessionId).latest + 1
    this.apply(sessionId, { kind: "read", ticket })
    this.source.read(sessionId).then(
      (setup) => this.apply(sessionId, { kind: "told", ticket, setup }),
      (error: unknown) =>
        console.warn("How far a chat's setup is could not be read", error),
    )
  }

  look(sessionId: string) {
    this.apply(sessionId, { kind: "looked" })
    this.refresh(sessionId)
  }

  async step(sessionId: string, step: SetupStep, first?: () => Promise<boolean>) {
    if (!canStep(this.get(sessionId), step.kind)) return
    this.apply(sessionId, { kind: "asked", step: step.kind })
    const isNext = await (first?.() ?? true)
    const answer = isNext ? await this.source.step(sessionId, step) : "done"
    this.apply(sessionId, { kind: "ended", answer })
    this.refresh(sessionId)
  }

  private apply(sessionId: string, event: SetupEvent) {
    const before = this.get(sessionId)
    const after = stepSetup(before, event)
    if (after === before) return
    this.states.set(sessionId, after)
    this.listeners.forEach((listener) => listener())
  }
}

const SetupContext = createContext<SetupReads | null>(null)

export function SetupProvider({
  source,
  children,
}: {
  source: SetupSource | undefined
  children: ReactNode
}) {
  const reads = useMemo(() => (source ? new SetupReads(source) : null), [source])
  return <SetupContext.Provider value={reads}>{children}</SetupContext.Provider>
}

const unsubscribed = () => () => {}

export function useSetup(sessionId: string) {
  const reads = useContext(SetupContext)
  const state = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId) : noSetup,
  )
  const { isAway, isWorking } = useFreshReads(sessionId, reads)
  const isRunning = state.setup?.state === "running"
  useEffect(() => {
    if (!isRunning || isAway) return
    const again = window.setInterval(() => reads?.refresh(sessionId), LOOK_AGAIN_MS)
    return () => window.clearInterval(again)
  }, [reads, sessionId, isRunning, isAway])
  return useMemo(
    () => ({
      state,
      isWorking,
      step: (step: SetupStep, first?: () => Promise<boolean>) =>
        reads?.step(sessionId, step, first) ?? Promise.resolve(),
    }),
    [reads, sessionId, state, isWorking],
  )
}
