import { stripVTControlCharacters } from "node:util"

// One conversation is measured per session. Preserve follower log order because an
// arm and the previous commit can share a millisecond in the gateway timestamps.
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
      events.push({ kind: "commit", time, position: fields.position })
    else if (message.includes("Product record request"))
      events.push({ kind: "product", time, method: fields.method })
  }
  return events
}

export function readCarrierTrace(origin, follower, conversation, transport) {
  const accept = [],
    arms = [],
    commits = []
  let arm, route
  for (const event of deliveryEvents(follower, conversation)) {
    if (event.kind === "accept") {
      route = event.route
      arm = undefined
      if (route === transport) accept.push(event)
    } else if (route === transport && event.kind === "arm") {
      arm = event
      arms.push(event)
    } else if (route === transport && event.kind === "commit" && arm) {
      commits.push({ ...event, after: arm.after })
      arm = undefined
    }
  }
  return {
    accept,
    arms,
    commits,
    product: deliveryEvents(origin, conversation).filter((e) => e.kind === "product"),
  }
}

export function sampleWitness(sample, trace) {
  const action = performance.timeOrigin + sample.actionNodeMs
  const applied = action + (sample.applied?.observedMs ?? 5000)
  const relative = (entry) => (entry ? entry.time - action : null)
  const accept = trace.accept.findLast((e) => e.time <= action + 1)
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
