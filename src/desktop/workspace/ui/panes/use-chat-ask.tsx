import { Suspense, useCallback, useRef, useState, type ReactNode } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectAnswerableDecisions,
  selectTranscript,
} from "../../adapters/store/selectors"

export const chatAskSurface = lazySurface("Question", () => import("./chat-ask"))

export interface ChatAskPart {
  readonly shown: string | undefined
  readonly placeholder?: string
  readonly onEnter: () => void
  readonly say: (words: string, isAlone: boolean) => "taken" | "held" | "message"
}

export interface ChatAskProps {
  readonly sessionId: string
  readonly text: string
  readonly onTextChange: (text: string) => void
  readonly isAsking: boolean
  readonly onPart: (part: ChatAskPart | undefined) => void
}

export interface ChatAskBox {
  readonly ask?: { readonly card: ReactNode; readonly onEnter?: () => void }
  readonly placeholder?: string
  readonly onPress: () => void
  readonly say: ChatAskPart["say"]
}

export function useChatAsk(
  sessionId: string,
  text: string,
  onTextChange: (text: string) => void,
): ChatAskBox {
  const isWaiting = useWorkspaceSelector(
    (state) =>
      selectAnswerableDecisions(state).some((each) => each.sessionId === sessionId) ||
      !!selectTranscript(state, sessionId)?.questions?.some((each) => each.loading),
  )
  const part = useRef<ChatAskPart | null>(undefined)
  const pressedFor = useRef<string>(undefined)
  const [placeholder, setPlaceholder] = useState<string>()
  const onPart = useCallback((next: ChatAskPart | undefined) => {
    part.current = next ?? null
    setPlaceholder(next?.placeholder)
  }, [])
  const onEnter = useCallback(() => part.current?.onEnter(), [])
  const onPress = () => {
    pressedFor.current = part.current?.shown
  }
  const isPressedFor = (shown: string | undefined) => pressedFor.current === shown
  if (!isWaiting)
    return { onPress, say: () => (isPressedFor(undefined) ? "message" : "held") }
  const isAsking = placeholder !== undefined
  return {
    ask: {
      card: (
        <SurfaceBoundary place="inline">
          <Suspense fallback={null}>
            <chatAskSurface.Surface
              sessionId={sessionId}
              text={text}
              onTextChange={onTextChange}
              isAsking={isAsking}
              onPart={onPart}
            />
          </Suspense>
        </SurfaceBoundary>
      ),
      ...(isAsking ? { onEnter } : {}),
    },
    ...(isAsking ? { placeholder } : {}),
    onPress,
    say: (words, isAlone) => {
      const now = part.current
      if (now === undefined)
        return chatAskSurface.load().kind === "failed" ? "message" : "held"
      if (now === null) return "message"
      return isPressedFor(now.shown) ? now.say(words, isAlone) : "held"
    },
  }
}
