import { useContext, useEffect, useRef, useState } from "react"
import pageClient from "virtual:nessa-page-client"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { FailureArt, FailureState } from "@nessa-ui/react/failure-art"
import { hasNativeHost, saveFile } from "../../../host"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { CopyDetailsButton } from "../../ui/copy-error-details"
import { appPageFonts } from "./app-page-fonts"
import { SandboxedDocumentFrame } from "../../widgets/app/ui/sandboxed-document-frame"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { workspaceShortcuts } from "../../workspace/ui/layouts/shortcuts"
import { useWorkspaceFrame } from "../../workspace/ui/workspace-frame"
import { pressOf } from "../../adapters/key-bindings"
import { goneFrom, unloadedDetails } from "../adapters/installed-apps-gateway"
import { openStandaloneApp } from "../adapters/open-standalone-app"
import { prepareMountedPackage } from "../model/mounted-package"
import { listedDigest, seeListedDigest, unseenVersion } from "../model/mounted-version"
import { InstalledAppsContext } from "./installed-apps-context"
import "./mounted-app-page.css"
import type { ShownPlace } from "../../workspace/model/app-view"
import { appName } from "../model/app-name"
import { sidebarView, wholeAppView } from "../model/app-views"
import { heldAsks } from "../model/setup-sheet"
import { AppPick, useAppPicks } from "./app-pick"
import { useFrameBridge } from "./use-frame-bridge"
import { useOpenReference } from "./use-open-reference"

const switcherKey = pressOf(workspaceShortcuts, "switcher")
const openExternalLink = openInBrowser(hasNativeHost())

type MountPhase =
  | { readonly kind: "no_sandbox" }
  | { readonly kind: "loading" }
  | { readonly kind: "ready"; readonly html: string; readonly title: string }
  | { readonly kind: "dynamic_standalone_only" }
  | { readonly kind: "not_installed" }
  | { readonly kind: "view_removed" }
  | { readonly kind: "unshowable"; readonly message: string; readonly details: string }
  | { readonly kind: "unavailable"; readonly message: string; readonly details: string }
  | { readonly kind: "took_keyboard" }
  | { readonly kind: "crashed" }

export function MountedAppPage({
  appId,
  view: named,
  place = "sidebar",
  at,
  tab,
  sessionId,
  onPressed,
  onOpened,
}: {
  appId: string
  view?: string
  place?: ShownPlace
  at?: string
  tab?: string
  sessionId?: string
  onPressed?: () => void
  onOpened?: () => void
}) {
  const { gateway, sandbox, installable, listing, requestId } =
    useContext(InstalledAppsContext)
  const sidebar = useSidebarView()
  const { openSwitcher } = useWorkspaceFrame()
  const listed =
    listing.kind === "ready"
      ? listing.apps.find((entry) => entry.pluginId === appId)
      : undefined
  const view = named ?? (listed && sidebarView(listed)?.id) ?? wholeAppView.id
  const removed: MountPhase | undefined =
    place === "sidebar" || listing.kind !== "ready"
      ? undefined
      : listed === undefined
        ? { kind: "not_installed" }
        : place === "tab" || listed.views.some((each) => each.id === view)
          ? undefined
          : { kind: "view_removed" }
  const { picks, picking, closed } = useAppPicks()
  const bridge = useFrameBridge(appId, view, place, {
    at,
    tab,
    sessionId,
    onOpened,
    picks,
  })
  const openReference = useOpenReference({ appId, view }, place)
  const [loaded, setPhase] = useState<MountPhase>(() =>
    sandbox ? { kind: "loading" } : { kind: "no_sandbox" },
  )
  const phase = removed ?? loaded
  const [reloadNonce, setReloadNonce] = useState(0)
  const [version, setVersion] = useState(() => unseenVersion(appId))
  const seenVersion = seeListedDigest(
    version,
    appId,
    listedDigest(listing.kind === "ready" ? listing.apps : undefined, appId),
  )
  if (seenVersion !== version) setVersion(seenVersion)
  const generation = seenVersion.generation
  const [openingStandalone, setOpeningStandalone] = useState(false)
  const [standaloneError, setStandaloneError] = useState<string | null>(null)
  const ownerRef = useRef({ mounted: true, appId })
  ownerRef.current = { mounted: true, appId }

  useEffect(() => {
    ownerRef.current = { mounted: true, appId }
    setOpeningStandalone(false)
    setStandaloneError(null)
    return () => {
      ownerRef.current = { mounted: false, appId }
    }
  }, [appId])

  useEffect(() => {
    if (place !== "sidebar" || listing.kind !== "ready") return
    const stillPresent = listing.apps.some(
      (entry) => entry.pluginId === appId && entry.mountedSidebar === true,
    )
    if (!stillPresent) {
      sidebar?.dispatch({ type: "appRemoved", appId })
    }
  }, [listing, appId, sidebar, place])

  useEffect(() => {
    if (!sandbox) {
      setPhase({ kind: "no_sandbox" })
      return
    }
    if (!gateway) {
      setPhase({
        kind: "unavailable",
        message: "Connect a gateway to open this app.",
        details: "gateway_disconnected",
      })
      return
    }
    let cancelled = false
    setPhase({ kind: "loading" })

    gateway
      .read(appId)
      .then(async (checked) => {
        if (cancelled) return
        if (
          (place === "pane" || place === "focus") &&
          !checked.review.views.some((declared) => declared.id === view)
        ) {
          setPhase({ kind: "view_removed" })
          return
        }
        const prepared = await prepareMountedPackage(checked)
        if (cancelled) return
        if (prepared.kind === "ready") {
          setPhase({ kind: "ready", html: prepared.html, title: prepared.title })
          return
        }
        if (prepared.reason === "dynamic_standalone_only") {
          setPhase({ kind: "dynamic_standalone_only" })
          return
        }
        setPhase({
          kind: "unshowable",
          message:
            prepared.reason === "digest_mismatch"
              ? "Its files changed since you added it. Remove it and add it again."
              : "It can’t be shown inside Nessa.",
          details: prepared.reason,
        })
      })
      .catch((cause: unknown) => {
        if (cancelled) return
        if (goneFrom(cause)) {
          setPhase({ kind: "not_installed" })
        } else {
          const details = unloadedDetails(cause)
          setPhase({
            kind: "unavailable",
            message:
              place === "sidebar"
                ? "Could not load this app right now. Your pin is kept."
                : "Could not load this app right now.",
            details,
          })
        }
      })

    return () => {
      cancelled = true
    }
  }, [appId, gateway, sandbox, reloadNonce, generation, place, view])

  const rightsNow = async () => {
    const held = await gateway?.permissions(appId)
    return held ? heldAsks(held.requested, held.turnedOff) : []
  }

  const handleOpenStandalone = () => {
    if (!gateway || !installable || openingStandalone) return
    const targetAppId = appId
    setOpeningStandalone(true)
    setStandaloneError(null)
    void openStandaloneApp(gateway, targetAppId, requestId)
      .catch(() => {
        if (!ownerRef.current.mounted || ownerRef.current.appId !== targetAppId) return
        setStandaloneError("Could not open this app in a standalone window.")
      })
      .finally(() => {
        if (!ownerRef.current.mounted || ownerRef.current.appId !== targetAppId) return
        setOpeningStandalone(false)
      })
  }

  return (
    <div className="mounted-app-page" data-mounted-app={appId} data-place={place}>
      {picking ? <AppPick picking={picking} rights={rightsNow} closed={closed} /> : null}
      <div className="mounted-app-body">
        {phase.kind === "ready" && sandbox ? (
          <SandboxedDocumentFrame
            key={`${appId}:${reloadNonce}:${generation}`}
            html={phase.html}
            title={phase.title}
            sandbox={sandbox}
            className="mounted-app-frame"
            injectHostTokens
            onOpenLink={(url) => void openExternalLink(url)}
            onOpen={(reference, opens) => {
              const refused = openReference.open(reference, opens)
              if (refused === undefined) onOpened?.()
              return refused
            }}
            openPass={openReference.pass}
            onSaveFile={({ filename, mime, content }) =>
              void saveFile(new Blob([content], { type: mime }), filename).catch(
                () => undefined,
              )
            }
            onPressed={onPressed}
            onKeepsTakingKeys={() => setPhase({ kind: "took_keyboard" })}
            hostKey={switcherKey}
            onHostKey={() => openSwitcher("open")}
            onTimeout={() =>
              setPhase({
                kind: "unshowable",
                message: "It took too long to start. Restart Nessa and try again.",
                details: "sandbox_proxy_timeout",
              })
            }
            onCrashed={() => setPhase({ kind: "crashed" })}
            bridge={bridge}
            client={pageClient}
            fonts={appPageFonts}
            dataAttributes={{ "data-mounted-app-frame": appId }}
          />
        ) : phase.kind === "loading" ? (
          <div className="mounted-app-state" data-mounted-app-state="loading">
            <EmptyState
              title={`Loading ${appName(appId)}…`}
              description="Verifying the app package before opening it."
            />
          </div>
        ) : phase.kind === "no_sandbox" ? (
          <div
            className="mounted-app-state"
            role="alert"
            data-mounted-app-state="no_sandbox"
          >
            <FailureState
              title="This app can’t open here"
              description="Restart Nessa and try again."
              action={<CopyDetailsButton variant="tinted" details="no_sandbox" />}
            />
          </div>
        ) : phase.kind === "dynamic_standalone_only" ? (
          <div
            className="mounted-app-state"
            data-mounted-app-state="dynamic_standalone_only"
          >
            <EmptyState
              media={<FailureArt scene="bridge" />}
              title="Opens in its own window"
              description={
                standaloneError ??
                "This app runs a local server rather than a static sidebar page."
              }
              action={
                installable ? (
                  <Button
                    variant="tinted"
                    size="sm"
                    disabled={openingStandalone}
                    onClick={handleOpenStandalone}
                  >
                    Open standalone
                  </Button>
                ) : undefined
              }
            />
          </div>
        ) : phase.kind === "not_installed" ? (
          <div
            className="mounted-app-state"
            role="alert"
            data-mounted-app-state="not_installed"
          >
            <FailureState
              title="App is no longer installed"
              description="This app was removed from the gateway."
              action={
                <CopyDetailsButton variant="tinted" details="plugin_not_installed" />
              }
            />
          </div>
        ) : phase.kind === "view_removed" ? (
          <div
            className="mounted-app-state"
            role="alert"
            data-mounted-app-state="view_removed"
          >
            <FailureState
              title="This page is no longer in the app"
              description={`${appName(appId)} was updated and doesn’t have this page any more.`}
              action={<CopyDetailsButton variant="tinted" details="app_view_removed" />}
            />
          </div>
        ) : phase.kind === "took_keyboard" ? (
          <div
            className="mounted-app-state"
            role="alert"
            data-mounted-app-state="took_keyboard"
          >
            <FailureState
              title="Nessa stopped this page"
              description="It kept taking the keyboard while you were working elsewhere."
              action={
                <div className="mounted-app-actions">
                  <CopyDetailsButton details="app_took_keyboard" />
                  <Button
                    variant="tinted"
                    size="sm"
                    onClick={() => setReloadNonce((n) => n + 1)}
                  >
                    Reload
                  </Button>
                </div>
              }
            />
          </div>
        ) : phase.kind === "crashed" ? (
          <div
            className="mounted-app-state"
            role="alert"
            data-mounted-app-state="crashed"
          >
            <FailureState
              title="This app stopped unexpectedly"
              description="Reload to start it again."
              action={
                <div className="mounted-app-actions">
                  <CopyDetailsButton details="sandbox_app_left" />
                  <Button
                    variant="tinted"
                    size="sm"
                    onClick={() => setReloadNonce((n) => n + 1)}
                  >
                    Reload
                  </Button>
                </div>
              }
            />
          </div>
        ) : phase.kind === "unshowable" || phase.kind === "unavailable" ? (
          <div
            className="mounted-app-state"
            role="alert"
            data-mounted-app-state={phase.kind}
          >
            <FailureState
              title={
                phase.kind === "unshowable"
                  ? "Couldn’t open this app"
                  : "Couldn’t reach this app"
              }
              description={phase.message}
              action={
                phase.kind === "unavailable" ? (
                  <div className="mounted-app-actions">
                    <CopyDetailsButton details={phase.details} />
                    <Button
                      variant="tinted"
                      size="sm"
                      onClick={() => setReloadNonce((n) => n + 1)}
                    >
                      Try again
                    </Button>
                  </div>
                ) : (
                  <CopyDetailsButton variant="tinted" details={phase.details} />
                )
              }
            />
          </div>
        ) : null}
      </div>
    </div>
  )
}

export default MountedAppPage
