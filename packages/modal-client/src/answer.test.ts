import { Buffer } from "node:buffer"
import { readFileSync } from "node:fs"

import * as sdk from "modal"
import { ModalClient, NotFoundError } from "modal"
import { ClientError } from "nice-grpc"
import { describe, expect, it } from "vitest"

import { answer } from "./answer"
import type { Modal } from "./answer"
import type { Ask, StartAsk } from "./ask"
import { refused } from "./refused"

type Call = [method: string, request: Record<string, unknown>]
const gpuMachine = `sb-${"a".repeat(22)}`

type Held = { sandboxId: string; tags: Record<string, string>; state: number }

function grpcFailure(code: number, details: string) {
  return new ClientError("/modal.client.ModalClient/Any", code, details)
}

function controlPlane(held: Held[] = []) {
  const calls: Call[] = []
  const failures = new Map<string, Error>()
  const tagsOf = (id: unknown) =>
    Object.entries(held.find((one) => one.sandboxId === id)?.tags ?? {}).map(
      ([tagName, tagValue]) => ({ tagName, tagValue }),
    )
  const answers: Record<string, (request: Record<string, unknown>) => unknown> = {
    appGetOrCreate: () => ({ appId: "ap-1" }),
    environmentGetOrCreate: () => ({
      environmentId: "en-1",
      metadata: {
        name: "main",
        settings: { imageBuilderVersion: "2024.10", webhookSuffix: "" },
      },
    }),
    imageGetOrCreate: () => ({ imageId: "im-1", result: { status: 1 } }),
    sandboxCreate: () => ({ sandboxId: gpuMachine }),
    sandboxGetTaskId: () => ({ taskId: "ta-1" }),
    sandboxListPage: () => ({
      sandboxes: held.map((one) => ({ sandbox: { id: one.sandboxId } })),
      nextPageToken: "",
    }),
    sandboxTagsGet: (request) => ({ tags: tagsOf(request["sandboxId"]) }),
    sandboxTagsGetV2: (request) => ({ tags: tagsOf(request["sandboxId"]) }),
    sandboxGetStatus: (request) => ({
      status: {
        state: held.find((one) => one.sandboxId === request["sandboxId"])?.state,
        stateFallbacks: [],
        terminationReasonFallbacks: [],
      },
    }),
    sandboxGetByName: () => ({ sandbox: { sandbox: { id: held[0]?.sandboxId } } }),
  }
  const cpClient = new Proxy(
    {},
    {
      get: (_, method) => (request: Record<string, unknown>) => {
        const name = String(method)
        calls.push([name, request])
        const failure = failures.get(name)
        if (failure) return Promise.reject(failure)
        const made = Object.hasOwn(answers, name) ? answers[name] : undefined
        return made
          ? Promise.resolve(made(request))
          : Promise.reject(new Error(`no answer for ${name}`))
      },
    },
  )
  const modal = new ModalClient({
    tokenId: "ak-1",
    tokenSecret: "as-1",
    cpClient,
  } as unknown as ConstructorParameters<typeof ModalClient>[0])
  return { modal, calls, failures }
}

const agreed = JSON.parse(
  readFileSync("crates/nessa-compute/tests/fixtures/modal-calls.json", "utf8"),
) as {
  asks: { list: Ask; start: StartAsk; stop: Ask; run: Ask }
  answers: { start: unknown; stop: unknown; run: unknown }
  refusals: string[]
}
const ask = agreed.asks.start

const tags = {
  "nessa-group": "sweep",
  "nessa-index": "1",
  "nessa-shape": "H100x2",
  "nessa-ask": "0123456789abcdef",
  "nessa-until": "1600",
  "nessa-region": "us-east-1",
}

const answered = {
  group: "sweep",
  index: "1",
  shape: "H100x2",
  region: "us-east-1",
  ask: "0123456789abcdef",
  until: "1600",
}

describe("Modal's client, asked by the gateway", () => {
  it("[COMPUTE-014|test|start-carries-name-tags-gpu-and-time] starts one named, tagged machine", async () => {
    const { modal, calls } = controlPlane()
    expect(await answer(modal, ask)).toEqual(agreed.answers.start)
    const [, app] = calls.find(([method]) => method === "appGetOrCreate") ?? []
    expect(app).toMatchObject({ appName: "nessa" })
    const [, request] = calls.find(([method]) => method === "sandboxCreate") ?? []
    const definition = request?.["definition"] as Record<string, unknown>
    expect(definition).toMatchObject({
      name: "nessa-sweep-1",
      timeoutSecs: 600,
      i6pnEnabled: true,
      resources: { gpuConfig: { gpuType: "H100", count: 2 } },
      schedulerPlacement: { regions: ["us-east-1"] },
    })
    const sent = request?.["tags"] as { tagName: string; tagValue: string }[]
    expect(Object.fromEntries(sent.map((tag) => [tag.tagName, tag.tagValue]))).toEqual(
      tags,
    )
  })

  it("[COMPUTE-014|test|a-taken-name-answers-its-machine] answers the machine that has the name", async () => {
    const { modal, calls, failures } = controlPlane([
      { sandboxId: gpuMachine, tags, state: 4 },
    ])
    failures.set("sandboxCreate", grpcFailure(6, "taken"))
    expect(await answer(modal, ask)).toMatchObject({ id: gpuMachine, ...answered })
    expect(calls.map(([method]) => method)).not.toContain("sandboxTerminate")
  })

  it("[COMPUTE-014|test|a-listing-reads-the-tags-back] lists with what each machine was started with", async () => {
    const held = Array.from({ length: 11 }, (_, index) => ({
      sandboxId: `sb-${index}`,
      tags: { ...tags, "nessa-index": String(index) },
      state: 4,
    }))
    const { modal, calls } = controlPlane(held)
    const listed = (await answer(modal, agreed.asks.list)) as {
      index: string
    }[]
    expect(listed.map((one) => one.index)).toEqual(held.map((_, index) => String(index)))
    const [, request] = calls.find(([method]) => method === "sandboxListPage") ?? []
    expect(request).toMatchObject({
      appId: "ap-1",
      tags: [{ tagName: "nessa-group", tagValue: "sweep" }],
    })
  })

  it("[COMPUTE-015|test|a-gone-machine-is-stopped] stops the rest when one is gone, and says a failure", async () => {
    const stopped: string[] = []
    const modal = {
      sandboxes: {
        fromId: (id: string) =>
          Promise.resolve({
            terminate: () => {
              if (id === "gone") return Promise.reject(new NotFoundError("gone"))
              if (id === "bad") return Promise.reject(new Error("cut"))
              stopped.push(id)
              return Promise.resolve()
            },
          }),
      },
    } as unknown as Modal
    expect(await answer(modal, { op: "stop", ids: ["gone", "a", "b"] })).toEqual(
      agreed.answers.stop,
    )
    expect(stopped.splice(0)).toEqual(["a", "b"])
    const many = Array.from({ length: 20 }, (_, index) => `m${index}`)
    const stopping = answer(modal, { op: "stop", ids: ["bad", ...many] })
    await expect(stopping).rejects.toThrow("cut")
    expect(stopped).toEqual(many)
  })

  it("[COMPUTE-014|test|a-command-keeps-its-bytes] gives a command its input and cuts long output", async () => {
    const given: Uint8Array[] = []
    let closed = false
    let command: unknown
    const stream = (...parts: number[][]) =>
      new ReadableStream<Uint8Array>({
        start(controller) {
          for (const part of parts) controller.enqueue(Uint8Array.from(part))
          controller.close()
        },
      })
    const modal = {
      sandboxes: {
        fromId: () =>
          Promise.resolve({
            exec: (...args: unknown[]) => {
              command = args
              return Promise.resolve({
                stdin: {
                  writeBytes: (bytes: Uint8Array) => {
                    given.push(bytes)
                    return Promise.resolve()
                  },
                  close: () => {
                    closed = true
                    return Promise.resolve()
                  },
                },
                stdout: stream([0, 255], [1]),
                stderr: stream(),
                wait: () => Promise.resolve(3),
              })
            },
          }),
      },
    } as unknown as Modal
    expect(await answer(modal, agreed.asks.run)).toEqual(agreed.answers.run)
    expect(command).toEqual([["sh", "-c", "true"], { mode: "binary", timeoutMs: 5000 }])
    expect(Buffer.concat(given)).toEqual(Buffer.from([0, 255]))
    expect(closed).toBe(true)
    const kept = async (keep: number) => {
      const ran = await answer(modal, { ...agreed.asks.run, keep } as Ask)
      return (ran as { stdout: unknown }).stdout
    }
    expect(await kept(2)).toEqual({ bytes: "AP8=", cut: true })
    expect(await kept(3)).toEqual({ bytes: "AP8B", cut: false })
  })

  it("[COMPUTE-015|test|modals-errors-have-kinds] names why Modal refused", () => {
    const kinds = [
      new sdk.ResourceExhaustedError("no GPU"),
      new sdk.NotFoundError("gone"),
      new sdk.SandboxTerminatedError("gone"),
      new sdk.InvalidError("bad"),
      grpcFailure(16, "key"),
      grpcFailure(7, "key"),
      grpcFailure(8, "limit"),
      grpcFailure(14, "down"),
      new Error("cut"),
    ].map((error) => refused(error).kind)
    expect(kinds).toEqual([
      "noRoom",
      "notFound",
      "notFound",
      "rejected",
      "keyRefused",
      "keyRefused",
      "quota",
      "lost",
      "lost",
    ])
    expect(new Set(kinds)).toEqual(new Set(agreed.refusals))
  })
})
