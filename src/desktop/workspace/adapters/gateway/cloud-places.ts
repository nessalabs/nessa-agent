import type { ClientGroups } from "@nessa/client/internal"
import type { CloudPlaces } from "../../application/ports"
import type { CloudKind, GatewayRegistryPort } from "../../application/gateway-registry"
import type { GatewaySnapshot } from "../../model/gateway-id"

/** How long a sign-in in the browser, or a box waking, is waited for. */
export const SIGN_IN_WAIT_MS = 10 * 60_000
export const REACH_WAIT_MS = 3 * 60_000

/**
 * The cloud half of switching where a project runs, on the Mac gateway's
 * own client and the window's gateway registry.
 */
export function cloudPlaces(options: {
  readonly connected: () => Promise<
    Pick<ClientGroups, "machines"> & {
      readonly productSession?: { readonly gatewayId: string }
    }
  >
  readonly registry: GatewayRegistryPort
  readonly open: (url: string) => void
  readonly after: (ms: number, run: () => void) => () => void
  readonly now: () => number
  readonly pollMs?: number
}): CloudPlaces {
  const pollMs = options.pollMs ?? 2000
  const wait = (ms: number) => new Promise<void>((done) => options.after(ms, done))
  type Connected = Awaited<ReturnType<CloudPlaces["connect"]>>
  const connect: Readonly<
    Record<CloudKind, (wanted: () => boolean) => Promise<Connected>>
  > = {
    async agent37() {
      const { state } = await (await options.connected()).machines.getAgent37Status()
      return state === "connected" || state === "locked" ? state : "not-connected"
    },
    async boat(wanted) {
      const { machines } = await options.connected()
      const { state } = await machines.getBoatStatus()
      if (state === "connected" || state === "locked") return state
      if (!wanted()) return "failed"
      const started = await machines.signInBoat()
      if (started.state === "connected") return "connected"
      if (started.state === "locked") return "locked"
      if (started.signIn?.state === "waiting" && started.signIn.url && wanted())
        options.open(started.signIn.url)
      const until = options.now() + SIGN_IN_WAIT_MS
      while (wanted() && options.now() < until) {
        await wait(pollMs)
        const status = await machines.getBoatStatus()
        if (status.state === "connected") return "connected"
        if (status.state === "locked") return "locked"
        if (status.signIn?.state !== "waiting") return "failed"
      }
      return "failed"
    },
  }
  return {
    async chosen() {
      return (await (await options.connected()).machines.getBoxProvider()).cloud
    },
    connect: (cloud, wanted) => connect[cloud](wanted),
    async box(cloud) {
      if (!options.registry.ensureCloudBox) throw new Error("No cloud boxes here")
      const box = await options.registry.ensureCloudBox(cloud)
      if (!box.cloudBox) throw new Error("The cloud box has no box id")
      return { gatewayId: box.gatewayId, boxId: box.cloudBox.boxId }
    },
    async reach(gatewayId) {
      const status = () =>
        options.registry.list().find((gateway) => gateway.gatewayId === gatewayId)?.status
      if (status() === "connected") return
      await new Promise<void>((resolve, reject) => {
        let settled = false
        let stop = () => {}
        let cancel = () => {}
        const finish = (error?: Error) => {
          if (settled) return
          settled = true
          stop()
          cancel()
          if (error) reject(error)
          else resolve()
        }
        cancel = options.after(REACH_WAIT_MS, () =>
          finish(new Error("The cloud box did not answer")),
        )
        stop = options.registry.subscribe((gateways: readonly GatewaySnapshot[]) => {
          const now = gateways.find((gateway) => gateway.gatewayId === gatewayId)?.status
          if (now === "connected") finish()
          else if (now === "auth-refused" || now === "refused" || now === undefined)
            finish(new Error(`The cloud box is ${now ?? "gone"}`))
        })
        if (settled) stop()
        else if (status() === "connected") finish()
        else if (options.registry.wake)
          options.registry
            .wake(gatewayId)
            .catch((error: unknown) =>
              finish(error instanceof Error ? error : new Error(String(error))),
            )
      })
    },
    async identity() {
      const identity = (await options.connected()).productSession?.gatewayId
      if (!identity) throw new Error("The Mac's gateway has not said who it is")
      return identity
    },
  }
}
