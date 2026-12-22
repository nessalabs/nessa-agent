import { useContext, useEffect, useState } from "react"
import type { AppViewPlace } from "../../workspace/model/app-view"
import { frameBridge, type FrameBridge } from "../adapters/frame-bridge-driver"
import { useAppProject } from "./use-app-project"
import { InstalledAppsContext } from "./installed-apps-context"

export function useFrameBridge(
  appId: string,
  view: string,
  place: AppViewPlace,
): FrameBridge | undefined {
  const { appSessions } = useContext(InstalledAppsContext)
  const [bridge, setBridge] = useState<FrameBridge>()
  const projectId = useAppProject(appId)
  useEffect(() => {
    const made = frameBridge(appId, { view, place }, appSessions, crypto.randomUUID())
    setBridge(made)
    return () => made.end()
  }, [appId, view, place, appSessions])
  useEffect(() => {
    bridge?.project(projectId)
  }, [bridge, projectId])
  return bridge
}
