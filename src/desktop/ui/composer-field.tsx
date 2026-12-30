import {
  createContext,
  useContext,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ClipboardEventHandler,
  type KeyboardEventHandler,
  type RefObject,
} from "react"
import { composerFieldAttribute } from "../model/composer-field"
import { composerEditorSurface } from "./composer-editor-surface"

export interface ComposerFieldProps {
  readonly value: string
  readonly onChange: (text: string) => void
  readonly placeholder: string
  readonly onPaste: ClipboardEventHandler<HTMLElement>
  readonly onKeyDown: KeyboardEventHandler<HTMLElement>
  readonly hidden?: boolean
  readonly handle?: RefObject<ComposerFieldHandle | null>
}

export interface ComposerFieldHandle {
  caret(): number
  select(at: number): void
}

export const FrontPaneContext = createContext<() => boolean>(() => true)

const isLoaded = () => composerEditorSurface.load().kind === "ready"

export function ComposerField(props: ComposerFieldProps) {
  const loaded = useSyncExternalStore(composerEditorSurface.subscribe, isLoaded)
  const [rich, setRich] = useState(false)
  const [composing, setComposing] = useState(false)
  const [touched, setTouched] = useState(false)
  const [focused, setFocused] = useState(false)
  const [typed, setTyped] = useState<string | null>(null)
  const takesFocus = useRef(false)
  const held = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    held.current?.style.removeProperty("min-height")
    held.current = null
  }, [rich])
  const cleared = props.value === "" && typed !== ""
  const gives = loaded && !composing && (!touched || (focused && cleared))
  useLayoutEffect(() => {
    if (gives) setRich(true)
  }, [gives])
  return rich ? (
    <composerEditorSurface.Surface {...props} takesFocus={takesFocus} />
  ) : (
    <PlainField
      {...props}
      onChange={(text) => {
        setTyped(text)
        props.onChange(text)
      }}
      takesFocus={takesFocus}
      held={held}
      onComposing={setComposing}
      onTouch={(hasFocus) => {
        setTouched(true)
        setFocused(hasFocus)
      }}
    />
  )
}

function PlainField({
  value,
  onChange,
  placeholder,
  onPaste,
  onKeyDown,
  hidden,
  handle,
  takesFocus,
  held,
  onComposing,
  onTouch,
}: ComposerFieldProps & {
  takesFocus: RefObject<boolean>
  held: RefObject<HTMLElement | null>
  onComposing: (composing: boolean) => void
  onTouch: (hasFocus: boolean) => void
}) {
  const field = useRef<HTMLTextAreaElement>(null)
  const inFront = useContext(FrontPaneContext)
  useImperativeHandle(handle, () => ({
    caret: () => field.current?.selectionEnd ?? 0,
    select: (at) => {
      field.current?.focus()
      field.current?.setSelectionRange(at, at)
    },
  }))
  useLayoutEffect(() => {
    const box = field.current
    return () => {
      takesFocus.current = box !== null && document.activeElement === box && inFront()
    }
  }, [takesFocus, inFront])
  useLayoutEffect(() => {
    const around = field.current?.closest<HTMLElement>(".desktop-composer")
    if (!around) return
    return () => {
      around.style.minHeight = `${around.offsetHeight}px`
      held.current = around
    }
  }, [held])
  const touch = () => onTouch(document.activeElement === field.current)
  return (
    <textarea
      ref={field}
      {...{ [composerFieldAttribute]: "" }}
      aria-label="Message"
      placeholder={placeholder}
      rows={2}
      hidden={hidden}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      onPaste={onPaste}
      onKeyDown={onKeyDown}
      onFocus={touch}
      onBlur={touch}
      onScroll={touch}
      onCompositionStart={() => onComposing(true)}
      onCompositionEnd={() => onComposing(false)}
    />
  )
}
