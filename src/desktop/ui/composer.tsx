import {
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react"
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
import { ComposerField, type ComposerFieldHandle } from "./composer-field"
import {
  ListeningRow,
  liveDictation,
  MicrophoneButton,
  SpokenText,
  type ComposerDictation,
} from "./composer-dictation"
import { caretAfterWords } from "../../dictation/model/spoken-words"
import { useComposerFit } from "./composer-fit"
import { ComposerBasePicker, type ComposerBase } from "./composer-base-picker"
import { ComposerAccessPicker } from "./composer-access-picker"
import { ComposerMore } from "./composer-more"
import { ComposerModelPicker, ModelMark } from "./catalogue-model-picker"
import { ComposerSpoken } from "./composer-spoken"
import { ComposerProfilePicker, type ComposerProfile } from "./composer-profile-picker"
import { useFullAccessShade } from "./full-access-shade"
import { DesktopIcon } from "./icons"
import { tooltip } from "./tooltip"
import { composing } from "../../dom/composing"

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

export interface ComposerAsk {
  readonly card: ReactNode
  readonly onEnter?: () => void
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
  base,
  voice,
  dictation,
  text,
  onTextChange,
  placeholder = "What would you like to work on?",
  layout = defaultComposerLayout,
  stripOpens = "top",
  settings = true,
  profile,
  companions,
  ask,
  onPress,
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
  base?: ComposerBase
  voice?: ComposerVoice
  dictation?: ComposerDictation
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
  ask?: ComposerAsk
  onPress?: () => void
}) {
  const draft = text
  const onAskEnter = ask?.onEnter
  const isAsked = onAskEnter !== undefined
  const onSend = unsendable ? undefined : offeredSend
  const formRef = useRef<HTMLFormElement>(null)
  const field = () => formRef.current?.querySelector<HTMLElement>(composerFieldSelector)

  const live = liveDictation(dictation)
  const fieldHandle = useRef<ComposerFieldHandle>(null)
  const heardRef = useRef<HTMLDivElement>(null)
  const holdsFocus = useRef(false)
  const placing = useRef<{ readonly draft: string; readonly at: number } | null>(null)
  const speaksAt = live?.at
  useLayoutEffect(() => {
    if (speaksAt !== undefined) {
      if (holdsFocus.current) heardRef.current?.focus({ preventScroll: true })
      return
    }
    const place = placing.current
    placing.current = null
    if (place && holdsFocus.current)
      fieldHandle.current?.select(caretAfterWords(place.draft, place.at, draft))
  }, [speaksAt, draft])
  useLayoutEffect(() => {
    if (speaksAt !== undefined) placing.current = { draft, at: speaksAt }
  }, [speaksAt, draft])

  const bringsWordsBack = (event: KeyboardEvent<HTMLElement>): boolean => {
    const isUndo =
      event.key === "z" && (event.metaKey || event.ctrlKey) && !event.shiftKey
    const at = isUndo && !composing(event) ? dictation?.undo() : null
    if (typeof at !== "number") return false
    placing.current = { draft, at }
    return true
  }

  const below = layout === "below"
  const opens = below ? stripOpens : "top"
  const images = attached?.images ?? noImages
  const owned = new Set(quotes?.quotes.map(({ pictureId }) => pictureId))
  const pictures = new Map(
    images.filter(({ id }) => owned.has(id)).map(({ id, url }) => [id, url]),
  )
  const loose = images.filter(({ id, lost }) => lost || !owned.has(id))
  const quoteCount = quotes?.quotes.length ?? 0
  const empty = draft.trim() === "" && images.length === 0 && quoteCount === 0
  const latest = useRef({ onSend, empty, draft })
  latest.current = { onSend, empty, draft }
  const send = () => {
    if (empty && onAskEnter) return onAskEnter()
    if (!onSend || empty) return
    onPress?.()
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
    speaking: live !== undefined,
    draft,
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
      align={below || shape === "line" ? "end" : "start"}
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
        alignTo={below || page ? undefined : formRef}
        align={below ? "end" : "start"}
        side={opens}
      />
    </span>
  )

  return (
    <>
      <ComposerSpoken notes={notes} />
      <div
        className="desktop-composer-seat"
        data-rising={settings && !profile && rising ? "" : undefined}
      >
        <form
          ref={formRef}
          className="desktop-composer"
          data-shape={shape}
          data-running={onStop && !isAsked ? "" : undefined}
          data-asks={isAsked ? "" : undefined}
          data-empty={
            !isAsked && !live && draft === "" && images.length === 0 && quoteCount === 0
              ? ""
              : undefined
          }
          onSubmit={(event) => {
            event.preventDefault()
            send()
          }}
          onFocus={() => {
            holdsFocus.current = true
          }}
          onBlur={() => {
            holdsFocus.current =
              formRef.current?.contains(document.activeElement) ?? false
          }}
          onKeyDown={(event) => {
            if (event.key !== "Escape" || composing(event)) return
            if (!event.currentTarget.contains(event.target as Node)) return
            if (!dictation || dictation.phase === "idle") return
            if (dictation.phase === "elsewhere") return
            dictation.cancel()
            event.preventDefault()
            event.stopPropagation()
          }}
        >
          {ask?.card}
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
                {quotes ? (
                  <ComposerQuoteChips quotes={quotes} pictures={pictures} />
                ) : null}
                {loose.map((image) => (
                  <li
                    key={image.id}
                    className="desktop-composer-image"
                    data-kind={image.kind}
                    data-lost={image.lost ? "" : undefined}
                  >
                    {image.kind === "image" && !image.lost ? (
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
            {live ? <SpokenText ref={heardRef} dictation={live} draft={draft} /> : null}
            <ComposerField
              handle={fieldHandle}
              hidden={live !== undefined}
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
                if (bringsWordsBack(event)) return event.preventDefault()
                if (event.key !== "Enter" || event.shiftKey || composing(event)) return
                event.preventDefault()
                if (!event.repeat) send()
              }}
            />
          </div>
          <div className="desktop-composer-row">
            {live ? (
              <ListeningRow
                dictation={live}
                onPress={() => heardRef.current?.focus({ preventScroll: true })}
              />
            ) : (
              <>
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
                {dictation ? (
                  <MicrophoneButton
                    dictation={dictation}
                    caret={() => {
                      const at = fieldHandle.current?.caret() ?? draft.length
                      fieldHandle.current?.select(at)
                      return at
                    }}
                  />
                ) : null}
                {onStop && (!isAsked || empty) ? (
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
              </>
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
          {base ? (
            <>
              <ComposerBasePicker base={base} side={opens} />
              <span className="desktop-composer-gap" aria-hidden="true" />
            </>
          ) : null}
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
