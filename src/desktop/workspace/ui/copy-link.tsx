import { useClipboardWrite } from "../../../conversation"
import { chatAddress } from "../../model/chat-address"
import { DesktopIcon } from "../../ui/icons"
import { MenuItem } from "../../ui/menu"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { parseQualifiedId } from "../model/gateway-id"

const copyFailure = "chat-link-copy"

export function CopyLinkItem({
  sessionId,
  disabled = false,
}: {
  sessionId: string
  disabled?: boolean
}) {
  const write = useClipboardWrite()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  if (!write) return null
  const copy = async () => {
    try {
      await write(chatAddress(parseQualifiedId(sessionId).rawId))
      resolve(copyFailure)
    } catch {
      raise({
        key: copyFailure,
        title: "Couldn’t copy the link",
        body: "Try again in a moment.",
      })
    }
  }
  return (
    <MenuItem disabled={disabled} data-copy-link onSelect={() => void copy()}>
      <DesktopIcon name="copy" />
      Copy Link
    </MenuItem>
  )
}
