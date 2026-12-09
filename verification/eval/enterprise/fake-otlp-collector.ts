import { createHash } from "node:crypto"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"

export type ExportedSpan = {
  readonly traceId: string
  readonly spanId: string
  readonly parentSpanId: string
  readonly name: string
}

export type FakeOtlpCollector = {
  readonly endpoint: string
  exports(): number
  spans(): readonly ExportedSpan[]
  holds(...texts: readonly string[]): boolean
  anyHolds(text: string): boolean
  close(): Promise<void>
}

export function otelIds(
  trace: string,
  span: string,
): { readonly traceId: string; readonly spanId: string } {
  const digest = (...parts: readonly string[]) => {
    const hash = createHash("sha256")
    for (const part of parts) hash.update(part).update(Buffer.from([0]))
    return hash.digest()
  }
  return {
    traceId: digest(trace).subarray(0, 16).toString("hex"),
    spanId: digest(trace, span).subarray(0, 8).toString("hex"),
  }
}

function* protobufFields(bytes: Buffer): Generator<[number, Buffer]> {
  let at = 0
  const readVarint = () => {
    let value = 0
    let shift = 0
    for (;;) {
      if (at >= bytes.length) throw new Error("truncated protobuf")
      const byte = bytes[at++]!
      value += (byte & 0x7f) * 2 ** shift
      if (byte < 0x80) return value
      shift += 7
    }
  }
  while (at < bytes.length) {
    const key = readVarint()
    const field = Math.floor(key / 8)
    switch (key & 7) {
      case 0:
        readVarint()
        break
      case 1:
        at += 8
        break
      case 2: {
        const length = readVarint()
        if (at + length > bytes.length) throw new Error("truncated protobuf")
        yield [field, bytes.subarray(at, at + length)]
        at += length
        break
      }
      case 5:
        at += 4
        break
      default:
        throw new Error(`unexpected protobuf wire type in field ${field}`)
    }
  }
}

function spansOf(body: Buffer): readonly ExportedSpan[] {
  const spans: ExportedSpan[] = []
  for (const [resource, resourceSpans] of protobufFields(body)) {
    if (resource !== 1) continue
    for (const [scope, scopeSpans] of protobufFields(resourceSpans)) {
      if (scope !== 2) continue
      for (const [n, span] of protobufFields(scopeSpans)) {
        if (n !== 2) continue
        let traceId = ""
        let spanId = ""
        let parentSpanId = ""
        let name = ""
        for (const [field, value] of protobufFields(span)) {
          if (field === 1) traceId = value.toString("hex")
          else if (field === 2) spanId = value.toString("hex")
          else if (field === 4) parentSpanId = value.toString("hex")
          else if (field === 5) name = value.toString("utf8")
        }
        spans.push({ traceId, spanId, parentSpanId, name })
      }
    }
  }
  return spans
}

export async function startFakeOtlpCollector(): Promise<FakeOtlpCollector> {
  const bodies: Buffer[] = []
  const server: Server = createServer((request, response) => {
    const chunks: Buffer[] = []
    request.on("data", (chunk: Buffer) => chunks.push(chunk))
    request.on("end", () => {
      if (request.method === "POST" && request.url === "/v1/traces") {
        bodies.push(Buffer.concat(chunks))
      }
      response.writeHead(request.method === "POST" ? 200 : 404, {
        "content-type": "application/x-protobuf",
        "content-length": "0",
      })
      response.end()
    })
  })
  await new Promise<void>((resolve, reject) => {
    const onError = (error: Error) => reject(error)
    server.once("error", onError)
    server.listen(0, "127.0.0.1", () => {
      server.off("error", onError)
      resolve()
    })
  })
  const address = server.address() as AddressInfo
  return {
    endpoint: `http://127.0.0.1:${address.port}/v1/traces`,
    exports: () => bodies.length,
    spans: () => bodies.flatMap(spansOf),
    holds: (...texts) =>
      bodies.some((body) => texts.every((text) => body.includes(Buffer.from(text)))),
    anyHolds: (text) => bodies.some((body) => body.includes(Buffer.from(text))),
    close: () =>
      new Promise<void>((resolve, reject) => {
        server.closeAllConnections()
        server.close((error) => (error ? reject(error) : resolve()))
      }),
  }
}
