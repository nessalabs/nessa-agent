import { Suspense, useCallback, useLayoutEffect, useRef, useState } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { hasNativeHost } from "../../../../host/window"
import { useKeyBindings, type Binding } from "../../../adapters/key-bindings"
import { isMac } from "../../../adapters/platform"
import { matchesChord } from "../../../model/keyboard"
import type { BrowserControls, BrowserLocation } from "../../../browser/browser-view"
import type { LinkPreview as Preview } from "../../../browser/model/link-preview"
import { useBrowserOverlay } from "../../../browser/browser-runtime"
import { SampleBrowser } from "../../../browser/sample-browser"
import { SurfaceBoundary } from "../../../lazy/lazy-surface"
import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  keepLinkPreview,
  previewLink,
  type LinkLanding,
} from "../../adapters/store/link-commands"
import { workspaceActions } from "../../adapters/store/slice"
import { useLinkFlight } from "./use-link-flight"
import { useCloudBrowserSource } from "../chrome/cloud-browser-source"
import { browserView } from "../chrome/panel-content"
import "./link-preview.css"

const escapeKey: Binding<PreviewCommand> = { chord: { code: "Escape" }, command: "close" }

type PreviewCommand = "close" | "focusAddress" | "keep"

const previewKeys: readonly Binding<PreviewCommand>[] = [
  { chord: { code: "KeyW", command: true }, command: "close" },
  { chord: { code: "KeyL", command: true }, command: "focusAddress" },
  { chord: { code: "Enter", command: true }, command: "keep" },
]

export default function LinkPreview({
  preview,
  landing,
}: {
  preview: Preview
  landing: LinkLanding
}) {
  const dispatch = useWorkspaceDispatch()
  const source = useCloudBrowserSource(preview.sessionId)
  const keepable = useWorkspaceSelector(landing.offered)
  const [besideFits, setBesideFits] = useState(false)
  const [panel, setPanel] = useState<HTMLDivElement | null>(null)
  const controls = useRef<BrowserControls>(null)
  const { id } = preview
  useBrowserOverlay(true, id)
  useLayoutEffect(() => {
    const fit = () =>
      setBesideFits(landing.beside ? dispatch(landing.beside.offered()) : false)
    fit()
    window.addEventListener("resize", fit)
    return () => window.removeEventListener("resize", fit)
  }, [dispatch, landing])
  const close = useCallback(
    () => dispatch(workspaceActions.linkPreviewStepped({ kind: "closed", id })),
    [dispatch, id],
  )
  const { fromLink, askClose } = useLinkFlight({
    id,
    panel,
    coverPage: useCallback(
      () => controls.current?.leave?.() ?? Promise.resolve(true),
      [],
    ),
    close,
  })
  const keep = (open: LinkLanding["open"]) => dispatch(keepLinkPreview(open))
  const moved = useCallback(
    (location: BrowserLocation | null) => {
      if (!location?.url) return
      const { url, title = null, cloud = null } = location
      dispatch(
        workspaceActions.linkPreviewStepped({ kind: "moved", id, url, title, cloud }),
      )
    },
    [dispatch, id],
  )
  const run = (command: PreviewCommand) => {
    if (command === "close") askClose()
    else if (command === "focusAddress") controls.current?.focusAddress()
    else if (keepable) keep(landing.open)
  }
  useKeyBindings(previewKeys, run, { over: true })
  const trailing = (
    <span className="link-preview-actions">
      {landing.beside && besideFits ? (
        <IconButton
          icon="openBeside"
          label="Open beside"
          className="workspace-browser-kept"
          onClick={() => landing.beside && keep(landing.beside.open)}
        />
      ) : null}
      {keepable ? (
        <IconButton
          icon="maximize"
          label={landing.label}
          className="workspace-browser-kept"
          onClick={() => keep(landing.open)}
        />
      ) : null}
      <IconButton
        icon="close"
        label="Close"
        className="workspace-browser-kept"
        onPointerEnter={() => controls.current?.prepareCover?.()}
        onClick={askClose}
      />
    </span>
  )
  const name = preview.title ?? new URL(preview.url).host
  return (
    <Dialog
      open
      size="full"
      title={name}
      titleHidden
      showCloseButton={false}
      className="link-preview"
      data-link-preview={preview.url}
      data-from-link={fromLink || undefined}
      ref={setPanel}
      onEscapeKeyDown={(event) => {
        if (document.activeElement?.closest("[data-editing]")) event.preventDefault()
      }}
      onOpenChange={(open) => {
        if (!open) askClose()
      }}
    >
      {hasNativeHost() ? (
        <SurfaceBoundary place="inline">
          <Suspense fallback={null}>
            <browserView.Surface
              peek={id}
              forwardSource={source}
              initialUrl={preview.asked}
              privateTab={preview.private}
              onLocationChange={moved}
              onOpenTab={(url, priv) => {
                close()
                dispatch(
                  previewLink({
                    url,
                    private: priv === true,
                    sessionId: preview.sessionId,
                  }),
                )
              }}
              onPageKey={(press) => {
                const pressed = [escapeKey, ...previewKeys].find(({ chord }) =>
                  matchesChord(press, chord, isMac),
                )
                if (!pressed || (pressed.command === "keep" && !keepable)) return false
                run(pressed.command)
                return true
              }}
              controlRef={controls}
              trailing={trailing}
              aria-label={name}
            />
          </Suspense>
        </SurfaceBoundary>
      ) : (
        <SampleBrowser
          active
          peek
          initialUrl={preview.asked}
          initialTitle={null}
          controlRef={controls}
          onLocationChange={moved}
          trailing={trailing}
        />
      )}
    </Dialog>
  )
}
