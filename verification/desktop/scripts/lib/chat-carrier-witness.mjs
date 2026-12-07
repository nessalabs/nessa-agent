import { stripVTControlCharacters } from "node:util"

function deliveryEvents(gateway, conversation) {
  const events = []
  for (const raw of gateway.log().split("\n")) {
    if (
      !raw.includes(conversation) ||
      !/retained LivePage|Product record request/.test(raw)
    )
      continue
    const line = stripVTControlCharacters(raw).trim()
    let time, fields
    if (line.startsWith("{")) {
      const row = JSON.parse(line)
      time = Date.parse(row.timestamp)
      fields = row.fields
    } else {
      time = Date.parse(line.split(" ")[0])
      fields = Object.fromEntries(
        [
          ...line.matchAll(/\b(conversation|route|method|position|after)="?([^"\s]+)"?/g),
        ].map(([, k, v]) => [k, v]),
      )
    }
    if (!Number.isFinite(time) || fields?.conversation !== conversation) continue
    const message = fields.message ?? line
    if (message.includes("retained LivePage accepted"))
      events.push({ kind: "accept", time, route: fields.route })
    else if (message.includes("retained LivePage arming"))
      events.push({ kind: "arm", time, after: fields.after })
    else if (message.includes("retained LivePage committed"))
      events.push({
        kind: "commit",
        time,
        after: fields.after,
        position: fields.position,
      })
    else if (message.includes("Product record request"))
      events.push({ kind: "product", time, method: fields.method })
  }
  return events
}

export function readCarrierTrace(origin, follower, conversation, transport) {
  const followerEvents = deliveryEvents(follower, conversation)
  const accept = followerEvents.filter(
    (e) => e.kind === "accept" && e.route === transport,
  )
  const arms = followerEvents.filter((e) => e.kind === "arm")
  const commits = followerEvents.filter((e) => e.kind === "commit")
  return {
    accept,
    arms,
    commits,
    product: deliveryEvents(origin, conversation).filter((e) => e.kind === "product"),
  }
}

export function sampleWitness(sample, trace, { restored = false } = {}) {
  const action = performance.timeOrigin + sample.actionNodeMs
  const applied = action + (sample.applied?.observedMs ?? 5000)
  const relative = (entry) => (entry ? entry.time - action : null)
  const arm = trace.arms.findLast((e) => e.time <= action + 1)
  const target = sample.applied?.position && BigInt("0x" + sample.applied.position)
  const commit =
    target &&
    trace.commits.find(
      (e) =>
        e.time >= action - 1 &&
        e.time <= applied + 1 &&
        /^\d+$/.test(e.after) &&
        /^\d+$/.test(e.position) &&
        BigInt(e.after) < target &&
        target <= BigInt(e.position),
    )
  const accept = restored
    ? trace.accept.findLast(
        (e) => e.time >= action - 1 && e.time <= (commit?.time ?? applied) + 1,
      )
    : trace.accept.findLast((e) => e.time <= action + 1)
  return {
    acceptedMs: relative(accept),
    lastArmBeforeSendMs: relative(arm),
    coveringLiveCommitMs: relative(commit),
    coveringPosition: commit ? String(commit.position) : null,
    productRecordRequestsBeforeApply: trace.product
      .filter((e) => e.time >= action - 1 && e.time <= applied + 1)
      .map((e) => e.method),
  }
}

export function verifiedCarrier(witness, carrier) {
  if (!witness) return false
  if (carrier === "live")
    return (
      witness.acceptedMs !== null &&
      witness.coveringLiveCommitMs !== null &&
      witness.productRecordRequestsBeforeApply.length === 0
    )
  return (
    witness.productRecordRequestsBeforeApply.includes("conversation.recordsPage") &&
    witness.coveringLiveCommitMs === null
  )
}

export function reconnectWitnesses(reconnect, trace) {
  return reconnect.applied.map(({ marker, position, ms }) => ({
    marker,
    position,
    ...sampleWitness(
      { actionNodeMs: reconnect.restoredNodeMs, applied: { position, observedMs: ms } },
      trace,
      { restored: true },
    ),
  }))
}

export function streamWitnesses(sample, trace) {
  return sample.stream.chunks.map(({ marker, applied, emitEarliestMs }) => {
    if (!applied || emitEarliestMs === null) return { marker, witness: null }
    return {
      marker,
      witness: sampleWitness(
        {
          actionNodeMs: sample.actionNodeMs + emitEarliestMs,
          applied: {
            position: applied.position,
            observedMs: applied.observedMs - emitEarliestMs,
          },
        },
        trace,
      ),
    }
  })
}
