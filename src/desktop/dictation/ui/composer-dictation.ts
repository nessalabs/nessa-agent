import { useEffect, useMemo } from "react"
import type { DictationSnapshot } from "../../../dictation/application/dictation-controller"
import { useWindowDictation } from "../../../dictation/ui/dictation-context"
import type { ComposerDictation } from "../../ui/composer-dictation"
import { openSession } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { undoneAt, wordsAt } from "../../workspace/application/usecases/composer-speech"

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
