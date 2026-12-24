import assert from "node:assert/strict"
import { waitFor, type PersonClient } from "../src/index.ts"

export const PAIR_TIMEOUT_MS = 45_000

export type PairedGateway = {
  readonly peerKey: readonly number[]
  readonly credentialId: string
}

export function samePeerKey(
  left: readonly number[] | undefined,
  right: readonly number[],
): boolean {
  return (
    left !== undefined &&
    left.length === right.length &&
    left.every((byte, index) => byte === right[index])
  )
}

export async function pairGateway(
  follower: PersonClient,
  grantor: PersonClient,
  grantorAddress: string,
  abort: AbortSignal,
): Promise<PairedGateway> {
  const created = await grantor.calls.machines.createPairing({ enrollee: "gateway" })
  const joined = await follower.calls.machines.addPeerGateway({
    address: grantorAddress,
    code: created.code,
  })
  const peerKey = [...joined.peerKey]
  const claimed = await waitFor(
    async () =>
      (
        await grantor.calls.machines.getPairing({
          invitationId: created.status.invitationId,
        })
      ).claimedDeviceKey ?? null,
    (key) => key !== null,
    AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
    "follower to claim grantor invitation",
  )
  assert.ok(claimed)
  const approved = await grantor.calls.machines.approvePairing({
    invitationId: created.status.invitationId,
    deviceKey: claimed,
  })
  assert.equal(approved.activationStopped, undefined)

  const peer = await waitFor(
    async () => {
      const found = (await follower.calls.machines.listPeerGateways()).items.find(
        (item) => samePeerKey(item.peerKey, peerKey),
      )
      return found?.phase === "active" && found.credentialId ? found : null
    },
    (found) => found !== null,
    AbortSignal.any([abort, AbortSignal.timeout(PAIR_TIMEOUT_MS)]),
    "follower peer enrollment to become active",
  )
  assert.ok(peer?.credentialId)
  return { peerKey, credentialId: peer.credentialId }
}
