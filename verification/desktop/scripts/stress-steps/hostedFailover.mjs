import { hostedGateway, refusalOf } from "../lib/hosted-gateway.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"

/**
 * Hosted sign-in survives a leader change (two-replica check): people
 * signed in on the leader are the same Nessa people on its successor, a
 * session there is refreshed with session.refresh, a person the provider
 * removed while no replica led is refused once the new leader caught up
 * with the directory, and a person it added meanwhile signs in.
 *
 * In production both replicas stand behind one address, so one sign-in's
 * tokens serve either. Here each replica has its own port, so the tokens a
 * person got for the leader are held again for its successor's address.
 */
export default async function hostedFailoverStep(pair, step, failures) {
  const idp = pair.idp
  if (!idp) {
    failures.push("hostedFailover: the pair was started without an identity provider")
    return false
  }
  const before = failures.length
  const round = step.index ?? 0
  const [stays, leaves, joins] = ["stays", "leaves", "joins"].map(
    (each) => `user_failover_${each}_${round}`,
  )
  const leader = await pair.leader()
  const onLeader = hostedGateway(idp, { url: leader.url }, `${pair.instance}-hosted`)
  idp.member(stays)
  idp.member(leaves)
  if (!(await onLeader.applied()))
    failures.push("hostedFailover: the leader did not read the provider's directory")
  const first = await onLeader.signIn(stays)
  const gone = await onLeader.signIn(leaves)
  const principal = first.client.productSession.principalId
  const tokens = await first.signIn.tokens()
  const goneTokens = await gone.signIn.tokens()

  // The leader dies; the provider changes while nobody leads.
  leader.kill()
  await leader.exited(5_000)
  idp.remove(leaves)
  idp.member(joins)
  const next = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
    failures.push(`hostedFailover: ${error.message}`)
    return null
  })
  first.client.close()
  gone.client.close()
  if (!next) return false
  const onNext = hostedGateway(idp, { url: next.url }, `${pair.instance}-hosted-next`)
  try {
    // Signing in waits for the new leader's catch-up read; until then the
    // gateway answers temporarily unavailable and the client tries again.
    let again
    await waitFor(async () => {
      again = await onNext.resume(stays, tokens).catch(() => undefined)
      return again
    }, 30_000)
    if (!again)
      failures.push(
        "hostedFailover: a signed-in person could not sign in on the new leader",
      )
    else {
      if (again.client.productSession.principalId !== principal)
        failures.push(
          "hostedFailover: the new leader made another Nessa person for the same provider user",
        )
      const fresh = await again.signIn.refresh()
      const renewed = await again.client.auth
        .refresh(fresh.idToken)
        .catch((error) => error)
      if (renewed?.expiresAt !== fresh.expiresAt)
        failures.push(
          `hostedFailover: session.refresh on the new leader answered ${renewed?.code ?? renewed?.expiresAt}`,
        )
    }
    const refused = await onNext.resume(leaves, goneTokens).then(
      (session) => (session.client.close(), "admitted"),
      (error) => refusalOf(error) ?? `failed: ${error?.message}`,
    )
    if (refused !== "authentication_failed" && refused !== "unauthorized")
      failures.push(
        `hostedFailover: a person removed during the failover was answered ${refused} on the new leader`,
      )
    const added = await onNext.signIn(joins).catch((error) => error)
    if (!added?.client)
      failures.push(
        `hostedFailover: a person added during the failover could not sign in: ${added?.message}`,
      )
  } finally {
    await onNext.closeClients()
    await pair.start(leader.slot)
  }
  return failures.length === before
}
