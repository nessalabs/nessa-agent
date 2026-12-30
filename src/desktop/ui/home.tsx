import { useKeptClear } from "./clear-places"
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
import type { ComposerBase } from "./composer-base-picker"
import type { ComposerDictation } from "./composer-dictation"
import type { ComposerQuotes } from "./composer-quotes"
import { HeaderArt } from "./header-art"
import { greetingAt } from "../model/greeting"
import type { ComposerProfile } from "./composer-profile-picker"
import { useNow } from "../../clock"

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
  base,
  images,
  quotes,
  voice,
  dictation,
  voiceDock,
  profile,
  greets = true,
}: {
  onSend?: (text: string) => void
  unsendable?: ComposerNote
  model: { provider: string; modelId: string } | undefined
  models: readonly ComposerModel[]
  onModelChange?: (model: { provider: string; modelId: string }) => void
  text: string
  onTextChange: (text: string) => void
  composerClassName?: string
  access?: ComposerAccess
  base?: ComposerBase
  images?: ComposerImages
  quotes?: ComposerQuotes
  voice?: ComposerVoice
  dictation?: ComposerDictation
  voiceDock?: ReactNode
  profile?: ComposerProfile
  greets?: boolean
}) {
  const keptClear = useKeptClear()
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
            ref={keptClear}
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
              stripOpens="bottom"
              onSend={onSend}
              unsendable={unsendable}
              model={model}
              models={models}
              onModelChange={onModelChange}
              text={text}
              onTextChange={onTextChange}
              access={access}
              base={base}
              images={images}
              quotes={quotes}
              voice={voice}
              dictation={dictation}
              profile={profile}
            />
          </div>
        </div>
      </div>
    </div>
  )
}
