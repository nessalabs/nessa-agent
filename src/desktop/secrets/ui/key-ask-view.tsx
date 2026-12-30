import { createContext, Suspense, useContext, useEffect } from "react"
import {
  AgentViewCard,
  KEY_NOT_NOW,
  KEY_READY,
  waitsForKey,
  type AgentView,
  type KeyAsk,
} from "../../../conversation"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { SecretsContext, useChatKeys } from "./secrets-context"

const giveKeySurface = lazySurface("Giving a key", () => import("./give-key"))

const none: ReadonlySet<string> = new Set()

export const AsksInKeys = createContext(none)

export function KeyAskView({
  view,
  sessionId,
  isHere,
  disabled,
  onAnswer,
}: {
  view: AgentView & { key: KeyAsk }
  sessionId: string
  isHere: boolean
  disabled: boolean
  onAnswer: (action: string) => void
}) {
  const gateway = useContext(SecretsContext)
  const inKeys = useContext(AsksInKeys)
  const nothing = () => {}
  const waits = isHere && waitsForKey(view)
  useEffect(() => {
    if (waits) void gateway?.list(sessionId)
  }, [gateway, sessionId, waits, view.viewId, view.version])
  if (!gateway || !isHere) return <AgentViewCard view={view} onPress={nothing} />
  if (!waitsForKey(view)) return <Settled view={view} sessionId={sessionId} />
  if (inKeys.has(view.viewId))
    return <AgentViewCard view={view} settled="Asked for in Keys" onPress={nothing} />
  return (
    <AgentViewCard
      view={view}
      onPress={nothing}
      giving={
        <SurfaceBoundary place="inline">
          <Suspense
            fallback={
              <p className="agent-view-key agent-view-key-alone">{view.key.name}</p>
            }
          >
            <giveKeySurface.Surface
              view={view}
              sessionId={sessionId}
              gateway={gateway}
              disabled={disabled}
              onReady={() => onAnswer(KEY_READY)}
              onNotNow={() => onAnswer(KEY_NOT_NOW)}
            />
          </Suspense>
        </SurfaceBoundary>
      }
    />
  )
}

function Settled({
  view,
  sessionId,
}: {
  view: AgentView & { key: KeyAsk }
  sessionId: string
}) {
  const { saved } = useChatKeys(sessionId)
  const one = saved?.items.find(({ name }) => name === view.key.name)
  return (
    <AgentViewCard
      view={view}
      settled={
        one?.inSession
          ? "This chat has it"
          : view.pressed === undefined && saved && !saved.vaultLocked
            ? "This chat doesn’t have it"
            : undefined
      }
      onPress={() => {}}
    />
  )
}
