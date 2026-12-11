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
import { VoiceKeyDialog } from "../../settings/ui/voice-key-row"
import { useVaultSettled } from "../../../vault"
import type { WatchedVoiceKey } from "../adapters/watched-voice-key"
import type { VoiceDecision } from "../application/ports"
import type { VoiceController, VoiceSnapshot } from "../application/voice-controller"

interface Voice {
  readonly controller: VoiceController
  /**
   * Starts a call about a chat, or about one of its decisions, asking first
   * when it would end another.
   */
  readonly start: (sessionId: string, decision?: VoiceDecision) => void
}

const VoiceContext = createContext<Voice | undefined>(undefined)

/**
 * Whether a call is open and is about something else than `sessionId`'s
 * chat, or than its decision `askId` when one is named.
 */
export function callElsewhere(
  snapshot: VoiceSnapshot,
  sessionId: string,
  askId: string | null = null,
): boolean {
  switch (snapshot.phase) {
    case "connecting":
    case "listening":
    case "working":
    case "speaking":
    case "paused":
      return snapshot.sessionId !== sessionId || snapshot.askId !== askId
    case "idle":
    case "failed":
    case "dropped":
      return false
  }
}

/** A Talk: the chat, and the decision when the call is about one. */
interface Talk {
  readonly sessionId: string
  readonly decision?: VoiceDecision
}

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
 * A decision call says it on its own call toggle instead.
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
  // The chat Talk was pressed in while a call talks to another.
  const [asked, setAsked] = useState<Talk | null>(null)
  // The chat Talk was pressed in with no key saved: the key is asked for,
  // and saving it starts the call there.
  const [keyFor, setKeyFor] = useState<(Talk & { intent: number }) | null>(null)
  // Whether a key is saved is asked as the window opens, and again once
  // Nessa is unlocked, since a locked vault cannot say.
  const vaultSettled = useVaultSettled()
  useEffect(() => {
    void keys?.read()
  }, [keys, vaultSettled])
  // A call refused for want of a key means none is saved, whatever was heard.
  const refusedForKey = snapshot?.phase === "failed" && snapshot.fix === "key"
  useEffect(() => {
    if (refusedForKey) keys?.missing()
  }, [keys, refusedForKey])
  // The newest Talk. Talk waits on the gateway before it starts a call; a
  // Talk pressed meanwhile, or a key dialog dismissed, leaves the older
  // one stale, and a stale Talk starts nothing.
  const intent = useRef(0)
  /** Starts the call, or asks for the key first when the gateway said none is saved. */
  const talk = useCallback(
    async ({ sessionId, decision }: Talk) => {
      if (!controller) return
      const mine = ++intent.current
      // Unless the gateway last said a key is saved, it is asked now: a key
      // saved elsewhere since counts, and a window that could not ask before
      // (Nessa was locked, just unlocked) asks before showing a call that the
      // gateway would refuse. A read it refuses (still locked) lets the call
      // try, and the refusal offers its own fix.
      if (keys && keys.known() !== true) {
        const now = await keys.read()
        if (intent.current !== mine) return
        if (now.kind === "read" && !now.keySaved) {
          setKeyFor({ sessionId, decision, intent: mine })
          return
        }
      }
      void controller.start(sessionId, decision)
    },
    [controller, keys],
  )
  const start = useCallback(
    (sessionId: string, decision?: VoiceDecision) => {
      if (!controller) return
      const wanted = { sessionId, decision }
      if (callElsewhere(controller.snapshot(), sessionId, decision?.askId ?? null)) {
        // Asking about the move supersedes a Talk still waiting on the gateway.
        intent.current += 1
        setAsked(wanted)
      } else void talk(wanted)
    },
    [controller, talk],
  )
  const voice = useMemo(
    () => (controller ? { controller, start } : undefined),
    [controller, start],
  )
  // The question stands only while there is a call elsewhere to end: one
  // that ended meanwhile (on the pill, or dropped) takes the question with it.
  const moving =
    asked !== null &&
    snapshot !== undefined &&
    callElsewhere(snapshot, asked.sessionId, asked.decision?.askId ?? null)
      ? { to: asked, from: snapshot.sessionId }
      : null
  const stale = asked !== null && moving === null
  useEffect(() => {
    if (stale) setAsked(null)
  }, [stale])
  const named = (sessionId: string | null) =>
    sessionId === null ? "" : (title?.(sessionId)?.trim() ?? "")
  const ended =
    snapshot !== undefined &&
    (snapshot.phase === "failed" || snapshot.phase === "dropped") &&
    snapshot.sessionId !== null &&
    snapshot.askId === null &&
    !chatShown
      ? { sessionId: snapshot.sessionId, notice: snapshot.notice ?? "The call ended." }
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
            named(moving.from)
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
                  void talk(moving.to)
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
            named(ended.sessionId)
              ? `The call in “${named(ended.sessionId)}” ended`
              : "The call ended"
          }
          description={ended.notice}
          showCloseButton={false}
          data-voice-ended=""
          footer={
            <>
              {showChat ? (
                <Button
                  variant="outline"
                  data-voice-ended-action="open"
                  onClick={() => showChat(ended.sessionId)}
                >
                  Open chat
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
            // Dismissed, the Talk is over: a save that finishes later keeps
            // the key but starts no call.
            if (intent.current !== keyFor.intent) return
            intent.current += 1
            if (saved) void controller.start(keyFor.sessionId, keyFor.decision)
          }}
        />
      ) : null}
    </VoiceContext.Provider>
  )
}

export function useVoiceController(): VoiceController | undefined {
  return useContext(VoiceContext)?.controller
}

/** Starts a call about a chat or one of its decisions, asking first when it would end another; undefined without a controller. */
export function useVoiceStart():
  ((sessionId: string, decision?: VoiceDecision) => void) | undefined {
  return useContext(VoiceContext)?.start
}

/** The call as it stands; undefined without a controller. */
export function useVoiceSnapshot(): VoiceSnapshot | undefined {
  const controller = useVoiceController()
  return useSyncExternalStore(
    controller ? (listener) => controller.subscribe(listener) : noSubscription,
    controller ? () => controller.snapshot() : noCall,
  )
}
