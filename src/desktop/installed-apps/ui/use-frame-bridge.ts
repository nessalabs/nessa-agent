import { useContext, useEffect, useState } from "react"
import type { AppViewPlace } from "../../workspace/model/app-view"
import { frameBridge, type FrameBridge } from "../adapters/frame-bridge-driver"
import { InstalledAppsContext } from "./installed-apps-context"

export function useFrameBridge(
  appId: string,
  view: string,
  place: AppViewPlace,
): FrameBridge | undefined {
  const { appSessions, listing, pickedCommands } = useContext(InstalledAppsContext)
  const [bridge, setBridge] = useState<FrameBridge>()
  const projectId =
    listing.kind === "ready"
      ? listing.apps.find((app) => app.appId === appId)?.setup?.projectId
      : undefined
  useEffect(() => {
    const page = { appId, view }
    const inPane = place === "pane"
    const made = frameBridge(
      appId,
      { view, place },
      appSessions,
      crypto.randomUUID(),
      () => (inPane ? pickedCommands.take(page) : undefined),
    )
    const unwatch = inPane
      ? pickedCommands.watch(page, () => made.commandWaiting())
      : undefined
    setBridge(made)
    return () => {
      unwatch?.()
      made.end()
    }
  }, [appId, view, place, appSessions, pickedCommands])
  useEffect(() => {
    bridge?.project(projectId)
  }, [bridge, projectId])
  return bridge
}
