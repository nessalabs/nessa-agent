import {
  pairingWaiting,
  type ClientGroups,
  type DeviceMachine,
  type PairingWaiting,
} from "@nessa/client/internal"
import type { AwsSetupGateway } from "./aws-setup-gateway"
import type { GatewayPairing } from "./gateway-pairing"
import { linkedDevicesOf } from "../../adapters/linked-device"
import type { LinkedDevice } from "../../model/linked-device"
import type { LinkedDevicesGateway } from "../../settings/adapters/linked-devices-gateway"
import type { AccountDevices } from "../../settings/model/account-devices"
import type {
  Approval,
  Enrollment,
  Outcome as PairingOutcome,
} from "../../settings/model/linked-devices"
import type { IntroducedPhone } from "../model/introduced-phones"
import { introducedPhones } from "./introduced-phones"

export type DevicesCalls = Pick<ClientGroups, "connection" | "machines" | "organization">

export interface PairingNews {
  on(
    event: "pairings.waitingChanged",
    handler: (payload: PairingWaiting) => void,
  ): () => void
}

export type Outcome<T> = { readonly ok: true; readonly value: T } | { readonly ok: false }

export interface DevicesRead {
  readonly hub?: DeviceMachine
  readonly listening?: string
}

export interface DevicesGateway {
  readonly gatewayPairing?: GatewayPairing
  readonly awsSetup?: AwsSetupGateway
  readonly pollMs: number
  list(): Promise<Outcome<DevicesRead>>
  load(gatewayId: string): Promise<Outcome<DeviceMachine | undefined>>
  linked(): Promise<Outcome<readonly LinkedDevice[]>>
  allow(phone: IntroducedPhone): Promise<PairingOutcome<Approval>>
  decline(phone: IntroducedPhone): Promise<PairingOutcome<Enrollment>>
  alwaysAllow(): Promise<PairingOutcome<AccountDevices>>
  onWaiting(listener: (phones: readonly IntroducedPhone[]) => void): () => void
}

export function devicesGateway(options: {
  readonly connected: () => Promise<DevicesCalls>
  readonly machinesOn: (gatewayId: string) => Promise<Pick<ClientGroups, "machines">>
  readonly pollMs?: number
  readonly gatewayPairing?: GatewayPairing
  readonly awsSetup?: AwsSetupGateway
  readonly pairing: Pick<LinkedDevicesGateway, "approve" | "deny" | "setAccountDevices">
  readonly followClient?: (listener: (client: PairingNews) => void) => () => void
}): DevicesGateway {
  async function answer<T>(
    run: (calls: DevicesCalls) => Promise<T>,
  ): Promise<Outcome<T>> {
    try {
      return { ok: true, value: await run(await options.connected()) }
    } catch {
      return { ok: false }
    }
  }
  const listeners = new Set<(phones: readonly IntroducedPhone[]) => void>()
  let latest: readonly IntroducedPhone[] | undefined
  let following: (() => void) | undefined
  function followWaiting(follow: NonNullable<typeof options.followClient>): () => void {
    let stopped = false
    let turn = 0
    let off = () => {}
    const heard = (payload: unknown) => {
      let items: PairingWaiting["items"]
      try {
        items = pairingWaiting(payload).items
      } catch {
        return
      }
      const mine = ++turn
      void introducedPhones(items).then((phones) => {
        if (stopped || mine !== turn) return
        latest = phones
        for (const listener of [...listeners]) listener(phones)
      })
    }
    const stopFollowing = follow((client) => {
      off()
      off = client.on("pairings.waitingChanged", heard)
    })
    return () => {
      stopped = true
      stopFollowing()
      off()
    }
  }
  return {
    pollMs: options.pollMs ?? 5_000,
    gatewayPairing: options.gatewayPairing,
    awsSetup: options.awsSetup,
    list: () =>
      answer(async ({ machines }) => {
        const listed = await machines.getOverview()
        return {
          ...(listed.hub ? { hub: listed.hub } : {}),
          ...(listed.listening !== undefined ? { listening: listed.listening } : {}),
        }
      }),
    async load(gatewayId) {
      try {
        const { machines } = await options.machinesOn(gatewayId)
        return { ok: true, value: (await machines.getOverview()).hub }
      } catch {
        return { ok: false }
      }
    },
    linked: () => answer(linkedDevicesOf),
    allow: (phone) => options.pairing.approve(phone.invitationId, phone.deviceKey),
    decline: (phone) => options.pairing.deny(phone.invitationId),
    alwaysAllow: () => options.pairing.setAccountDevices("always"),
    onWaiting(listener) {
      if (!options.followClient) return () => {}
      listeners.add(listener)
      if (latest !== undefined) listener(latest)
      following ??= followWaiting(options.followClient)
      return () => {
        listeners.delete(listener)
        if (listeners.size > 0) return
        following?.()
        following = undefined
        latest = undefined
      }
    },
  }
}
