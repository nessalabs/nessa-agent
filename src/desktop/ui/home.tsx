import { SelectedAgentSetup } from "../../onboarding/ui/selected-agent-setup"
import { agentForProvider, type ComposerModel } from "../model/composer-options"
import { useState, type ReactNode } from "react"
import { useGreetingPreference } from "../adapters/window-preferences"
import {
  Composer,
  type ComposerAccess,
  type ComposerImages,
  type ComposerNote,
  type ComposerVoice,
} from "./composer"
import type { ComposerQuotes } from "./composer-quotes"
import { HeaderArt } from "./header-art"
import { greetingAt } from "../model/greeting"
import type { ComposerProfile } from "./composer-profile-picker"
import { useNow } from "../../clock"

/**
 * The first thing the window shows: a rainy night scene across the top, or a
 * picture the person chose in its place (`ui/header-art.tsx`), then a
 * greeting for the hour of the person's day (`model/greeting.ts`, read from
 * the window's clock each minute) — "Working late?" only when it is — and the
 * composer beneath it. A new session's pane shows the same home, its
 * composer wired to that session through the props below.
 * A draft that outgrows the composer turns it into a page filling the
 * workspace, headed by the same greeting (`model/page-mode.ts`). The change
 * is immediate, with no animation between the two layouts.
 *
 * The composer sits in a box of its own, which a pane names with
 * `composerClassName` so a new session's home in a small pane can dock it
 * as a conversation does (`workspace/ui/panes/conversation.css`).
 */
export function Home({
  onSend,
  unsendable,
  model,
  models,
  onModelChange,
  text,
  onTextChange,
  composerClassName,
  access,
  images,
  quotes,
  voice,
  voiceDock,
  profile,
  greets = true,
}: {
  /** Sends the first message; without it the composer says chat is not connected. */
  onSend?: (text: string) => void
  unsendable?: ComposerNote
  /** The model the first message is sent with, held by the caller, as the text is. */
  model: { provider: string; modelId: string } | undefined
  models: readonly ComposerModel[]
  /** Told when the person picks another model. */
  onModelChange?: (model: { provider: string; modelId: string }) => void
  /** What is typed in the composer and not sent, held by the caller. */
  text: string
  onTextChange: (text: string) => void
  /** A class for the box around the composer. */
  composerClassName?: string
  /** The new session's access, held by the caller; without it the shield is disabled. */
  access?: ComposerAccess
  /** The images on the first message, held by the caller. */
  images?: ComposerImages
  quotes?: ComposerQuotes
  /**
   * A voice call, so a new chat can be started by talking: what the person
   * asks first starts it, as the first typed message would.
   */
  voice?: ComposerVoice
  /** What the call shows above the composer while it talks to this chat. */
  voiceDock?: ReactNode
  profile?: ComposerProfile
  greets?: boolean
}) {
  const [page, setPage] = useState(false)
  const [greeting] = useGreetingPreference()
  const now = useNow(60_000)
  const agent = model ? agentForProvider(model.provider) : undefined

  return (
    <div className="desktop-home" data-page={page || undefined}>
      <div className="desktop-home-stack">
        {greets ? <HeaderArt /> : null}
        <div className="desktop-home-inner">
          {greets && greeting === "on" ? (
            <h1 className="desktop-greeting">{greetingAt(new Date(now).getHours())}</h1>
          ) : null}
          <div
            className={
              composerClassName
                ? `desktop-home-composer ${composerClassName}`
                : "desktop-home-composer"
            }
          >
            {agent ? <SelectedAgentSetup agent={agent} /> : null}
            {voiceDock}
            <Composer
              page={page}
              onPageChange={setPage}
              onSend={onSend}
              unsendable={unsendable}
              model={model}
              models={models}
              onModelChange={onModelChange}
              text={text}
              onTextChange={onTextChange}
              access={access}
              images={images}
              quotes={quotes}
              voice={voice}
              profile={profile}
            />
          </div>
        </div>
      </div>
    </div>
  )
}
