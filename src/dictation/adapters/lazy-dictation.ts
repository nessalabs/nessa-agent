import type {
  DictationController,
  DictationSnapshot,
} from "../application/dictation-controller"
import type { SpeechEngine } from "../application/ports"
import { nothingHeard, type ToldModel } from "../model/dictation"
import type { WindowDictation } from "../ui/dictation-context"

const initialSnapshot: DictationSnapshot = {
  phase: "idle",
  sessionId: null,
  heard: nothingHeard,
  startedAt: 0,
  model: null,
}

type LoadedController = Pick<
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

export function lazyDictation({
  load,
  speech,
  tell,
}: {
  load: () => Promise<LoadedController>
  speech?: Pick<SpeechEngine, "readModel" | "onModel">
  tell?: (notice: { readonly title: string; readonly body: string }) => void
}): WindowDictation["controller"] {
  let told: ToldModel | null = null
  let idleSnapshot: DictationSnapshot = initialSnapshot
  let real: LoadedController | null = null
  let loading: Promise<LoadedController> | null = null
  let pending: { readonly sessionId: string; readonly at: number } | null = null
  const listeners = new Set<() => void>()
  const shown = new Set<{ readonly sessionId: string; release: (() => void) | null }>()

  const notify = () => {
    for (const listener of [...listeners]) listener()
  }

  const refreshIdleSnapshot = () => {
    idleSnapshot = pending
      ? {
          phase: "asking",
          sessionId: pending.sessionId,
          heard: nothingHeard,
          startedAt: 0,
          model: told?.state ?? null,
        }
      : {
          phase: "idle",
          sessionId: null,
          heard: nothingHeard,
          startedAt: 0,
          model: told?.state ?? null,
        }
    notify()
  }

  const clearPending = () => {
    if (!pending) return
    pending = null
    if (!real) refreshIdleSnapshot()
  }

  const modelTold = (next: ToldModel) => {
    if (real || (told && next.order < told.order)) return
    told = next
    refreshIdleSnapshot()
  }
  const stopFollowing = speech?.onModel(modelTold)
  speech
    ?.readModel()
    .then(modelTold)
    .catch((error: unknown) => console.warn("Speech: its model could not be read", error))

  const attach = (controller: LoadedController) => {
    real = controller
    stopFollowing?.()
    controller.subscribe(notify)
    for (const entry of shown) {
      entry.release = controller.show(entry.sessionId)
    }
    notify()
  }

  return {
    snapshot: () => (real ? real.snapshot() : idleSnapshot),
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    level: () => (real ? real.level() : 0),
    press: (sessionId, at) => {
      if (real) {
        real.press(sessionId, at)
        return
      }
      if (pending) return
      pending = { sessionId, at }
      refreshIdleSnapshot()
      if (!loading) {
        loading = load().then(
          (controller) => {
            loading = null
            attach(controller)
            const queued = pending
            pending = null
            if (queued) controller.press(queued.sessionId, queued.at)
            return controller
          },
          (cause: unknown) => {
            loading = null
            clearPending()
            console.error("Dictation did not load", cause)
            tell?.({
              title: "Couldn’t start dictation",
              body: "Reopen Nessa to try again.",
            })
            throw cause
          },
        )
        loading.catch(() => {})
      }
    },
    done: () => {
      if (real) {
        real.done()
        return
      }
      clearPending()
    },
    cancel: () => {
      if (real) {
        real.cancel()
        return
      }
      clearPending()
    },
    show: (sessionId) => {
      if (real) return real.show(sessionId)
      const entry: { readonly sessionId: string; release: (() => void) | null } = {
        sessionId,
        release: null,
      }
      shown.add(entry)
      return () => {
        if (!shown.delete(entry)) return
        entry.release?.()
        if (pending?.sessionId === sessionId) {
          let stillShown = false
          for (const other of shown) {
            if (other.sessionId === sessionId) {
              stillShown = true
              break
            }
          }
          if (!stillShown) clearPending()
        }
      }
    },
    away: () => {
      if (real) real.away()
      else clearPending()
    },
    leave: (sessionId) => {
      if (real) {
        real.leave(sessionId)
        return
      }
      if (pending?.sessionId === sessionId) clearPending()
    },
  }
}
