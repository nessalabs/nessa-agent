import {
  createContext,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { ComposerDictation } from "../../ui/composer-dictation"
import { openSession } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { undoneAt, wordsAt } from "../../workspace/application/usecases/composer-speech"
import type {
  DictationController,
  DictationSnapshot,
} from "../../../dictation/application/dictation-controller"
import type { SpokenBoxes } from "../application/spoken-boxes"
import { SpokenKeys } from "./spoken-keys"

export interface WindowDictation {
  readonly controller: Pick<
    DictationController,
    "snapshot" | "subscribe" | "level" | "press" | "done" | "cancel" | "show" | "leave"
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

function received({ model }: DictationSnapshot): number {
  return model?.kind === "getting" ? model.received / Math.max(1, model.total) : 0
}

export function useComposerDictation(sessionId: string): ComposerDictation | undefined {
  const dictation = useWindowDictation()
  const { controller, boxes, snapshot, titleOf } = dictation ?? {}
  const dispatch = useWorkspaceDispatch()
  const at = useWorkspaceSelector(({ workspace }) => wordsAt(workspace, sessionId))
  const undone = useWorkspaceSelector(({ workspace }) => undoneAt(workspace, sessionId))
  const speakingIn = snapshot?.sessionId ?? null
  const title = useWorkspaceSelector(() =>
    speakingIn === null || speakingIn === sessionId
      ? ""
      : titleOf?.(speakingIn)?.trim() || "a new chat",
  )
  useEffect(() => controller?.show(sessionId), [controller, sessionId])
  return useMemo((): ComposerDictation | undefined => {
    if (!controller || !boxes || !snapshot) return undefined
    const acts = {
      press: (caret: number) => controller.press(sessionId, caret),
      cancel: () => controller.cancel(),
      undo: () => {
        if (undone !== null) dispatch(workspaceActions.speechRestored({ sessionId }))
        return undone
      },
    }
    if (speakingIn !== null && speakingIn !== sessionId)
      return {
        ...acts,
        phase: "elsewhere",
        title,
        hears: snapshot.phase === "listening" || snapshot.phase === "finishing",
        goBack: () => {
          const box = boxes.find(speakingIn)
          if (box) box.show()
          else void dispatch(openSession({ sessionId: speakingIn }))
        },
      }
    const { phase, heard, startedAt } = snapshot
    switch (phase) {
      case "idle":
      case "asking":
        return { ...acts, phase }
      case "getting":
        return { ...acts, phase, progress: received(snapshot) }
      case "listening":
      case "finishing":
        return {
          ...acts,
          phase,
          at: at ?? 0,
          heard,
          startedAt,
          level: () => controller.level(),
          done: () => controller.done(),
        }
    }
  }, [controller, boxes, snapshot, speakingIn, sessionId, title, at, undone, dispatch])
}
