import { readFileSync } from "node:fs"
import { afterEach, describe, expect, it, vi } from "vitest"
import * as host from "../../../host"
import {
  HOSTED_RETURN_CHANNEL,
  HOSTED_RETURN_PORT,
  HOSTED_RETURN_REDIRECT_URI,
  browserHostedReturn,
  nativeHostedReturn,
} from "./hosted-return"

const ORIGIN = "https://team.example.com"
const settle = () => new Promise((done) => setTimeout(done, 20))

afterEach(() => {
  vi.restoreAllMocks()
})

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

describe("the desktop app's loopback sign-in return", () => {
  it("builds the exact redirect URI registered by the deployment stack", async () => {
    vi.spyOn(host, "hostedSignInListen").mockResolvedValue({
      id: 7,
      port: HOSTED_RETURN_PORT,
    })
    const waitSpy = vi
      .spyOn(host, "hostedSignInWait")
      .mockResolvedValue(`${HOSTED_RETURN_REDIRECT_URI}?code=c&state=s`)
    const cancelSpy = vi.spyOn(host, "hostedSignInCancel").mockResolvedValue(undefined)

    const back = await nativeHostedReturn()()
    expect(back.redirectUri).toBe(HOSTED_RETURN_REDIRECT_URI)
    expect(back.probeRedirect).toBe(host.hostedSignInProbeRedirect)
    expect(await back.wait("s")).toBe(`${HOSTED_RETURN_REDIRECT_URI}?code=c&state=s`)
    expect(waitSpy).toHaveBeenCalledWith(7, "s")
    expect(
      await host.hostedSignInProbeRedirect("https://idp.example.com/authorize"),
    ).toBe(null)
    back.cancel()
    expect(cancelSpy).toHaveBeenCalledWith(7)

    const template = JSON.parse(
      readFileSync("deploy/aws/cdk/template/nessa.template.json", "utf8"),
    ) as {
      Resources: Record<
        string,
        { Type?: string; Properties?: { CallbackURLs?: unknown[] } }
      >
    }
    const clients = Object.values(template.Resources).filter(
      (resource) => resource.Type === "AWS::Cognito::UserPoolClient",
    )
    expect(clients).toHaveLength(1)
    const callbacks = clients[0]!.Properties?.CallbackURLs ?? []
    expect(callbacks).toContain(back.redirectUri)
    expect(callbacks).not.toContain("http://127.0.0.1/callback")
  })

  it("translates every host refusal into an Error instead of falling back to cancelled", async () => {
    vi.spyOn(host, "hostedSignInListen").mockRejectedValueOnce("port-in-use")
    await expect(nativeHostedReturn()()).rejects.toThrow(
      `Sign-in needs local port ${HOSTED_RETURN_PORT}, which another app is using. Close it and try again.`,
    )

    vi.spyOn(host, "hostedSignInListen").mockRejectedValueOnce("unavailable")
    await expect(nativeHostedReturn()()).rejects.toThrow(
      "Nessa could not listen for the sign-in return. Try again.",
    )

    vi.spyOn(host, "hostedSignInListen").mockRejectedValueOnce("untrusted-caller")
    await expect(nativeHostedReturn()()).rejects.toThrow(
      "Nessa could not listen for the sign-in return. Try again.",
    )

    vi.spyOn(host, "hostedSignInListen").mockResolvedValue({
      id: 9,
      port: HOSTED_RETURN_PORT,
    })
    vi.spyOn(host, "hostedSignInWait").mockRejectedValueOnce("timed-out")
    const timedOut = await nativeHostedReturn()()
    await expect(timedOut.wait("s")).rejects.toThrow(
      "Sign-in timed out before the browser returned. Try again.",
    )

    vi.spyOn(host, "hostedSignInWait").mockRejectedValueOnce("not-listening")
    const notListening = await nativeHostedReturn()()
    await expect(notListening.wait("s")).rejects.toThrow(
      "Nessa could not listen for the sign-in return. Try again.",
    )

    vi.spyOn(host, "hostedSignInWait").mockRejectedValueOnce("cancelled")
    const hostCancelled = await nativeHostedReturn()()
    await expect(hostCancelled.wait("s")).rejects.toThrow("cancelled")

    vi.spyOn(host, "hostedSignInCancel").mockResolvedValue(undefined)
    const waitSpy = vi.spyOn(host, "hostedSignInWait")
    const cancelledEarly = await nativeHostedReturn()()
    cancelledEarly.cancel()
    await expect(cancelledEarly.wait("s")).rejects.toThrow("cancelled")
    expect(waitSpy).not.toHaveBeenCalled()
  })
})
