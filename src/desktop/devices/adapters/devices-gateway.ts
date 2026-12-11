/**
 * The hub's devices, for the Devices view: `client.devices`, `client.boat`
 * and the linked devices, read into the view's words. Every gateway runs
 * only its own agents (ADR 1417): another computer runs a gateway of its
 * own, so there are no workers here to pair or list.
 *
 * Phones introduced through Nessa Cloud (ADR 2111) are read from
 * `pairing.pending` and followed live on `pairing.waiting`, which this
 * module is the window's one reader of (`stream-owners.mjs`). Allow and
 * Decline go through Settings' pairing gateway, the one owner of
 * `pairing.approve` and `pairing.deny` and of their refusal sentences.
 */
import {
  pairingWaiting,
  type AuthApi,
  type AwsSetupApi,
  type BoatApi,
  type CredentialApi,
  type DevicesApi,
  type DeviceMachine,
  type PairingApi,
  type PairingWaiting,
} from "@nessa/client"
import type { AwsSetupGateway } from "./aws-setup-gateway"
import type { GatewayPairing } from "./gateway-pairing"
import { linkedDeviceOf } from "../../adapters/linked-device"
import type { LinkedDevice } from "../../model/linked-device"
import type { LinkedDevicesGateway } from "../../settings/adapters/linked-devices-gateway"
import type {
  Approval,
  Enrollment,
  Outcome as PairingOutcome,
} from "../../settings/model/linked-devices"
import type { IntroducedPhone } from "../model/introduced-phones"
import { introducedPhones } from "./introduced-phones"

/** What the Devices view asks of the window's gateway client. */
export interface DevicesClient {
  readonly devices: DevicesApi
  readonly boat: BoatApi
  readonly credentials: CredentialApi
  readonly auth: AuthApi
  /** Absent from a client that does not carry the AWS setup methods. */
  readonly awsSetup?: AwsSetupApi
  readonly pairing: Pick<PairingApi, "pending">
  /** The gateway's push of the phones waiting for the owner: `NessaClient.on`. */
  on(event: "pairing.waiting", handler: (payload: PairingWaiting) => void): () => void
}

/** An answer, or that none came that this window can read. */
export type Outcome<T> = { readonly ok: true; readonly value: T } | { readonly ok: false }

/** What `devices.list` said of the hub. */
export interface DevicesRead {
  readonly hub?: DeviceMachine
  /** The address the hub listens on, such as `0.0.0.0:47650`. */
  readonly listening?: string
}

/** Whether a cloud (Boat) connection is saved. */
export type CloudState = "connected" | "disconnected" | "locked"

export interface DevicesGateway {
  /** Explicitly scoped reader-gateway invitations, when composition supplies them. */
  readonly gatewayPairing?: GatewayPairing
  /** Setting up a team gateway on AWS, when composition supplies it. */
  readonly awsSetup?: AwsSetupGateway
  /** How often an open view reads again. */
  readonly pollMs: number
  list(): Promise<Outcome<DevicesRead>>
  cloud(): Promise<Outcome<CloudState>>
  /** Phones and apps linked to the hub (Settings › Linked devices). */
  linked(): Promise<Outcome<readonly LinkedDevice[]>>
  /** Phones signed in to the owner's Nessa Cloud account waiting for Allow. */
  introduced(): Promise<Outcome<readonly IntroducedPhone[]>>
  /** Approves the key the phone claimed (`[NINTRO-002|test|allow-approves-claimed-key]`). */
  allow(phone: IntroducedPhone): Promise<PairingOutcome<Approval>>
  decline(phone: IntroducedPhone): Promise<PairingOutcome<Enrollment>>
  /**
   * Hears each snapshot of the waiting phones the gateway pushes, on each
   * client the window connects, and at once the latest one already heard.
   * Every listener shares one subscription. Returns a function that stops
   * listening.
   */
  onWaiting(listener: (phones: readonly IntroducedPhone[]) => void): () => void
}

export function devicesGateway(options: {
  readonly connected: () => Promise<DevicesClient>
  readonly pollMs?: number
  readonly gatewayPairing?: GatewayPairing
  readonly awsSetup?: AwsSetupGateway
  /** Settings' pairing gateway, which approves and denies. */
  readonly pairing: Pick<LinkedDevicesGateway, "approve" | "deny">
  /** Each client the window connects, as it connects; absent, nothing is pushed. */
  readonly followClient?: (listener: (client: DevicesClient) => void) => () => void
}): DevicesGateway {
  async function answer<T>(
    run: (client: DevicesClient) => Promise<T>,
  ): Promise<Outcome<T>> {
    try {
      return { ok: true, value: await run(await options.connected()) }
    } catch {
      return { ok: false }
    }
  }
  // One reader of `pairing.waiting` for the whole window, fanned out to every
  // listener — the Devices page, the window's notice and the sidebar's badge —
  // and the latest snapshot handed to one that comes late.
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
      off = client.on("pairing.waiting", heard)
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
      answer(async (client) => {
        const listed = await client.devices.list()
        return {
          ...(listed.hub ? { hub: listed.hub } : {}),
          ...(listed.listening !== undefined ? { listening: listed.listening } : {}),
        }
      }),
    cloud: () => answer(async (client) => (await client.boat.status()).state),
    linked: () =>
      answer(async (client) => {
        const [session, listed] = await Promise.all([
          client.auth.session(),
          client.credentials.list(),
        ])
        return listed.credentials.flatMap((credential) => {
          const device = linkedDeviceOf(credential, session.credentialId)
          return device ? [device] : []
        })
      }),
    introduced: () =>
      answer(async (client) => introducedPhones((await client.pairing.pending()).items)),
    allow: (phone) => options.pairing.approve(phone.invitationId, phone.deviceKey),
    decline: (phone) => options.pairing.deny(phone.invitationId),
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
