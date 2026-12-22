/**
 * The window's voice call, for whichever pane shows it: the controller
 * composition made (`main.tsx`), and its snapshot as React state. Without a
 * provider — the sample preview, a test — there is no call to start, and
 * the composer offers no voice button.
 */
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { VoiceKeyDialog } from "../../settings/ui/voice-key-button"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import type { WatchedVoiceKey } from "../adapters/watched-voice-key"
import type { VoiceDecisionsSession } from "../application/ports"
import type { VoiceController, VoiceSnapshot } from "../application/voice-controller"
import { voiceCallOpen } from "../model/phase"

interface Voice {
  readonly controller: VoiceController
  readonly start: (sessionId: string) => void
  readonly startDecisions: (
    session: VoiceDecisionsSession,
  ) => Promise<"started" | "refused" | "unavailable">
}

const VoiceContext = createContext<Voice | undefined>(undefined)

export function callElsewhere(snapshot: VoiceSnapshot, sessionId: string): boolean {
  return (
    voiceCallOpen(snapshot.phase) &&
    (snapshot.decisionsCall || snapshot.sessionId !== sessionId)
  )
}

type Talk =
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "decisions"; readonly session: VoiceDecisionsSession }

const noSubscription = () => () => {}
const noCall = () => undefined
const notShown = () => false

/**
 * The window has one call. Talk in a chat while a call talks to another
 * would end that call, so the person is asked first, once for the window:
 * the question names the chat whose call ends (`title`, by its session).
 *
 * A call needs an OpenAI key, so the window asks the gateway whether one is
 * saved before Talk is pressed (`keys`). With none saved Talk asks for the
 * key at once and shows no call at all until it is saved, rather than a call
 * that connects and is then refused. A call the gateway refuses all the same
 * (the key was removed meanwhile, or the answer is not in yet) says so in
 * the chat as before.
 *
 * A call goes on while no pane shows its chat, so one that fails or drops
 * then has no pane to say so in. The window says it instead, with the way
 * back to the chat (`showChat`), where the chat's own notice offers the fix.
 */
export function VoiceProvider({
  controller,
  keys,
  title,
  showChat,
  children,
}: {
  controller: VoiceController | undefined
  keys?: WatchedVoiceKey
  title?: (sessionId: string) => string | null
  showChat?: (sessionId: string) => void
  children: ReactNode
}) {
  const subscribe = controller
    ? (listener: () => void) => controller.subscribe(listener)
    : noSubscription
  const snapshot = useSyncExternalStore(
    subscribe,
    controller ? () => controller.snapshot() : noCall,
  )
  const chatShown = useSyncExternalStore(
    subscribe,
    controller ? () => controller.chatShown() : notShown,
  )
  const [asked, setAsked] = useState<{ readonly sessionId: string } | null>(null)
  const [keyFor, setKeyFor] = useState<(Talk & { readonly intent: number }) | null>(null)
  const vaultSettled = useVaultSettled()
  const unlock = useVaultUnlock()
  useEffect(() => {
    void keys?.read()
  }, [keys, vaultSettled])
  const refusedForKey = snapshot?.phase === "failed" && snapshot.fix === "key"
  useEffect(() => {
    if (refusedForKey) keys?.missing()
  }, [keys, refusedForKey])
  const intent = useRef(0)
  const lastDecisions = useRef<VoiceDecisionsSession | null>(null)
  const talk = useCallback(
    async (target: Talk): Promise<"started" | "refused" | "unavailable"> => {
      if (!controller) return "unavailable"
      if (target.kind === "decisions") lastDecisions.current = target.session
      const mine = ++intent.current
      if (keys && keys.known() !== true) {
        const now = await keys.read()
        if (intent.current !== mine) return "refused"
        if (now.kind === "read" && !now.keySaved) {
          setKeyFor({ ...target, intent: mine })
          return "refused"
        }
      }
      if (target.kind === "decisions") {
        if (target.session.active?.() === false) return "refused"
        return controller.startDecisions(target.session)
      }
      await controller.start(target.sessionId)
      return "started"
    },
    [controller, keys],
  )
  const start = useCallback(
    (sessionId: string) => {
      if (!controller) return
      if (callElsewhere(controller.snapshot(), sessionId)) {
        intent.current += 1
        setAsked({ sessionId })
      } else void talk({ kind: "chat", sessionId })
    },
    [controller, talk],
  )
  const startDecisions = useCallback(
    (session: VoiceDecisionsSession) => talk({ kind: "decisions", session }),
    [talk],
  )
  const voice = useMemo(
    () => (controller ? { controller, start, startDecisions } : undefined),
    [controller, start, startDecisions],
  )
  const moving =
    asked !== null && snapshot !== undefined && callElsewhere(snapshot, asked.sessionId)
      ? {
          to: asked,
          from: snapshot.sessionId,
          fromDecisions: snapshot.decisionsCall,
        }
      : null
  const stale = asked !== null && moving === null
  useEffect(() => {
    if (stale) setAsked(null)
  }, [stale])
  const named = (sessionId: string | null) =>
    sessionId === null ? "" : (title?.(sessionId)?.trim() ?? "")
  const ended =
    snapshot !== undefined &&
    (snapshot.phase === "failed" || snapshot.phase === "dropped")
      ? snapshot.decisionsCall
        ? {
            kind: "decisions" as const,
            phase: snapshot.phase,
            notice: snapshot.notice ?? "The call ended.",
            fix: snapshot.fix,
          }
        : snapshot.sessionId !== null && !chatShown
          ? {
              kind: "chat" as const,
              sessionId: snapshot.sessionId,
              notice: snapshot.notice ?? "The call ended.",
            }
          : null
      : null
  return (
    <VoiceContext.Provider value={voice}>
      {children}
      {controller && moving ? (
        <Dialog
          open
          onOpenChange={(next) => {
            if (!next) setAsked(null)
          }}
          size="sm"
          title="Move the call here?"
          description={
            moving.fromDecisions
              ? "Nessa holds one call at a time. Your Decisions call will end."
              : named(moving.from)
                ? `Nessa holds one call at a time. Your call in “${named(moving.from)}” will end.`
                : "Nessa holds one call at a time. Your other call will end."
          }
          showCloseButton={false}
          data-voice-move=""
          footer={
            <>
              <DialogClose asChild>
                <Button variant="outline">Cancel</Button>
              </DialogClose>
              <Button
                data-voice-move-action="confirm"
                onClick={() => {
                  setAsked(null)
                  void talk({ kind: "chat", sessionId: moving.to.sessionId })
                }}
              >
                Talk here
              </Button>
            </>
          }
        />
      ) : controller && ended ? (
        <Dialog
          open
          onOpenChange={(next) => {
            if (!next) controller.dismiss()
          }}
          size="sm"
          title={
            ended.kind === "decisions"
              ? ended.phase === "failed"
                ? "Couldn’t start the Decisions call"
                : "The Decisions call ended"
              : named(ended.sessionId)
                ? `The call in “${named(ended.sessionId)}” ended`
                : "The call ended"
          }
          description={ended.notice}
          showCloseButton={false}
          data-voice-ended=""
          footer={
            <>
              {ended.kind === "chat" && showChat ? (
                <Button
                  variant="outline"
                  data-voice-ended-action="open"
                  onClick={() => showChat(ended.sessionId)}
                >
                  Open chat
                </Button>
              ) : ended.kind === "decisions" && ended.fix === "unlock" ? (
                <Button
                  variant="outline"
                  data-voice-fix="unlock"
                  onClick={() => {
                    const session = lastDecisions.current
                    void unlock().then((unlocked) => {
                      controller.dismiss()
                      if (unlocked && session && session.active?.() !== false) {
                        void talk({ kind: "decisions", session })
                      }
                    })
                  }}
                >
                  Unlock
                </Button>
              ) : ended.kind === "decisions" && ended.fix === "key" ? (
                <Button
                  variant="outline"
                  data-voice-fix="key"
                  onClick={() => {
                    const session = lastDecisions.current
                    controller.dismiss()
                    if (session && session.active?.() !== false) {
                      setKeyFor({ kind: "decisions", session, intent: ++intent.current })
                    }
                  }}
                >
                  Add key
                </Button>
              ) : ended.kind === "decisions" &&
                ended.phase === "dropped" &&
                lastDecisions.current !== null &&
                lastDecisions.current.active?.() !== false ? (
                <Button
                  variant="outline"
                  data-voice-fix="again"
                  onClick={() => {
                    const session = lastDecisions.current
                    controller.dismiss()
                    if (session && session.active?.() !== false) {
                      void talk({ kind: "decisions", session })
                    }
                  }}
                >
                  Call again
                </Button>
              ) : null}
              <DialogClose asChild>
                <Button data-voice-ended-action="ok">OK</Button>
              </DialogClose>
            </>
          }
        />
      ) : controller && keyFor !== null ? (
        <VoiceKeyDialog
          forCall
          onClose={(saved) => {
            setKeyFor(null)
            if (intent.current !== keyFor.intent) return
            intent.current += 1
            if (saved) {
              if (keyFor.kind === "decisions") {
                if (keyFor.session.active?.() !== false) {
                  void controller.startDecisions(keyFor.session)
                }
              } else {
                void controller.start(keyFor.sessionId)
              }
            }
          }}
        />
      ) : null}
    </VoiceContext.Provider>
  )
}

export function useVoiceController(): VoiceController | undefined {
  return useContext(VoiceContext)?.controller
}

export function useVoiceStart(): ((sessionId: string) => void) | undefined {
  return useContext(VoiceContext)?.start
}

export function useVoiceStartDecisions():
  | ((session: VoiceDecisionsSession) => Promise<"started" | "refused" | "unavailable">)
  | undefined {
  return useContext(VoiceContext)?.startDecisions
}

/** The call as it stands; undefined without a controller. */
export function useVoiceSnapshot(): VoiceSnapshot | undefined {
  const controller = useVoiceController()
  return useSyncExternalStore(
    controller ? (listener) => controller.subscribe(listener) : noSubscription,
    controller ? () => controller.snapshot() : noCall,
  )
}
