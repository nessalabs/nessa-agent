import { localPageBounds, LocalPageMethod } from "@nessa/client/internal"
import { expect, it } from "vitest"
import type { RequestText } from "./request"
import { sendable, toSend } from "./to-send"

const text = (over: Partial<RequestText>): RequestText => ({
  method: "GET",
  address: "http://localhost:3000/",
  headers: "",
  body: "",
  ...over,
})
const hinders = (over: Partial<RequestText>) => {
  const checked = toSend(text(over), localPageBounds)
  return "not" in checked ? checked.not : "ready"
}
const ready = (over: Partial<RequestText>) => {
  const checked = toSend(text(over), localPageBounds)
  if ("not" in checked) throw new Error(checked.not.why)
  return checked.ready
}

it("[APITEST-005|test|sent-as-shown] sends the port, path, method, headers and body that are written", () => {
  const sent = ready({
    method: "post",
    address: "http://localhost:3000/%2e%2e/a b/../ü?q=<x>&r={1}#part",
    headers: "Content-Type: application/json\n\nX-Two: a:b\nX-Two:\n",
    body: "{ }",
  })
  expect(sent).toMatchObject({
    method: "POST",
    port: 3000,
    path: "/%2e%2e/a%20b/../%C3%BC?q=%3Cx%3E&r=%7B1%7D",
    headers: [
      { name: "Content-Type", value: "application/json" },
      { name: "X-Two", value: "a:b" },
      { name: "X-Two", value: "" },
    ],
  })
  expect(new TextDecoder().decode(sent.body)).toBe("{ }")
  expect(ready({ body: "Hi {{ name }}" }).bracesInBody).toBe("name")
})

it("[APITEST-005|test|spellings-of-this-computer] takes the ways to write this computer", () => {
  for (const [address, port, path] of [
    ["localhost:5173/x", 5173, "/x"],
    [" HTTP://LocalHost ", 80, "/"],
    ["http://127.0.0.1:8000?q=1", 8000, "/?q=1"],
    ["http://[::1]:8000/", 8000, "/"],
  ] as const)
    expect(ready({ address }), address).toMatchObject({ port, path })
})

it("[APITEST-005|test|elsewhere] sends nothing to another computer", () => {
  for (const address of [
    "http://example.com/",
    "http://localhost.example.com/",
    "http://0.0.0.0:3000/",
    "http://192.168.0.2/",
    "http://[::2]/",
    "https://example.com/",
  ])
    expect(hinders({ address }), address).toEqual({ why: "elsewhere" })
})

it("[APITEST-005|test|https] says that it can't speak HTTPS", () => {
  expect(hinders({ address: "https://localhost:3000/" })).toEqual({ why: "https" })
})

it("[APITEST-005|test|left-to-fill-in] names what has no value yet", () => {
  expect(hinders({ address: "{{ host }}/x" })).toEqual({
    why: "to_fill_in",
    name: "host",
  })
  expect(hinders({ headers: "Authorization: Bearer {{$dotenv KEY}}" })).toEqual({
    why: "to_fill_in",
    name: "$dotenv KEY",
  })
})

it("[APITEST-005|test|broken-header] says which header is no header", () => {
  for (const line of ["no colon", ": x", "a b: c", "X-Price: 5 €"])
    expect(hinders({ headers: `Accept: */*\n${line}` }), line).toEqual({
      why: "bad_header",
      line,
    })
})

it("[APITEST-005|test|disguised-target] sends nothing that reads as something else", () => {
  expect(hinders({ address: "http://localhost:3000@example.com/" })).toEqual({
    why: "user_in_address",
  })
  for (const letter of ["\u202e", "\u200b", "\u0000", "\u2028", "\ue000"]) {
    expect(hinders({ address: `http://localhost/${letter}x` })).toEqual({
      why: "hidden_letter",
      in: "address",
    })
    expect(hinders({ headers: `X: a${letter}b` })).toEqual({
      why: "hidden_letter",
      in: "headers",
    })
  }
  for (const address of [
    "http:///x",
    "http://local host/",
    "http://localhost\\.x/",
    "ftp://localhost/",
    "http://localhost:0/",
    "http://localhost:99999/",
  ])
    expect(hinders({ address }), address).toEqual({ why: "bad_address" })
  expect(hinders({ method: "TRACE" })).toEqual({ why: "bad_method", method: "TRACE" })
})

it("[APITEST-005|test|body-in-a-file] sends no body it does not have, and one that was typed instead", () => {
  const body = { method: "POST", bodyFile: "./order.json" }
  expect(hinders(body)).toEqual({ why: "body_in_a_file", file: "./order.json" })
  expect(hinders({ ...body, body: "{}" })).toBe("ready")
})

it("[APITEST-005|test|too-large] keeps the limits of the contract", () => {
  expect(localPageBounds.bodyBytes).toBe(32 * 1024)
  expect(hinders({ body: "x".repeat(localPageBounds.bodyBytes) })).toBe("ready")
  expect(hinders({ body: "ü".repeat(20_000) })).toEqual({ why: "large_body" })
  const several = {
    address: `localhost/${"x".repeat(8_000)}`,
    headers: `a: ${"b".repeat(16_000)}`,
    body: "x".repeat(localPageBounds.bodyBytes),
  }
  expect(hinders(several)).toEqual({ why: "large_whole" })
  expect(hinders({ ...several, headers: "" })).toBe("ready")
  const long = `http://localhost/${"x".repeat(localPageBounds.pathCharacters)}`
  expect(hinders({ address: long })).toEqual({ why: "long_address" })
  expect(hinders({ headers: "a: b\n".repeat(localPageBounds.headers + 1) })).toEqual({
    why: "many_headers",
  })
  expect(hinders({ address: " " })).toEqual({ why: "no_address" })
})

it("[APITEST-005|test|sent-as-shown] knows every method that the contract sends", () => {
  expect(sendable).toEqual(Object.values(LocalPageMethod))
})
