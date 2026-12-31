import type { RequestsSource } from "../application/ports"
import type { Answer, Listed, RequestText } from "../model/request"
import type { Ready } from "../model/to-send"

export interface SampleRequest {
  readonly listed: Listed
  readonly text: RequestText
}

const sample = (
  file: string,
  name: string | undefined,
  method: string,
  address: string,
  { headers = "", body = "" }: { headers?: string; body?: string } = {},
): SampleRequest => ({
  listed: {
    id: `${file} ${name ?? `${method} ${address}`}`,
    file,
    ...(name === undefined ? {} : { name }),
    method,
    address,
    mark: "1",
  },
  text: { method, address, headers, body },
})

const json = "Content-Type: application/json"
const at = "http://localhost:3000"

export const sampleRequestList: readonly SampleRequest[] = [
  sample("http/orders.http", "Newest orders", "GET", `${at}/api/orders?limit=3`, {
    headers: "Accept: application/json",
  }),
  sample("http/orders.http", "Place an order", "POST", `${at}/api/orders`, {
    headers: json,
    body: '{\n  "product_id": 2,\n  "quantity": 1\n}',
  }),
  sample("http/orders.http", "Change the address", "PATCH", `${at}/api/orders/1001`, {
    headers: json,
    body: '{ "city": "Oslo" }',
  }),
  sample("http/orders.http", undefined, "DELETE", `${at}/api/orders/1001`),
  sample("http/products.http", undefined, "GET", `${at}/api/products/2`),
  sample("http/products.http", "Replace a product", "PUT", `${at}/api/products/2`, {
    headers: `${json}\nAuthorization: Bearer {{token}}`,
    body: '{ "name": "Enamel mug", "price_cents": 1400 }',
  }),
  sample("http/products.http", "Live prices", "GET", "https://shop.example.com/prices"),
]

const orders = {
  items: [1003, 1002, 1001].map((id, at) => ({
    id,
    status: at === 0 ? "placed" : "shipped",
    total_cents: 7560 - at * 1530,
    gift: at === 1,
  })),
  total: 38,
}

export function sampleAnswer(
  status: number,
  body: string,
  change: Partial<Answer> = {},
): Answer {
  const bytes = new TextEncoder().encode(body)
  return {
    status,
    headers: [
      { name: "content-type", value: "application/json; charset=utf-8" },
      { name: "cache-control", value: "no-store" },
      { name: "date", value: "Wed, 30 Dec 2026 23:04:11 GMT" },
    ],
    body: bytes,
    size: bytes.length,
    isCut: false,
    milliseconds: 23,
    leftOut: [],
    ...change,
  }
}

function answerOf({ method, path }: Ready): Answer {
  if (method === "POST") return sampleAnswer(201, '{"id":1004,"status":"placed"}')
  if (method === "PATCH")
    return sampleAnswer(422, '{"error":"already_shipped","order":1001}')
  if (method === "DELETE") return sampleAnswer(204, "", { milliseconds: 18 })
  if (path.startsWith("/api/orders")) return sampleAnswer(200, JSON.stringify(orders))
  return sampleAnswer(500, '{"error":"TypeError","at":"src/routes/products.ts:18"}', {
    milliseconds: 1420,
  })
}

export function sampleRequests(
  requests: readonly SampleRequest[] = sampleRequestList,
): RequestsSource {
  return {
    find: async () => ({
      ok: true,
      value: { requests: requests.map(({ listed }) => listed), hasMore: false },
    }),
    read: async (_chat, id) => {
      const one = requests.find(({ listed }) => listed.id === id)
      return one
        ? { ok: true, value: { text: one.text, mark: one.listed.mark } }
        : { ok: false, why: "gone" }
    },
    send: async (_chat, _project, request) => ({ ok: true, value: answerOf(request) }),
  }
}
