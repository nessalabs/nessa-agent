import { NessaRpcError, type AppReview } from "@nessa/client"
import {
  handInstalledAppCredential,
  installedAppGrants,
  openInstalledApp,
  placeInstalledApp,
  runningInstalledApps,
  stopInstalledApp,
  type HostAppPackage,
} from "../../../host"
import type { InstalledAppsGateway } from "./installed-apps-gateway"

export function appSignsIn(review: AppReview): boolean {
  return review.server !== undefined && review.requestedCapabilities.length > 0
}

export async function appMayRun(appId: string): Promise<boolean> {
  return (await installedAppGrants(appId)).granted.includes("localCode")
}

const turns = new Map<string, Promise<unknown>>()
const owedRunning = new Set<string>()

function inTurn<Done>(appId: string, work: () => Promise<Done>): Promise<Done> {
  const mine = (turns.get(appId) ?? Promise.resolve()).then(work)
  const settled = mine
    .catch(() => undefined)
    .then(() => {
      if (turns.get(appId) === settled) turns.delete(appId)
    })
  turns.set(appId, settled)
  return mine
}

async function runsNow(appId: string): Promise<boolean> {
  const running = (await runningInstalledApps()).includes(appId)
  if (running) owedRunning.add(appId)
  return running
}

export async function stopStandaloneApp(appId: string): Promise<void> {
  const underway = turns.has(appId)
  owedRunning.delete(appId)
  const now = stopInstalledApp(appId)
  const settled = inTurn(appId, async () => {
    await now.catch(() => undefined)
    owedRunning.delete(appId)
    if (underway) await stopInstalledApp(appId)
  })
  await Promise.all([now, settled])
}

export function handAppCredential(
  gateway: Pick<InstalledAppsGateway, "issueCredential">,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
): Promise<void> {
  return inTurn(appId, () => issueAndHand(gateway, appId, pkg, digest, requestId))
}

async function issueAndHand(
  gateway: Pick<InstalledAppsGateway, "issueCredential">,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
): Promise<void> {
  const issued = await gateway
    .issueCredential(appId, requestId(), digest)
    .catch((cause: unknown) => {
      if (cause instanceof NessaRpcError && cause.code === "app_requests_nothing")
        return undefined
      throw cause
    })
  const running = await runsNow(appId)
  if (issued) {
    if (running) await stopInstalledApp(appId)
    await placeInstalledApp(appId, pkg, digest)
    await handInstalledAppCredential(appId, issued.credential, issued.expiresAt)
    if (await runsNow(appId)) await stopInstalledApp(appId)
  }
  if (owedRunning.has(appId) && (issued || !running))
    await openInstalledApp(appId, pkg, digest)
  owedRunning.delete(appId)
}

export function replaceAppCredential(
  gateway: Pick<InstalledAppsGateway, "read" | "issueCredential">,
  appId: string,
  requestId: () => string,
): Promise<boolean> {
  return inTurn(appId, async () => {
    if (!(await appMayRun(appId))) return
    await runsNow(appId)
    const { package: pkg, review } = await gateway.read(appId)
    if (appSignsIn(review))
      await issueAndHand(gateway, appId, pkg, review.digest, requestId)
  }).then(
    () => true,
    () => false,
  )
}

export function openStandaloneApp(
  gateway: Pick<InstalledAppsGateway, "read" | "issueCredential">,
  appId: string,
  requestId: () => string,
): Promise<void> {
  return inTurn(appId, async () => {
    const { package: pkg, review } = await gateway.read(appId)
    await placeInstalledApp(appId, pkg, review.digest)
    if (
      appSignsIn(review) &&
      (await appMayRun(appId)) &&
      !(await runningInstalledApps()).includes(appId)
    ) {
      await issueAndHand(gateway, appId, pkg, review.digest, requestId)
    }
    await openInstalledApp(appId, pkg, review.digest)
    owedRunning.delete(appId)
  })
}
