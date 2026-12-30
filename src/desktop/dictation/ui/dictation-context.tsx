import {
  createContext,
  useContext,
  useEffect,
  useMemo,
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
import { sessionOf } from "../../workspace/application/workspace-state"
import type {
  DictationController,
  DictationSnapshot,
} from "../../../dictation/application/dictation-controller"

const DictationContext = createContext<DictationController | undefined>(undefined)

export function DictationProvider({
  controller,
  children,
}: {
  controller: DictationController | undefined
  children: ReactNode
}) {
  return (
    <DictationContext.Provider value={controller}>{children}</DictationContext.Provider>
  )
}

const noSubscription = () => () => {}

function received({ model }: DictationSnapshot): number {
  return model?.kind === "getting" ? model.received / Math.max(1, model.total) : 0
}

export function useComposerDictation(sessionId: string): ComposerDictation | undefined {
  const controller = useContext(DictationContext)
  const dispatch = useWorkspaceDispatch()
  const snapshot = useSyncExternalStore(
    controller ? (listener) => controller.subscribe(listener) : noSubscription,
    () => controller?.snapshot(),
  )
  const at = useWorkspaceSelector(({ workspace }) => wordsAt(workspace, sessionId))
  const undone = useWorkspaceSelector(({ workspace }) => undoneAt(workspace, sessionId))
  const speakingIn = snapshot?.sessionId ?? null
  const title = useWorkspaceSelector(({ workspace }) =>
    speakingIn === null || speakingIn === sessionId
      ? ""
      : sessionOf(workspace, speakingIn)?.title.trim() || "a new chat",
  )
  useEffect(() => controller?.show(sessionId), [controller, sessionId])
  return useMemo((): ComposerDictation | undefined => {
    if (!controller || !snapshot) return undefined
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
        goBack: () => void dispatch(openSession({ sessionId: speakingIn })),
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
  }, [controller, snapshot, speakingIn, sessionId, title, at, undone, dispatch])
}
