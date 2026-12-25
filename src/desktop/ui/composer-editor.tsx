import { useLayoutEffect, useRef, type RefObject } from "react"
import {
  ChatComposerEditor,
  type ChatComposerEditorHandle,
} from "@nessa-ui/react/chat-composer-editor"
import { composerChips } from "../../conversation"
import { composerFieldAttribute } from "../model/composer-field"
import type { ComposerFieldProps } from "./composer-field"

export default function ComposerEditor({
  value,
  onChange,
  placeholder,
  onPaste,
  onKeyDown,
  takesFocus,
}: ComposerFieldProps & { takesFocus: RefObject<boolean> }) {
  const editor = useRef<ChatComposerEditorHandle>(null)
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
      aria-label="Message"
      placeholder={placeholder}
      aria-placeholder={placeholder}
      value={value}
      chips={composerChips}
      onContentChange={(content) => onChange(content.text)}
      onPaste={onPaste}
      onKeyDown={onKeyDown}
    />
  )
}
