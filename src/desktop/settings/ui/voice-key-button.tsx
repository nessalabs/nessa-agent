import { Suspense, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

export const voiceKeySurface = lazySurface(
  "OpenAI API key",
  () => import("./voice-key-dialog"),
)

export function VoiceKeyDialog(props: {
  onClose: (saved: boolean) => void
  forCall?: boolean
}) {
  return (
    <SurfaceBoundary place="overlay" onClose={() => props.onClose(false)}>
      <Suspense fallback={null}>
        <voiceKeySurface.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}

export function VoiceKeyButton({
  children,
  onSaved,
  className,
}: {
  children: ReactNode
  onSaved?: () => void
  className?: string
}) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button
        variant="tinted"
        shape="pill"
        size="26"
        className={className}
        data-voice-key="add"
        onClick={() => setOpen(true)}
      >
        {children}
      </Button>
      {open ? (
        <VoiceKeyDialog
          onClose={(saved) => {
            setOpen(false)
            if (saved) onSaved?.()
          }}
        />
      ) : null}
    </>
  )
}
