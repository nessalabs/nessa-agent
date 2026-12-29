import { useRef, useState, type ReactNode } from "react"
import type { ComposerAccessModeValue } from "@nessa-ui/react/composer-access-mode"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"
import { pastedFiles } from "../adapters/pasted-files"
import {
  defaultThinkingLevel,
  listedModel,
  type ComposerModel,
} from "../model/composer-options"
import { defaultComposerLayout, type ComposerLayout } from "../model/composer-layout"
import type { DraftImage } from "../workspace/model/draft-images"
import { ComposerQuoteChips, type ComposerQuotes } from "./composer-quotes"
import { composerFieldSelector } from "../model/composer-field"
import { ComposerField } from "./composer-field"
import { useComposerFit } from "./composer-fit"
import { ComposerAccessPicker } from "./composer-access-picker"
import { ComposerMore } from "./composer-more"
import { ComposerModelPicker, ModelMark } from "./catalogue-model-picker"
import { ComposerSpoken } from "./composer-spoken"
import { ComposerProfilePicker, type ComposerProfile } from "./composer-profile-picker"
import { useFullAccessShade } from "./full-access-shade"
import { DesktopIcon } from "./icons"
import { tooltip } from "./tooltip"
import { composing } from "./composing"

const noImages: readonly DraftImage[] = []

export interface ComposerNote {
  readonly tone: "neutral" | "warning"
  readonly text: string
}

export interface ComposerAccess {
  readonly value: ComposerAccessModeValue
  readonly onChange: (value: ComposerAccessModeValue) => void
  readonly unavailable?: Partial<Record<ComposerAccessModeValue, string>>
  readonly note?: ComposerNote
}

export interface ComposerImages {
  readonly images: readonly DraftImage[]
  readonly onPaste: (files: File[]) => void
  readonly onRemove: (imageId: string) => void
  readonly note?: ComposerNote
}

export interface ComposerVoice {
  readonly active: boolean
  readonly start: () => void
}

export function Composer({
  images: attached,
  quotes,
  page,
  onPageChange,
  model: shown,
  models,
  onModelChange,
  modelDisabled = false,
  modelNote,
  onSend: offeredSend,
  unsendable,
  onStop,
  access: givenAccess,
  voice,
  text,
  onTextChange,
  placeholder = "What would you like to work on?",
  layout = defaultComposerLayout,
  stripOpens = "top",
  settings = true,
  profile,
  companions,
}: {
  page: boolean
  onPageChange?: (page: boolean) => void
  model: { provider: string; modelId: string } | undefined
  models: readonly ComposerModel[]
  onModelChange?: (model: { provider: string; modelId: string }) => void
  modelDisabled?: boolean
  modelNote?: ComposerNote
  onSend?: (text: string) => void
  unsendable?: ComposerNote
  onStop?: { readonly stop: () => void; readonly stopping?: boolean }
  access?: ComposerAccess
  voice?: ComposerVoice
  text: string
  onTextChange: (text: string) => void
  placeholder?: string
  images?: ComposerImages
  quotes?: ComposerQuotes
  layout?: ComposerLayout
  stripOpens?: "top" | "bottom"
  settings?: boolean
  profile?: ComposerProfile
  companions?: ReactNode
}) {
  const draft = text
  const onSend = unsendable ? undefined : offeredSend
  const formRef = useRef<HTMLFormElement>(null)
  const field = () => formRef.current?.querySelector<HTMLElement>(composerFieldSelector)

  const below = layout === "below"
  const opens = below ? stripOpens : "top"
  const images = attached?.images ?? noImages
  const quoteCount = quotes?.quotes.length ?? 0
  const empty = draft.trim() === "" && images.length === 0 && quoteCount === 0
  const latest = useRef({ onSend, empty, draft })
  latest.current = { onSend, empty, draft }
  const send = () => {
    if (!onSend || empty) return
    if (profile && !profile.shown && !profile.sendsUnshown) {
      profile.onAsk(() => {
        const now = latest.current
        if (now.onSend && !now.empty) now.onSend(now.draft.trim())
      })
      return
    }
    onSend(draft.trim())
  }
  const model = shown && listedModel(models, shown.provider, shown.modelId)
  const [thinking, setThinking] = useState(defaultThinkingLevel)

  const [fast, setFast] = useState(false)
  const { access, rising } = useFullAccessShade(givenAccess)
  const shape = useComposerFit(formRef, {
    asked: layout,
    page,
    attached: images.length > 0 || quoteCount > 0,
    draft,
    chip: profile
      ? (profile.shown?.name ?? "")
      : [model?.displayName ?? shown?.modelId, thinking, fast && model?.fastMode].join(),
    onPageChange,
  })
  const notes = profile
    ? [modelNote, attached?.note, unsendable]
    : [modelNote, access?.note, attached?.note, unsendable]
  const warning = notes.find((note) => note?.tone === "warning")

  const chooser = !settings ? null : profile ? (
    <ComposerProfilePicker
      profile={profile}
      side={opens}
      align={below ? "end" : "start"}
    />
  ) : (
    <span
      className="desktop-tip-anchor"
      {...said(modelNote)}
      {...tooltip(
        modelNote?.text ??
          (onModelChange
            ? "Model and thinking"
            : "Thinking. Start a new chat to choose another model"),
        { side: "above" },
      )}
    >
      <ComposerModelPicker
        models={models}
        disabled={modelDisabled}
        value={shown}
        onModelChange={onModelChange}
        thinking={thinking}
        onThinkingChange={setThinking}
        fast={{ pressed: fast, onPressedChange: setFast }}
        className="desktop-chip desktop-chip-model"
        alignTo={below ? undefined : formRef}
        side={opens}
      />
    </span>
  )

  return (
    <>
      <ComposerSpoken notes={notes} />
      <div
        className="desktop-composer-seat"
        data-full-access={
          settings && !profile && access?.value === "full-access" ? "" : undefined
        }
        data-rising={rising ? "" : undefined}
      >
        <form
          ref={formRef}
          className="desktop-composer"
          data-shape={shape}
          data-running={onStop ? "" : undefined}
          data-empty={
            draft === "" && images.length === 0 && quoteCount === 0 ? "" : undefined
          }
          onSubmit={(event) => {
            event.preventDefault()
            send()
          }}
        >
          <div
            className="desktop-composer-body"
            onMouseDown={(event) => {
              if (event.target !== event.currentTarget) return
              event.preventDefault()
              field()?.focus()
            }}
          >
            {images.length || quotes?.quotes.length ? (
              <ul className="desktop-composer-images" aria-label="Attachments to send">
                {quotes ? <ComposerQuoteChips quotes={quotes} /> : null}
                {images.map((image) => (
                  <li
                    key={image.id}
                    className="desktop-composer-image"
                    data-kind={image.kind}
                  >
                    {image.kind === "image" ? (
                      <ChatAttachmentTile label={image.name} imageSrc={image.url} />
                    ) : (
                      <ChatAttachmentTile
                        label={image.name}
                        icon={<DesktopIcon name="file" />}
                      />
                    )}
                    <button
                      type="button"
                      className="desktop-composer-image-remove"
                      aria-label={`Remove ${image.name}`}
                      {...tooltip(`Remove ${image.name}`, { side: "above" })}
                      onClick={() => attached?.onRemove(image.id)}
                    >
                      <DesktopIcon name="close" />
                    </button>
                  </li>
                ))}
              </ul>
            ) : null}
            <ComposerField
              placeholder={placeholder}
              value={draft}
              onChange={onTextChange}
              onPaste={(event) => {
                if (!attached) return
                const files = pastedFiles(event.clipboardData)
                if (files.length === 0) return
                event.preventDefault()
                attached.onPaste(files)
              }}
              onKeyDown={(event) => {
                if (event.key !== "Enter" || event.shiftKey || composing(event)) return
                event.preventDefault()
                if (!event.repeat) send()
              }}
            />
          </div>
          <div className="desktop-composer-row">
            {settings ? (
              <ComposerMore
                attach={attached}
                voice={voice}
                access={access}
                givesAccess={!profile && !below}
              />
            ) : null}
            {below ? null : chooser}
            <span className="desktop-composer-gap" aria-hidden="true" />
            {companions}
            {onStop ? (
              <button
                key="stop"
                type="button"
                className="desktop-send"
                aria-label="Stop"
                {...said(unsendable)}
                {...tooltip(unsendable?.text ?? "Stop", { side: "above" })}
                disabled={onStop.stopping === true}
                onClick={onStop.stop}
              >
                <DesktopIcon name="stop" />
              </button>
            ) : (
              <button
                key="send"
                type="submit"
                className="desktop-send"
                aria-label="Send"
                {...said(unsendable)}
                {...tooltip(
                  unsendable?.text ?? (onSend ? "Send" : "Chat isn’t connected yet"),
                  { shortcut: onSend ? "↩" : undefined, side: "above" },
                )}
                disabled={!onSend || empty}
              >
                <DesktopIcon name="send" />
              </button>
            )}
          </div>
          <button
            type="button"
            className="desktop-composer-wake"
            aria-label="Write a message"
            {...said(warning)}
            {...tooltip(warning?.text ?? "Write a message", { side: "above" })}
            onClick={(event) => event.currentTarget.focus()}
          >
            {shown && model ? (
              <ModelMark provider={shown.provider} models={models} />
            ) : (
              <DesktopIcon name="edit" />
            )}
          </button>
        </form>
      </div>
      {below && settings ? (
        <div className="desktop-composer-strip">
          {profile ? null : <ComposerAccessPicker access={access} side={opens} />}
          {chooser}
        </div>
      ) : null}
    </>
  )
}

export function said(note: ComposerNote | undefined) {
  if (!note) return {}
  return {
    "aria-description": note.text,
    ...(note.tone === "warning" ? { "data-attention": "warning" } : {}),
  }
}
