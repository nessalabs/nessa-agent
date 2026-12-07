import { randomUUID } from "node:crypto"
import { openSync, closeSync, readSync, fstatSync } from "node:fs"
import { StringDecoder } from "node:string_decoder"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { armPaint, clockOffset } from "./chat-paint.mjs"
import { waitFor } from "./gateway-stack.mjs"
import { css } from "./selectors.mjs"

export const reconnectDeadlineMs = 120_000

const parts = ["first", "middle", "last"]
export function scriptedStreams(count) {
  const prompts = Array.from({ length: count }, () => ({
    text: "chat1896-" + randomUUID(),
    markers: Object.fromEntries(parts.map((part) => [part, part + "-" + randomUUID()])),
  }))
  const turns = prompts.map(({ text, markers }) => ({
    when: text,
    steps: parts
      .flatMap((part, i) => [
        ...(i ? [{ do: "pause", ms: 250 }] : []),
        { do: "text", chunks: [" ", markers[part]], ...(i ? { continues: true } : {}) },
      ])
      .concat({ do: "end" }),
  }))
  turns.push({ steps: [{ do: "text", chunks: ["Ready."] }, { do: "end" }] })
  return { prompts, scenario: { turns } }
}

export async function observeStream(viewer, directory, markers) {
  for (const [slot, marker] of Object.entries(markers))
    await viewer.evaluate(armPaint, {
      slot,
      marker,
      selector: css.message + '[data-role="agent"]',
    })
  const fd = openSync(join(directory, "acp.jsonl"), "r")
  let position = fstatSync(fd).size
  let previous = performance.now()
  let pending = ""
  let partialSince
  const decoder = new StringDecoder("utf8")
  const received = {}
  const buffer = Buffer.alloc(8192)
  function poll() {
    const start = performance.now()
    const size = fstatSync(fd).size
    while (position < size) {
      const count = readSync(
        fd,
        buffer,
        0,
        Math.min(buffer.length, size - position),
        position,
      )
      if (!count) break
      position += count
      const lines = (pending + decoder.write(buffer.subarray(0, count))).split("\n")
      pending = lines.pop()
      for (const line of lines) {
        const entry = JSON.parse(line)
        const update = entry.frame?.params?.update
        const text = update?.content?.text
        if (
          entry.direction === "from-agent" &&
          update?.sessionUpdate === "agent_message_chunk"
        ) {
          for (const [part, marker] of Object.entries(markers))
            if (text === marker && !received[part])
              received[part] = {
                earliest: partialSince ?? previous,
                latest: performance.now(),
              }
        }
        partialSince = undefined
      }
      if (pending && partialSince === undefined) partialSince = previous
    }
    previous = start
  }
  let pollingError
  const timer = setInterval(() => {
    try {
      poll()
    } catch (error) {
      pollingError = error
      clearInterval(timer)
    }
  }, 10)
  return {
    async result(action, clock, db, userPosition) {
      const applied = {}
      let painted = {}
      do {
        if (pollingError) throw pollingError
        poll()
        painted = await viewer.evaluate(
          (parts) =>
            Object.fromEntries(
              parts.map((p) => [p, window.__chatPaintSlots[p]?.paint ?? null]),
            ),
          parts,
        )
        if (db && userPosition) {
          for (const part of parts) {
            if (applied[part] || !received[part]) continue
            const hit = db.read(markers[part], userPosition)
            if (hit) applied[part] = { ...hit, observedMs: performance.now() - action }
          }
        }
        if (parts.every((p) => received[p] && painted[p] !== null && (!db || applied[p])))
          break
        await sleep(12)
      } while (performance.now() - action < 5000)
      const chunks = parts.map((part) => {
        const emit = received[part]
        const elapsed =
          painted[part] === null ? null : painted[part] + clock.offsetMs - action
        return {
          part,
          marker: markers[part],
          ...(db ? { applied: applied[part] ?? null } : {}),
          emitEarliestMs: emit ? emit.earliest - action : null,
          emitLatestMs: emit ? emit.latest - action : null,
          peerPaintMs: elapsed,
          withinDeadline: elapsed !== null && elapsed <= 5000,
        }
      })
      return {
        scriptedGapMs: 250,
        chunks,
        interPaintGapMs: chunks
          .slice(1)
          .map((c, i) =>
            c.peerPaintMs === null || chunks[i].peerPaintMs === null
              ? null
              : c.peerPaintMs - chunks[i].peerPaintMs,
          ),
      }
    },
    close() {
      clearInterval(timer)
      closeSync(fd)
    },
  }
}

export async function measureReconnect({ link, stack, viewer, id, db }) {
  const markers = Array.from({ length: 3 }, () => "burst-" + randomUUID())
  const last = markers.at(-1)
  const clock = await clockOffset(viewer)
  await viewer.evaluate(armPaint, {
    marker: last,
    selector: css.message + '[data-role="user"]',
    slot: "reconnect",
  })
  link.setOnline(false)
  let reopened
  const before = link.bytes()
  try {
    for (const marker of markers)
      await stack.client.conversation.submit(
        stack.client.conversation.prepare(id, marker),
      )
    const committed = await waitFor(async () => {
      const { messages } = await stack.client.conversation.read(id)
      return markers.every((marker) => messages.some((m) => m.userText === marker))
    }, 10000)
    if (!committed) throw new Error("The origin did not commit the entire offline burst")
    if (await viewer.evaluate(() => window.__chatPaintSlots.reconnect.paint !== null))
      throw new Error(
        "The last burst marker reached the viewer while the measured link was offline",
      )
  } finally {
    reopened = performance.now()
    link.setOnline(true)
  }
  const observed = new Map()
  let paint
  let present
  do {
    for (const marker of markers) {
      if (!db || observed.has(marker)) continue
      const hit = db.read(marker)
      if (!hit) break
      observed.set(marker, { marker, ...hit, ms: performance.now() - reopened })
    }
    const messages = await viewer
      .locator(css.message + '[data-role="user"]')
      .allTextContents()
    present = markers.every(
      (marker) => messages.filter((m) => m.includes(marker)).length === 1,
    )
    paint = await viewer.evaluate(() => window.__chatPaintSlots.reconnect.paint)
    if (present && paint !== null && (!db || observed.size === markers.length)) break
    await sleep(25)
  } while (performance.now() - reopened < reconnectDeadlineMs)
  const after = link.bytes()
  return {
    markers,
    originCommitted: markers.length,
    restoredNodeMs: reopened,
    allPresentOnce: present,
    lastPaintAfterReconnectMs: paint === null ? null : paint + clock.offsetMs - reopened,
    clockUncertaintyMs: clock.uncertaintyMs,
    applied: [...observed.values()],
    transferredBytes: {
      toOrigin: after.toOrigin - before.toOrigin,
      fromOrigin: after.fromOrigin - before.fromOrigin,
    },
  }
}
