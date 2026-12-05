import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { HOSTED_RETURN_CHANNEL, browserHostedReturn } from "./hosted-return"

const ORIGIN = "https://team.example.com"
const settle = () => new Promise((done) => setTimeout(done, 20))

describe("a browser window's sign-in return", () => {
  it("takes only its own sign-in's answer, so another sign-in's never ends it", async () => {
    const port = browserHostedReturn(ORIGIN)
    const cancelled = await port()
    const current = await port()
    const other = await port()
    cancelled.cancel()
    let answered: string | undefined
    void current.wait("state-b").then((back) => (answered = back))
    let otherAnswered: string | undefined
    void other.wait("state-c").then((back) => (otherAnswered = back))
    const page = new BroadcastChannel(HOSTED_RETURN_CHANNEL)
    page.postMessage(`${ORIGIN}/hosted-return.html?code=a&state=state-a`)
    page.postMessage(`https://evil.example.com/hosted-return.html?code=x&state=state-b`)
    await settle()
    expect(answered).toBeUndefined()
    page.postMessage(`${ORIGIN}/hosted-return.html?code=b&state=state-b`)
    await settle()
    expect(answered).toBe(`${ORIGIN}/hosted-return.html?code=b&state=state-b`)
    expect(otherAnswered).toBeUndefined()
    page.postMessage(`${ORIGIN}/hosted-return.html?code=c&state=state-c`)
    await settle()
    expect(otherAnswered).toBe(`${ORIGIN}/hosted-return.html?code=c&state=state-c`)
    page.close()
  })

  it("is a static page that posts on the channel the window listens to", () => {
    const html = readFileSync("public/hosted-return.html", "utf8")
    const script = readFileSync("public/hosted-return.js", "utf8")
    expect(html).toContain('<script src="/hosted-return.js" defer></script>')
    expect(script).toContain(`new BroadcastChannel("${HOSTED_RETURN_CHANNEL}")`)
    expect(script).toContain("postMessage(window.location.href)")
  })
})
