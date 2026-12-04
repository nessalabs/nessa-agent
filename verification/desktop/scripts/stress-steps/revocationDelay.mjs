import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { log } from "../lib/cli.mjs"
import { startHostedGateway } from "../lib/hosted-gateway.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "revocationDelays",
  default: 1,
  what: "times the hosted sign-in's revocation delay is measured against its two bounds while a burst of people signs in: a person the provider removes is closed within the event bound (a 1 s poll, the feed write, and a 1 s re-check), and again after the provider forgot its events and the leader rebuilt from the member list; a session nobody refreshes ends at its token's expiry; a session kept fresh outlives its first token",
  after: 360,
}

/** Token lifetime here: short, so the token path is measured in seconds. */
const TTL = 8
/** Poll (1 s) + feed write + re-check (1 s), with room for a loaded runner. */
const EVENT_BOUND_MS = 4_000
/** The re-check (1 s) after the token's expiry, with the same room. */
const TOKEN_BOUND_MS = 2_500
const BURST = 12
/** Why a session closed: the provider removed the person, or the token ended. */
const REVOKED = "authorization_lost"
const EXPIRED = "credential_expired"

/**
 * The revocation delay (`docs/state/services/auth/auth-hosted-sign-in.md`):
 * event path = poll interval + feed read and write + one re-check; token
 * path = the token's lifetime. Both measured here, under load.
 */
export default async function revocationDelayStep(run, step, failures) {
  const hosted = await startHostedGateway(run, {
    instance: `revocation-${step.index ?? 0}`,
    ttl: TTL,
  })
  const { idp } = hosted
  const measured = {}
  try {
    const people = ["removed", "resynced", "expiring", "kept"].map(
      (each) => `user_${each}`,
    )
    const burst = Array.from({ length: BURST }, (_, at) => `user_burst_${at}`)
    for (const user of [...people, ...burst]) idp.member(user)
    if (!(await hosted.applied()))
      failures.push("the hosted gateway's leader did not read the provider's directory")
    const [removed, expiring, kept] = await Promise.all(
      ["user_removed", "user_expiring", "user_kept"].map((user) => hosted.signIn(user)),
    )

    // A session kept fresh: refreshed at the provider, then session.refresh.
    const stopFresh = kept.signIn.keepFresh(kept.client.auth)

    // Event path, while a burst of people signs in.
    const signingIn = Promise.all(burst.map((user) => hosted.signIn(user)))
    const removedAt = Date.now()
    idp.remove("user_removed")
    const burstSessions = await signingIn.catch((error) => {
      failures.push(`a burst of hosted sign-ins failed: ${error.message}`)
      return []
    })
    if (!(await hosted.closed(removed, EVENT_BOUND_MS * 3)))
      failures.push("a person the provider removed kept their session")
    else if (removed.closedBy !== REVOKED)
      failures.push(
        `a removed person's session closed as ${removed.closedBy}, not ${REVOKED}`,
      )
    measured.eventPathMs = (removed.closedAt ?? Date.now()) - removedAt
    if (measured.eventPathMs > EVENT_BOUND_MS)
      failures.push(
        `a removal took ${measured.eventPathMs} ms to close the session (bound ${EVENT_BOUND_MS} ms)`,
      )
    const stillOpen = burstSessions.filter((each) => each.closedAt === undefined)
    if (stillOpen.length !== burstSessions.length)
      failures.push("a removal closed sessions of people who were not removed")

    // Resync path: the provider forgot its events, so the leader's cursor
    // is refused and it rebuilds from the member list. Signed in just now,
    // so its token outlives the bound: only the removal can close it.
    const resynced = await hosted.signIn("user_resynced")
    idp.expireEvents()
    const resyncAt = Date.now()
    idp.remove("user_resynced")
    if (!(await hosted.closed(resynced, EVENT_BOUND_MS + 1_000)))
      failures.push("a person removed while the leader resynced kept their session")
    else if (resynced.closedBy !== REVOKED)
      failures.push(
        `a resync removal closed the session as ${resynced.closedBy}, not ${REVOKED}`,
      )
    measured.resyncPathMs = (resynced.closedAt ?? Date.now()) - resyncAt
    if (idp.asked.refused < 1 || idp.asked.memberships < 2)
      failures.push(
        `the leader did not rebuild from the member list after its cursor was refused: ${JSON.stringify(idp.asked)}`,
      )
    if (measured.resyncPathMs > EVENT_BOUND_MS + 1_000)
      failures.push(
        `a removal during a resync took ${measured.resyncPathMs} ms (bound ${EVENT_BOUND_MS + 1_000} ms)`,
      )

    // Token path: nobody refreshes, so the session ends with the token.
    const expiresAt = (await expiring.signIn.tokens()).expiresAt * 1000
    if (
      !(await hosted.closed(
        expiring,
        Math.max(0, expiresAt - Date.now()) + TOKEN_BOUND_MS * 3,
      ))
    )
      failures.push("a session nobody refreshed outlived its token")
    else if (expiring.closedBy !== EXPIRED)
      failures.push(
        `an unrefreshed session closed as ${expiring.closedBy}, not ${EXPIRED}`,
      )
    measured.tokenPathMs = (expiring.closedAt ?? Date.now()) - expiresAt
    if (measured.tokenPathMs > TOKEN_BOUND_MS || measured.tokenPathMs < -1_000)
      failures.push(
        `an unrefreshed session ended ${measured.tokenPathMs} ms after its token's expiry (bound ${TOKEN_BOUND_MS} ms)`,
      )

    // The session kept fresh is open past its first token's life.
    const firstEnd = expiresAt
    await sleep(Math.max(0, firstEnd + TOKEN_BOUND_MS - Date.now()))
    if (kept.closedAt !== undefined)
      failures.push(
        `a session kept fresh closed (${kept.closedBy}) at its first token's expiry`,
      )
    stopFresh()
    log(
      `revocation delay: event ${measured.eventPathMs} ms, resync ${measured.resyncPathMs} ms, token ${measured.tokenPathMs} ms after expiry`,
    )
    if (run.evidence)
      writeFileSync(
        join(run.evidence, `revocation-delay-r${step.index ?? 0}.json`),
        JSON.stringify(
          { ttlSeconds: TTL, burst: BURST, ...measured, asked: idp.asked },
          null,
          2,
        ),
      )
  } finally {
    await hosted.close()
  }
}
