import {
  createContext,
  useContext,
  useLayoutEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type {
  DictationController,
  DictationSnapshot,
} from "../application/dictation-controller"
import type { SpokenBoxes } from "../application/spoken-boxes"
import { SpokenKeys } from "./spoken-keys"

export interface WindowDictation {
  readonly controller: Pick<
    DictationController,
    | "snapshot"
    | "subscribe"
    | "level"
    | "press"
    | "done"
    | "cancel"
    | "show"
    | "leave"
    | "away"
  >
  readonly boxes: SpokenBoxes
  readonly titleOf: (sessionId: string) => string | null
}

const DictationContext = createContext<WindowDictation | undefined>(undefined)

const KeysContext = createContext<SpokenKeys | undefined>(undefined)

export function DictationProvider({
  dictation,
  children,
}: {
  dictation: WindowDictation | undefined
  children: ReactNode
}) {
  const [keys] = useState(() => new SpokenKeys())
  useLayoutEffect(() => keys.listen(window), [keys])
  return (
    <KeysContext.Provider value={keys}>
      <DictationContext.Provider value={dictation}>{children}</DictationContext.Provider>
    </KeysContext.Provider>
  )
}

export const useSpokenKeys = () => useContext(KeysContext)

const noSubscription = () => () => {}

export function useWindowDictation():
  (WindowDictation & { readonly snapshot: DictationSnapshot }) | undefined {
  const dictation = useContext(DictationContext)
  const controller = dictation?.controller
  const snapshot = useSyncExternalStore(
    controller ? (listener) => controller.subscribe(listener) : noSubscription,
    () => controller?.snapshot(),
  )
  return useMemo(
    () => (dictation && snapshot ? { ...dictation, snapshot } : undefined),
    [dictation, snapshot],
  )
}
