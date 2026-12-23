import { NessaRpcError, type AppReview } from "@nessa/client/internal"
import {
  handInstalledAppCredential,
  installedAppGrants,
  openInstalledApp,
  placeInstalledApp,
  runningInstalledApps,
  stopInstalledApp,
  type HostAppPackage,
} from "../../../host"
import {
  AppNotPlacedError,
  GatewayReplacedError,
  type AppChangeGateway,
} from "./installed-apps-gateway"

type OpeningGateway = Pick<AppChangeGateway, "read" | "issueCredential"> &
  Partial<Pick<AppChangeGateway, "ensureLive">>
type HandingGateway = Omit<OpeningGateway, "read">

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
    .catch((cause: unknown) => {
      if (cause instanceof GatewayReplacedError) owedRunning.delete(appId)
    })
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
  gateway: HandingGateway,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
): Promise<void> {
  return inTurn(appId, () => issueAndHand(gateway, appId, pkg, digest, requestId))
}

async function issueAndHand(
  gateway: HandingGateway,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
): Promise<void> {
  gateway.ensureLive?.()
  const issued = await gateway
    .issueCredential(appId, requestId(), digest)
    .catch((cause: unknown) => {
      if (cause instanceof NessaRpcError && cause.code === "app_requests_nothing")
        return undefined
      throw cause
    })
  const running = await runsNow(appId)
  gateway.ensureLive?.()
  if (issued) {
    if (running) await stopInstalledApp(appId)
    gateway.ensureLive?.()
    await placeInstalledApp(appId, pkg, digest)
    gateway.ensureLive?.()
    await handInstalledAppCredential(appId, issued.credential, issued.expiresAt)
    if (await runsNow(appId)) await stopInstalledApp(appId)
  }
  gateway.ensureLive?.()
  if (owedRunning.has(appId) && (issued || !running))
    await openInstalledApp(appId, pkg, digest)
  owedRunning.delete(appId)
}

export function endAppCredentials(
  gateway: Pick<AppChangeGateway, "revokeCredentials">,
  appId: string,
  requestId: () => string,
): Promise<number> {
  return inTurn(appId, () => gateway.revokeCredentials(appId, requestId()))
}

export function replaceAppCredential(
  gateway: OpeningGateway,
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

export async function signInAfterInstall(
  gateway: HandingGateway,
  pkg: HostAppPackage,
  review: AppReview,
  requestId: () => string,
): Promise<void> {
  if (!appSignsIn(review)) return
  const { appId, digest } = review
  try {
    if (await appMayRun(appId))
      await handAppCredential(gateway, appId, pkg, digest, requestId)
  } catch (cause) {
    if (cause instanceof GatewayReplacedError) throw cause
    throw new AppNotPlacedError(appId, cause)
  }
}

export function openStandaloneApp(
  gateway: OpeningGateway,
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
    gateway.ensureLive?.()
    await openInstalledApp(appId, pkg, review.digest)
    owedRunning.delete(appId)
  })
}
