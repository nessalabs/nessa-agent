import { useState } from "react"
import { MiniViewAction } from "@nessa-ui/react/mini-view"
import { stackWhenCrowded } from "../../../conversation"
import { useVaultUnlock } from "../../../vault"
import { giveKey, type GivePorts, type HowToGive } from "../application/give-key"
import type { AskingView } from "../model/chat-keys"
import { problemOfOneKey } from "../model/secret-words"
import { KeyFields } from "./key-fields"
import { useChatKeys } from "./secrets-context"
import { useOneAtATime } from "./use-one-at-a-time"
import "./give-key.css"

export interface GiveKeyProps {
  view: AskingView
  sessionId: string
  gateway: GivePorts["gateway"]
  disabled: boolean
  onReady: () => void
  onNotNow: () => void
}

export default function GiveKey({
  view,
  sessionId,
  gateway,
  disabled,
  onReady,
  onNotNow,
}: GiveKeyProps) {
  const unlock = useVaultUnlock()
  const { saved } = useChatKeys(sessionId)
  const { act, doing, refused } = useOneAtATime()
  const { name, service } = view.key
  const busy = disabled || doing !== undefined
  const one = saved?.items.find((secret) => secret.name === name)
  const [isTyped, setIsTyped] = useState(false)
  const give = async (how: HowToGive, whose: string | undefined = service) => {
    if (how.how === "keep") setIsTyped(true)
    const isDone = await act(how.how, () =>
      giveKey(
        { gateway, sessionId, unlock, tell: onReady },
        { name, service: whose },
        how,
      ),
    )
    if (isDone) setIsTyped(false)
  }
  const notNow = (
    <MiniViewAction
      size="small"
      type="button"
      emphasis="quiet"
      disabled={busy}
      onClick={onNotNow}
    >
      Not now
    </MiniViewAction>
  )
  const title = <p className="agent-view-key give-key-name">{name}</p>
  const isHad =
    one?.inSession && doing === undefined && refused?.why !== "secret_name_taken"
  if (one && (isHad || !isTyped))
    return (
      <div className="give-key">
        {title}
        <p className="give-key-note">
          {one.inSession
            ? busy
              ? "This chat has the key."
              : "This chat has the key. The agent hasn’t been told."
            : `Already saved, ends in ${one.lastFour}.`}
        </p>
        {refused ? (
          <p role="alert" className="key-fields-problem">
            {problemOfOneKey(refused.why)}
          </p>
        ) : null}
        <footer ref={stackWhenCrowded} className="agent-view-actions">
          {one.inSession ? null : notNow}
          <MiniViewAction
            size="small"
            type="button"
            emphasis="main"
            disabled={busy}
            onClick={() => void give({ how: one.inSession ? "tell" : "lend" })}
          >
            {one.inSession ? "Tell the agent" : "Use this key"}
          </MiniViewAction>
        </footer>
      </div>
    )
  return (
    <div className="give-key">
      {title}
      <KeyFields
        name={name}
        label={`Give ${name}`}
        busy={busy}
        problem={refused?.why}
        onKeep={({ value }, keepIn) => void give({ how: "keep", value, keepIn })}
      >
        {(submit) => (
          <>
            {one ? (
              <p className="give-key-note">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void give({ how: one.inSession ? "tell" : "lend" })}
                >
                  Use the one that ends in {one.lastFour}
                </button>
              </p>
            ) : saved?.vaultLocked ? (
              <p className="give-key-note">
                Saved it before?{" "}
                <button type="button" disabled={busy} onClick={() => void unlock()}>
                  Unlock the vault
                </button>
              </p>
            ) : null}
            <footer ref={stackWhenCrowded} className="agent-view-actions">
              {notNow}
              <MiniViewAction
                size="small"
                type="button"
                disabled={busy}
                onClick={() => submit("memory")}
              >
                Use in this chat
              </MiniViewAction>
              <MiniViewAction size="small" type="submit" emphasis="main" disabled={busy}>
                Save to vault
              </MiniViewAction>
            </footer>
          </>
        )}
      </KeyFields>
    </div>
  )
}
