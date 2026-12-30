import { expect, it, vi } from "vitest"
import type { DocConnection, DocSessionListener, LiveDocs } from "../application/ports"
import { loadedLiveDocs } from "./loaded-live-docs"

const key = { gatewayId: "here", artifactId: "plan" }
const host = { notSaved: async () => {}, notLive: () => {} }

function loading() {
  let arrive!: (docs: LiveDocs) => void
  let fail!: (cause: unknown) => void
  const load = vi.fn(
    () =>
      new Promise<LiveDocs>((resolve, reject) => {
        arrive = resolve
        fail = reject
      }),
  )
  const connection = {
    change: vi.fn<DocConnection["change"]>(),
    presence: vi.fn<DocConnection["presence"]>(),
    saveVersion: vi.fn<DocConnection["saveVersion"]>(async () => ({ version: 2 })),
    leave: vi.fn<DocConnection["leave"]>(),
  }
  const open = vi.fn(() => connection)
  const session = vi.fn(() => ({ open }))
  const kept = [{ ...key, about: {} }] as unknown as Awaited<ReturnType<LiveDocs["kept"]>>
  const ready: LiveDocs = {
    session,
    keepName: vi.fn(async () => {}),
    kept: async () => kept,
  }
  const docs = loadedLiveDocs(load)
  return {
    arrive: () => arrive(ready),
    connection,
    docs,
    fail: () => fail(new TypeError("Failed to fetch")),
    kept,
    load,
    open,
    session,
  }
}

const listening = () =>
  ({ ended: vi.fn<DocSessionListener["ended"]>() }) as unknown as DocSessionListener & {
    ended: ReturnType<typeof vi.fn>
  }

const settled = () => new Promise((done) => setTimeout(done))

it("[DOCWIRE-011|test|asked-for-at-once] loads as soon as the window is put together, once", async () => {
  const at = loading()
  expect(at.load).toHaveBeenCalledOnce()
  const listed = at.docs.kept()
  at.arrive()
  expect(await listed).toBe(at.kept)
  expect(at.load).toHaveBeenCalledOnce()
})

it("[DOCWIRE-011|test|opened-before-it-loaded] joins a document opened before the code arrived", async () => {
  const at = loading()
  const listener = listening()
  const connection = at.docs.session(key, host).open(listener)
  expect(await connection.saveVersion()).toEqual({ refused: "away" })
  await settled()
  expect(at.open).not.toHaveBeenCalled()
  at.arrive()
  await settled()
  expect(at.session).toHaveBeenCalledWith(key, host)
  expect(at.open).toHaveBeenCalledWith(listener)
  const typed = new Uint8Array([1])
  connection.change(typed)
  connection.presence(null)
  expect(await connection.saveVersion()).toEqual({ version: 2 })
  connection.leave()
  expect(at.connection.change).toHaveBeenCalledWith(typed)
  expect(at.connection.presence).toHaveBeenCalledWith(null)
  expect(at.connection.leave).toHaveBeenCalledOnce()
})

it("[DOCWIRE-011|test|closed-before-it-loaded] never joins a document closed before the code arrived", async () => {
  const at = loading()
  at.docs.session(key, host).open(listening()).leave()
  at.arrive()
  await settled()
  expect(at.open).not.toHaveBeenCalled()
})

it("[DOCWIRE-011|test|did-not-load] says a document can't be opened when the code did not load", async () => {
  const told = vi.spyOn(console, "error").mockImplementation(() => {})
  const at = loading()
  const [listener, closed] = [listening(), listening()]
  at.docs.session(key, host).open(listener)
  at.docs.session(key, host).open(closed).leave()
  at.fail()
  await expect(at.docs.kept()).rejects.toThrow("Failed to fetch")
  await settled()
  expect(listener.ended).toHaveBeenCalledExactlyOnceWith("failed")
  expect(closed.ended).not.toHaveBeenCalled()
  expect(told).toHaveBeenCalledOnce()
  told.mockRestore()
})
