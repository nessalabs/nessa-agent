import {
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  type RefObject,
} from "react"
import {
  ChatComposerEditor,
  type ChatComposerEditorHandle,
} from "@nessa-ui/react/chat-composer-editor"
import { composerChips } from "../../conversation"
import { keyChip } from "../secrets/ui/key-pill"
import { useKeyNames } from "../secrets/ui/secrets-context"
import { composerFieldAttribute } from "../model/composer-field"
import type { ComposerFieldProps } from "./composer-field"

export default function ComposerEditor({
  value,
  onChange,
  placeholder,
  onPaste,
  onKeyDown,
  hidden,
  handle,
  takesFocus,
}: ComposerFieldProps & { takesFocus: RefObject<boolean> }) {
  const editor = useRef<ChatComposerEditorHandle>(null)
  useImperativeHandle(handle, () => ({
    caret: () => editor.current?.caret() ?? 0,
    select: (at) => editor.current?.select(at),
  }))
  const names = useKeyNames()
  const chips = useMemo(() => [...composerChips, keyChip(names)], [names])
  const caret = useRef(value.length)
  useLayoutEffect(() => {
    if (takesFocus.current) editor.current?.select(caret.current)
  }, [takesFocus])
  return (
    <ChatComposerEditor
      ref={editor}
      {...{ [composerFieldAttribute]: "" }}
      className="desktop-composer-editor"
      style={{ maxHeight: "var(--desktop-composer-field-height)" }}
      scrollbar
      hidden={hidden}
      aria-label="Message"
      placeholder={placeholder}
      aria-placeholder={placeholder}
      value={value}
      chips={chips}
      onContentChange={(content) => onChange(content.text)}
      onPaste={onPaste}
      onKeyDown={onKeyDown}
    />
  )
}
