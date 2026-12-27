import { useClipboardWrite } from "../../../conversation"
import { chatAddress } from "../../model/chat-address"
import { DesktopIcon } from "../../ui/icons"
import { MenuItem } from "../../ui/menu"
import { useCallback } from "react"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { parseQualifiedId } from "../model/gateway-id"

const copyFailure = "chat-link-copy"

export function useLinkCopied(): (copied: boolean) => void {
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  return useCallback(
    (copied) =>
      copied
        ? resolve(copyFailure)
        : raise({
            key: copyFailure,
            title: "Couldn’t copy the link",
            body: "Try again in a moment.",
          }),
    [raise, resolve],
  )
}

export function CopyLinkItem({
  sessionId,
  disabled = false,
}: {
  sessionId: string
  disabled?: boolean
}) {
  const write = useClipboardWrite()
  const answered = useLinkCopied()
  if (!write) return null
  const copy = async () => {
    try {
      await write(chatAddress(parseQualifiedId(sessionId).rawId))
      answered(true)
    } catch {
      answered(false)
    }
  }
  return (
    <MenuItem disabled={disabled} data-copy-link onSelect={() => void copy()}>
      <DesktopIcon name="copy" />
      Copy Link
    </MenuItem>
  )
}
