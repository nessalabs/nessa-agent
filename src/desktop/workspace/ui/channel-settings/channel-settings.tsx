import { Suspense, useRef, useState } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { IconButton } from "../../../ui/icon-button"

export const channelSettingsSurface = lazySurface(
  "Channel settings",
  () => import("./channel-settings-sheet"),
)

export function ChannelSettingsButton({
  channelId,
  name,
}: {
  channelId: string
  name: string
}) {
  const [open, setOpen] = useState(false)
  const [home, setHome] = useState<HTMLElement | null>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  return (
    <>
      <IconButton
        ref={trigger}
        data-channel-settings-open={channelId}
        icon="preferences"
        label={`Settings for #${name}`}
        size="sm"
        onClick={(event) => {
          event.stopPropagation()
          setHome(event.currentTarget.closest<HTMLElement>("[data-surface]"))
          setOpen(true)
        }}
      />
      {open && (
        <SurfaceBoundary place="overlay" onClose={() => setOpen(false)}>
          <Suspense fallback={null}>
            <channelSettingsSurface.Surface
              channelId={channelId}
              name={name}
              home={home}
              onClose={() => setOpen(false)}
              onClosed={() => trigger.current?.focus()}
            />
          </Suspense>
        </SurfaceBoundary>
      )}
    </>
  )
}
