import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { randomUUID } from "node:crypto"
import { once } from "node:events"
import { readFileSync, writeFileSync } from "node:fs"
import { createInterface } from "node:readline"
import { setTimeout } from "node:timers/promises"

const PATIENCE_MS = 30_000

const patience = () => AbortSignal.timeout(PATIENCE_MS)

export async function* linesOf(chunks) {
  const decoder = new TextDecoder()
  let rest = ""
  for await (const chunk of chunks) {
    const parts = (rest + decoder.decode(chunk, { stream: true })).split("\n")
    rest = parts.pop()
    for (const part of parts) yield JSON.parse(part)
  }
  assert.equal(rest, "", "the answer stops in the middle of a line")
}

export const saidIn = (events) =>
  events
    .filter(({ text }) => text !== undefined)
    .map(({ text }) => text)
    .join("")

export function serverAt(address, key) {
  const call = (method, path, body, signal = patience()) =>
    fetch(`${address}/sessions/${path}`, {
      method,
      body,
      headers: { authorization: `Bearer ${key}` },
      signal,
    })
  const told = async (response) => {
    const text = await response.text()
    return { status: response.status, body: text === "" ? null : JSON.parse(text) }
  }
  return {
    send: (session, message, text, signal) =>
      call("PUT", `${session}/messages/${message}`, text, signal),
    reviews: async (session) => told(await call("GET", `${session}/reviews`)),
    answer: async (session, { message, id }, word) =>
      told(
        await call(
          "POST",
          `${session}/messages/${message}/reviews/${encodeURIComponent(id)}`,
          word,
        ),
      ),
    end: async (session) => told(await call("DELETE", `${session}/agent`)),
  }
}

export async function startServer({ program, agent, records, key }) {
  const child = spawn(program, [agent, records, "0"], {
    env: { ...process.env, OUTSIDE_SERVER_KEY: key },
    stdio: ["ignore", "pipe", "inherit"],
  })
  const ended = once(child, "exit")
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]()
  const first = await Promise.race([
    lines.next(),
    once(patience(), "abort").then(() => ({ value: undefined })),
  ])
  const address = /^listening on (http:\/\/127\.0\.0\.1:\d+)$/.exec(first.value)?.[1]
  if (!address) {
    child.kill("SIGKILL")
    throw new Error(`the server did not say where it listens: ${first.value}`)
  }
  return {
    address,
    ...serverAt(address, key),
    async stop() {
      child.kill("SIGTERM")
      const late = patience()
      late.onabort = () => child.kill("SIGKILL")
      const [code, signal] = await ended
      late.onabort = null
      const last = await lines.next()
      assert.deepEqual([code, signal, last.value], [0, null, "stopped"])
    },
    kill: () => child.kill("SIGKILL"),
  }
}

async function whole(response) {
  assert.equal(response.status, 200)
  const events = []
  for await (const event of linesOf(response.body)) events.push(event)
  return events
}

async function untilReview(response) {
  assert.equal(response.status, 200)
  const lines = linesOf(response.body)
  const events = []
  for (;;) {
    const { value, done } = await lines.next()
    assert.ok(!done, "the turn ended without a review")
    events.push(value)
    if (value.review) return { events, review: value.review, lines }
  }
}

async function rest(lines) {
  const events = []
  for await (const event of lines) events.push(event)
  return events
}

const COMPLETED = { ended: "completed" }

async function firstRun(server, key) {
  await strangers(server, key)
  const opened = await whole(await server.send("main", "m1", "Which session"))
  assert.deepEqual(opened.at(-1), COMPLETED)
  assert.ok(!opened.some(({ skipped }) => skipped), "a new message lost its start")
  const [, id] = /^session\/new (\S+)$/.exec(saidIn(opened)) ?? []
  assert.ok(id, `the agent did not begin a session: ${saidIn(opened)}`)

  const allowed = await untilReview(await server.send("main", "m2", "Write it down"))
  assert.equal(allowed.review.wants, "Write hello.txt")
  assert.deepEqual((await server.reviews("main")).body, [allowed.review])
  const elsewhere = { ...allowed.review, message: "m1" }
  assert.equal((await server.answer("main", elsewhere, "allow")).status, 404)
  assert.equal((await server.answer("main", allowed.review, "maybe")).status, 400)
  assert.equal((await server.answer("main", allowed.review, "allow")).status, 204)
  const after = await rest(allowed.lines)
  assert.equal(saidIn(after), "Allowed.")
  assert.deepEqual(after.at(-1), COMPLETED)
  assert.equal((await server.answer("main", allowed.review, "allow")).status, 404)

  const [denied, other] = await Promise.all([
    server.send("main", "m3", "Write it down").then(untilReview),
    server.send("other", "m1", "Which session").then(whole),
  ])
  assert.match(saidIn(other), /^session\/new /)
  assert.equal((await server.answer("main", denied.review, "deny")).status, 204)
  assert.equal(saidIn(await rest(denied.lines)), "Denied.")

  assert.equal((await server.end("other")).status, 204)
  const again = await whole(await server.send("other", "m2", "Which session"))
  assert.equal(saidIn(again), saidIn(other).replace("/new", "/resume"))

  await hungUp(server)

  const conflict = await server.send("main", "m1", "Something else")
  assert.deepEqual(await refusal(conflict), { status: 409, mayHaveHappened: true })
  const cut = await untilReview(await server.send("main", "m4", "Write it down"))
  const passed = await untilReview(await server.send("passed", "m1", "Write it down"))
  return { id, cut, passed }
}

async function hungUp(server) {
  for (const wait of Array(16).keys()) {
    const caller = new AbortController()
    const session = `left-${wait}`
    const left = server.send(session, "m1", "Which session", caller.signal)
    await Promise.race([left, setTimeout(wait % 8)])
    caller.abort()
    await left.then((response) => response.body.cancel()).catch(() => {})
    assert.deepEqual(
      (await whole(await server.send(session, "m2", "Which session"))).at(-1),
      COMPLETED,
    )
    assert.equal((await server.end(session)).status, 204)
  }
}

async function onlyReview(server, session) {
  const late = patience()
  let waiting = []
  while (waiting.length === 0 && !late.aborted) {
    await setTimeout(20)
    waiting = (await server.reviews(session)).body
  }
  assert.equal(waiting.length, 1, "one review waits")
  return waiting[0]
}

async function goesOnAfterALaterOne(server) {
  const later = await whole(await server.send("passed", "m2", "Which session"))
  assert.deepEqual(later.at(-1), COMPLETED)
  const again = await server.send("passed", "m1", "Write it down")
  const review = await onlyReview(server, "passed")
  assert.equal((await server.answer("passed", review, "deny")).status, 204)
  const events = await whole(again)
  assert.match(saidIn(events), /Denied\.$/)
  assert.deepEqual(events.at(-1), COMPLETED)
}

async function goesOn(server, asked) {
  const again = await Promise.all(
    [1, 2].map(() => server.send("main", "m4", "Write it down")),
  )
  const review = await onlyReview(server, "main")
  assert.equal(review.message, "m4")
  assert.notEqual(review.id, asked.id)
  assert.equal((await server.answer("main", asked, "allow")).status, 404)
  assert.equal((await server.answer("main", review, "allow")).status, 204)
  for (const events of await Promise.all(again.map(whole))) {
    assert.equal(saidIn(events).match(/Allowed\./g)?.length, 1)
    assert.deepEqual(events.at(-1), COMPLETED)
  }
  const over = await whole(await server.send("main", "m4", "Write it down"))
  assert.equal(saidIn(over), "", "a message that is over must not run again")
  assert.deepEqual(over.at(-1), COMPLETED)
}

async function secondRun(server, id, asked) {
  const known = await whole(await server.send("main", "m1", "Which session"))
  assert.deepEqual(known.at(-1), COMPLETED)
  assert.equal(saidIn(known), "", "a message sent again must not run again")
  await goesOn(server, asked)
  await goesOnAfterALaterOne(server)
  const resumed = await whole(await server.send("main", "m5", "Which session"))
  assert.equal(saidIn(resumed), `session/resume ${id}`)
  assert.deepEqual(resumed.at(-1), COMPLETED)
}

async function strangers({ address }, key) {
  const review = "main/messages/m1/reviews/permission:1"
  for (const authorization of [undefined, "Bearer wrong", key, `Basic ${key}`])
    for (const [method, path] of [
      ["GET", "main/reviews"],
      ["PUT", "main/messages/m1"],
      ["POST", review],
      ["DELETE", "main/agent"],
    ]) {
      const refused = await fetch(`${address}/sessions/${path}`, {
        method,
        body: method === "GET" ? undefined : "allow",
        headers: authorization ? { authorization } : {},
        signal: patience(),
      })
      assert.equal(refused.status, 401, `${method} with ${authorization}`)
      await refused.body.cancel()
    }
}

async function refusal(response) {
  const { mayHaveHappened } = await response.json()
  return { status: response.status, mayHaveHappened }
}

function agentThat(parts, name, shell) {
  const agent = `${parts.agent}-${name}`
  writeFileSync(agent, `#!/bin/sh\n${shell}\n`, { mode: 0o755 })
  return agent
}

async function brokenAgent(parts) {
  const agent = agentThat(parts, "mended", "exit 3")
  const server = await startServer({ ...parts, agent })
  try {
    const known = await whole(await server.send("main", "m1", "Which session"))
    assert.deepEqual(known.at(-1), COMPLETED)
    const failed = await Promise.all(
      ["a", "b", "c", "d"].map((message) =>
        server.send("main", message, "Which session").then(refusal),
      ),
    )
    for (const answer of failed)
      assert.deepEqual(answer, { status: 503, mayHaveHappened: false })
    agentThat(parts, "mended", `exec '${parts.agent}'`)
    const mended = await whole(await server.send("main", "a", "Which session"))
    assert.match(saidIn(mended), /^session\/resume /)
    await server.stop()
  } finally {
    server.kill()
  }
}

async function endedWhileStarting(parts) {
  const agent = agentThat(parts, "slow", `sleep 0.4; exec '${parts.agent}'`)
  const server = await startServer({ ...parts, agent })
  try {
    const cut = ["a", "b", "c"].map(async (message) => {
      const response = await server.send("slow", message, "Which session")
      await response.text()
    })
    await setTimeout(100)
    const ended = server.end("slow")
    await setTimeout(5)
    const next = await whole(await server.send("slow", "d", "Which session"))
    assert.deepEqual(next.at(-1), COMPLETED)
    assert.equal((await ended).status, 204)
    await Promise.all(cut)
    await server.stop()
  } finally {
    server.kill()
  }
}

async function killedAgent(parts) {
  const pid = `${parts.records}.pid`
  const agent = agentThat(parts, "killed", `echo $$ > '${pid}'; exec '${parts.agent}'`)
  const server = await startServer({ ...parts, agent })
  try {
    const cut = await untilReview(await server.send("killed", "m1", "Write it down"))
    process.kill(Number(readFileSync(pid, "utf8")), "SIGKILL")
    const { error, mayHaveHappened } = (await rest(cut.lines)).at(-1)
    assert.ok(error, "the turn did not say that its agent is gone")
    assert.equal(mayHaveHappened, true)
    const next = await whole(await server.send("killed", "m2", "Which session"))
    assert.deepEqual(next.at(-1), COMPLETED)
    const passed = await server.send("killed", "m1", "Write it down")
    assert.deepEqual(await refusal(passed), { status: 409, mayHaveHappened: true })
    await server.stop()
  } finally {
    server.kill()
  }
}

export async function talkToServer({ program, agent, records }) {
  const parts = { program, agent, records, key: randomUUID() }
  let server = await startServer(parts)
  try {
    const { id, cut, passed } = await firstRun(server, parts.key)
    const [, last] = await Promise.all([
      server.stop(),
      rest(cut.lines),
      rest(passed.lines),
    ])
    assert.deepEqual(last.at(-1), {
      error: "the agent was closed before the turn ended",
      mayHaveHappened: true,
    })
    server = await startServer(parts)
    await secondRun(server, id, cut.review)
    await server.stop()
  } finally {
    server.kill()
  }
  await Promise.all([
    brokenAgent(parts),
    endedWhileStarting({ ...parts, records: `${records}-slow` }),
    killedAgent({ ...parts, records: `${records}-killed` }),
  ])
}
