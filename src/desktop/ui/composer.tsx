import { useLayoutEffect, useRef, useState, type ReactNode } from "react"
import {
  ComposerAccessMode,
  ComposerAccessModeIcon,
  composerAccessModeLabels,
  type ComposerAccessModeValue,
} from "@nessa-ui/react/composer-access-mode"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"
import { ModelFastMode } from "@nessa-ui/react/model-capability-controls"
import { useFeature } from "../app-mode"
import { pastedFiles } from "../adapters/pasted-files"
import {
  listedModel,
  shortModelName,
  type ComposerModel,
} from "../model/composer-options"
import type { DraftImage } from "../workspace/model/draft-images"
import { ComposerQuoteChips, type ComposerQuotes } from "./composer-quotes"
import { defaultThinkingLevel } from "../model/composer-options"
import { pageModeFor } from "../model/page-mode"
import { composerFieldSelector } from "../model/composer-field"
import { ComposerField } from "./composer-field"
import { ComposerModelPicker, ModelMark } from "./catalogue-model-picker"
import { ComposerSpoken } from "./composer-spoken"
import { ComposerProfilePicker, type ComposerProfile } from "./composer-profile-picker"
import { DesktopIcon } from "./icons"
import { IconButton } from "./icon-button"
import { tooltip } from "./tooltip"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuShortcut,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
} from "./menu"
import { composing } from "./composing"

const noImages: readonly DraftImage[] = []

function draftLines(field: HTMLElement): number {
  const style = getComputedStyle(field)
  const lineHeight = Number.parseFloat(style.lineHeight)
  const padding =
    Number.parseFloat(style.paddingTop) + Number.parseFloat(style.paddingBottom)
  return lineHeight > 0 ? Math.round((field.scrollHeight - padding) / lineHeight) : 1
}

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
  access,
  voice,
  text,
  onTextChange,
  placeholder = "What would you like to work on?",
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
  settings?: boolean
  profile?: ComposerProfile
  companions?: ReactNode
}) {
  const draft = text
  const onSend = unsendable ? undefined : offeredSend
  const formRef = useRef<HTMLFormElement>(null)
  const field = () => formRef.current?.querySelector<HTMLElement>(composerFieldSelector)

  useLayoutEffect(() => {
    const typedIn = field()
    if (!typedIn || !onPageChange) return
    const next = pageModeFor(page, draft, () => draftLines(typedIn))
    if (next !== page) onPageChange(next)
  }, [draft, page, onPageChange])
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
  const simplified = useFeature("simplified-composer")
  const [pickerOpen, setPickerOpen] = useState(false)
  const notes = profile
    ? [modelNote, attached?.note, unsendable]
    : [modelNote, access?.note, attached?.note, unsendable]
  const warning = notes.find((note) => note?.tone === "warning")

  const picker = (
    <ComposerModelPicker
      models={models}
      disabled={modelDisabled}
      value={shown}
      onModelChange={onModelChange}
      thinking={thinking}
      onThinkingChange={setThinking}
      fast={{ pressed: fast, onPressedChange: setFast }}
      className="desktop-chip desktop-chip-model"
      open={pickerOpen}
      onOpenChange={setPickerOpen}
    />
  )

  return (
    <>
      <ComposerSpoken notes={notes} />
      <form
        ref={formRef}
        className="desktop-composer"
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
          <div className="desktop-composer-controls">
            {!settings ? null : !simplified ? (
              <>
                {attached ? (
                  <AttachButton onFiles={attached.onPaste} note={attached.note} />
                ) : null}
                {profile ? (
                  <ComposerProfilePicker profile={profile} />
                ) : (
                  <>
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
                      {picker}
                    </span>
                    <span
                      className="desktop-tip-anchor"
                      {...tooltip(
                        model?.fastMode ? "Fast mode" : "This model has no Fast mode",
                        { side: "above" },
                      )}
                    >
                      <ModelFastMode
                        pressed={fast && model?.fastMode === true}
                        onPressedChange={setFast}
                        disabled={!model?.fastMode}
                        className="desktop-chip desktop-composer-fast"
                      />
                    </span>
                  </>
                )}
              </>
            ) : (
              <>
                {profile && !attached ? null : (
                  <MoreMenu
                    profiled={profile !== undefined}
                    attach={attached}
                    model={model ? shortModelName(model, models) : undefined}
                    modelDisabled={modelDisabled}
                    modelNote={
                      modelNote ??
                      (onModelChange
                        ? undefined
                        : {
                            tone: "neutral",
                            text: "Thinking. Start a new chat to choose another model",
                          })
                    }
                    onModel={() => setPickerOpen(true)}
                    access={access}
                  />
                )}
                {profile ? null : <span hidden>{picker}</span>}
                {profile ? <ComposerProfilePicker profile={profile} /> : null}
              </>
            )}
          </div>
          <div className="desktop-composer-controls">
            {simplified || !settings || profile ? null : (
              <ComposerAccessMode
                value={access?.value ?? "ask-approval"}
                onValueChange={access?.onChange}
                unavailable={access?.unavailable}
                alignTo={formRef}
                disabled={!access}
                className="desktop-chip"
                contentClassName="desktop-popover"
                title=""
                {...said(access?.note)}
                {...tooltip(
                  access?.note?.text ?? (access ? "Access" : "Chat isn’t connected yet"),
                  {
                    side: "above",
                  },
                )}
              />
            )}
            {simplified || !settings || profile ? null : (
              <span className="desktop-composer-divider" aria-hidden="true" />
            )}
            {companions}
            {voice ? <VoiceControls voice={voice} /> : null}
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

function VoiceControls({ voice }: { voice: ComposerVoice }) {
  return voice.active ? (
    <IconButton
      key="voice"
      icon="voice"
      label="In a call"
      tooltipSide="above"
      className="desktop-voice-start"
      aria-pressed
      aria-disabled
      data-active=""
    />
  ) : (
    <IconButton
      key="voice"
      icon="voice"
      label="Talk"
      tooltipSide="above"
      className="desktop-voice-start"
      onClick={voice.start}
    />
  )
}

function useFilePicker(onFiles: ((files: File[]) => void) | undefined) {
  const input = useRef<HTMLInputElement>(null)
  const element = onFiles ? (
    <input
      ref={input}
      type="file"
      multiple
      hidden
      aria-hidden="true"
      tabIndex={-1}
      className="desktop-composer-attach-input"
      onChange={(event) => {
        const files = Array.from(event.currentTarget.files ?? [])
        event.currentTarget.value = ""
        if (files.length) onFiles(files)
      }}
    />
  ) : null
  return { element, pick: () => input.current?.click() }
}

function AttachButton({
  onFiles,
  note,
}: {
  onFiles: (files: File[]) => void
  note?: ComposerNote
}) {
  const files = useFilePicker(onFiles)
  return (
    <>
      {files.element}
      <button
        type="button"
        className="desktop-chip desktop-composer-attach"
        aria-label="Attach files"
        {...said(note)}
        {...tooltip(note?.text ?? "Attach files", { side: "above" })}
        onClick={files.pick}
      >
        <DesktopIcon name="attach" />
      </button>
    </>
  )
}

const accessModes = [
  "ask-approval",
  "auto-approval",
  "full-access",
] as const satisfies readonly ComposerAccessModeValue[]

function MoreMenu({
  profiled,
  attach,
  model,
  modelDisabled,
  modelNote,
  onModel,
  access,
}: {
  profiled: boolean
  attach: ComposerImages | undefined
  model: string | undefined
  modelDisabled: boolean
  modelNote: ComposerNote | undefined
  onModel: () => void
  access: ComposerAccess | undefined
}) {
  const files = useFilePicker(attach?.onPaste)
  const notes = (
    profiled ? [attach?.note, modelNote] : [attach?.note, modelNote, access?.note]
  ).filter((each) => each !== undefined)
  const note: ComposerNote | undefined = notes.length
    ? {
        tone: notes.some((each) => each.tone === "warning") ? "warning" : "neutral",
        text: notes.map((each) => each.text).join("\n"),
      }
    : undefined
  const accessShown = access?.value ?? "ask-approval"
  return (
    <>
      {files.element}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="desktop-chip desktop-composer-more"
            aria-label="More"
            {...said(note)}
            {...tooltip(
              note?.text ??
                (profiled
                  ? "Attach files"
                  : attach
                    ? "Attach files, model and access"
                    : "Model and access"),
              {
                side: "above",
              },
            )}
          >
            <DesktopIcon name="add" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="start" sideOffset={6}>
          {attach ? (
            <MenuItem onSelect={files.pick} {...said(attach.note)}>
              <DesktopIcon name="file" />
              Attach files
            </MenuItem>
          ) : null}
          {profiled ? null : (
            <>
              <MenuItem disabled={modelDisabled} onSelect={onModel} {...said(modelNote)}>
                <DesktopIcon name="thinking" />
                Model
                {model ? <MenuShortcut>{model}</MenuShortcut> : null}
              </MenuItem>
              <MenuSub>
                <MenuSubTrigger disabled={!access} {...said(access?.note)}>
                  <ComposerAccessModeIcon value={accessShown} />
                  Access
                  <MenuShortcut>{composerAccessModeLabels[accessShown]}</MenuShortcut>
                </MenuSubTrigger>
                <MenuSubContent sideOffset={4}>
                  <MenuRadioGroup
                    value={accessShown}
                    onValueChange={(next) => {
                      const mode = accessModes.find((each) => each === next)
                      if (mode && mode !== accessShown) access?.onChange(mode)
                    }}
                  >
                    {accessModes.map((mode) => (
                      <MenuRadioItem
                        key={mode}
                        value={mode}
                        data-access={mode}
                        disabled={access?.unavailable?.[mode] !== undefined}
                      >
                        <ComposerAccessModeIcon value={mode} />
                        {composerAccessModeLabels[mode]}
                        {access?.unavailable?.[mode] ? (
                          <MenuShortcut>{access.unavailable[mode]}</MenuShortcut>
                        ) : null}
                      </MenuRadioItem>
                    ))}
                  </MenuRadioGroup>
                </MenuSubContent>
              </MenuSub>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    </>
  )
}
