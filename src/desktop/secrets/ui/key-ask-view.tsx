import { createContext, Suspense, useContext, useEffect } from "react"
import {
  KeyAskCard,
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
  const waits = isHere && waitsForKey(view)
  useEffect(() => {
    if (waits) gateway?.look(sessionId)
  }, [gateway, sessionId, waits, view.viewId, view.version])
  if (!gateway || !isHere) return <KeyAskCard view={view} ask={view.key} />
  if (!waitsForKey(view)) return <Settled view={view} sessionId={sessionId} />
  if (inKeys.has(view.viewId))
    return <KeyAskCard view={view} ask={view.key} settled="Asked for in Keys" />
  return (
    <KeyAskCard
      view={view}
      ask={view.key}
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
    <KeyAskCard
      view={view}
      ask={view.key}
      settled={
        one?.inSession
          ? "This chat has it"
          : view.pressed === undefined && saved && !saved.vaultLocked
            ? "This chat doesn’t have it"
            : undefined
      }
    />
  )
}
