import { Buffer } from "node:buffer"

import { AlreadyExistsError, NotFoundError } from "modal"
import type { ModalClient, Sandbox } from "modal"

import type { Ask, MachineAnswer, RunAsk, StartAsk } from "./ask"

export type Modal = Pick<ModalClient, "apps" | "images" | "sandboxes">

const appName = "nessa"
const atOnce = 8

async function each<T, R>(items: T[], work: (item: T) => Promise<R>): Promise<R[]> {
  const done: R[] = []
  for (let at = 0; at < items.length; at += atOnce)
    done.push(...(await Promise.all(items.slice(at, at + atOnce).map(work))))
  return done
}

async function machine(sandbox: Sandbox): Promise<MachineAnswer> {
  const [tags, status] = await Promise.all([sandbox.getTags(), sandbox.status()])
  const tag = (name: string) => tags[`nessa-${name}`] ?? ""
  return {
    id: sandbox.sandboxId,
    state: status.state,
    group: tag("group"),
    index: tag("index"),
    shape: tag("shape"),
    region: tag("region") || null,
    ask: tag("ask"),
    until: tag("until"),
  }
}

async function list(modal: Modal, group: string | null) {
  const app = await modal.apps.fromName(appName, { createIfMissing: true })
  const tags: Record<string, string> = group === null ? {} : { "nessa-group": group }
  const sandboxes: Sandbox[] = []
  for await (const sandbox of modal.sandboxes.list({ appId: app.appId, tags }))
    sandboxes.push(sandbox)
  return each(sandboxes, machine)
}

async function start(modal: Modal, ask: StartAsk) {
  const app = await modal.apps.fromName(appName, { createIfMissing: true })
  const tags: Record<string, string> = {
    "nessa-group": ask.group,
    "nessa-index": String(ask.index),
    "nessa-shape": ask.shape,
    "nessa-ask": ask.ask,
    "nessa-until": String(ask.until),
  }
  if (ask.region !== null) tags["nessa-region"] = ask.region
  try {
    const sandbox = await modal.sandboxes.create(
      app,
      modal.images.fromRegistry(ask.image),
      {
        name: ask.name,
        tags,
        timeoutMs: ask.timeMs,
        i6pn: ask.privateNetwork,
        ...(ask.gpu === null ? {} : { gpu: ask.gpu }),
        ...(ask.region === null ? {} : { regions: [ask.region] }),
      },
    )
    return {
      id: sandbox.sandboxId,
      state: "created",
      group: ask.group,
      index: String(ask.index),
      shape: ask.shape,
      region: ask.region,
      ask: ask.ask,
      until: String(ask.until),
    }
  } catch (error) {
    if (!(error instanceof AlreadyExistsError)) throw error
    return machine(await modal.sandboxes.fromName(appName, ask.name))
  }
}

async function stop(modal: Modal, ids: string[]) {
  const failures = await each(ids, async (id) => {
    try {
      await (await modal.sandboxes.fromId(id)).terminate()
      return []
    } catch (error) {
      return error instanceof NotFoundError ? [] : [error]
    }
  })
  for (const failure of failures.flat()) throw failure
  return null
}

async function kept(stream: ReadableStream<Uint8Array>, most: number) {
  const parts: Uint8Array[] = []
  let room = most
  let cut = false
  const reader = stream.getReader()
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    const part = value.subarray(0, room)
    cut ||= part.length < value.length
    room -= part.length
    if (part.length > 0) parts.push(part)
  }
  return { bytes: Buffer.concat(parts).toString("base64"), cut }
}

async function run(modal: Modal, ask: RunAsk) {
  const sandbox = await modal.sandboxes.fromId(ask.id)
  const command = await sandbox.exec(["sh", "-c", ask.script], {
    mode: "binary",
    timeoutMs: ask.timeMs,
  })
  const input = Buffer.from(ask.input, "base64")
  const given = (async () => {
    if (input.length > 0) await command.stdin.writeBytes(input)
    await command.stdin.close()
  })().catch(() => undefined)
  const [stdout, stderr] = await Promise.all([
    kept(command.stdout, ask.keep),
    kept(command.stderr, ask.keep),
  ])
  const code = await command.wait()
  await given
  return { code, stdout, stderr }
}

export function answer(modal: Modal, ask: Ask): Promise<unknown> {
  switch (ask.op) {
    case "list":
      return list(modal, ask.group)
    case "start":
      return start(modal, ask)
    case "stop":
      return stop(modal, ask.ids)
    case "run":
      return run(modal, ask)
  }
}
