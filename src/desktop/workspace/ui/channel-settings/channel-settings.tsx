import { Suspense, useEffect, useRef } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { IconButton, type IconButtonSize } from "../../../ui/icon-button"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { isDefaultChannel } from "../../application/workspace-state"
import { useWorkspaceFrame } from "../workspace-frame"
import type { ChannelSettingsPage } from "./channel-settings-sheet"

export type { ChannelSettingsPage }

export interface ChannelSettingsRequest {
  readonly opening: number
  readonly channelId: string
  readonly page?: ChannelSettingsPage
  readonly home?: HTMLElement | null
  readonly onClosed?: () => void
}

export const channelSettingsSurface = lazySurface(
  "Project settings",
  () => import("./channel-settings-sheet"),
)

export function ChannelSettingsHost({
  request,
  onClose,
}: {
  request: ChannelSettingsRequest | null
  onClose: () => void
}) {
  const channel = useWorkspaceSelector((state) =>
    request && !isDefaultChannel(request.channelId)
      ? selectChannel(state, request.channelId)
      : undefined,
  )
  useEffect(() => {
    if (request && !channel) onClose()
  }, [channel, onClose, request])
  if (!request || !channel) return null
  return (
    <SurfaceBoundary place="overlay" onClose={onClose}>
      <Suspense fallback={null}>
        <channelSettingsSurface.Surface
          key={request.opening}
          channelId={channel.id}
          name={channel.name}
          initialPage={request.page}
          home={request.home ?? null}
          onClose={onClose}
          onClosed={() => request.onClosed?.()}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}

export function ChannelSettingsButton({
  channelId,
  name,
  size = "sm",
}: {
  channelId: string
  name: string
  size?: IconButtonSize
}) {
  const frame = useWorkspaceFrame()
  const trigger = useRef<HTMLButtonElement>(null)
  if (isDefaultChannel(channelId)) return null
  return (
    <IconButton
      ref={trigger}
      data-channel-settings-open={channelId}
      icon="preferences"
      label={`Settings for ${name}`}
      size={size}
      onClick={(event) => {
        event.stopPropagation()
        frame.openChannelSettings(channelId, {
          home: event.currentTarget.closest<HTMLElement>("[data-surface]"),
          onClosed: () => trigger.current?.focus(),
        })
      }}
    />
  )
}
