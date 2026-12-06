/**
 * A browser reduced to what the gateway's one-time pages look at: its own
 * cookie jar, the Origin a browser puts on a form POST (another one when
 * `origin` is passed), and redirects left for the caller to follow.
 */
export class FormBrowser {
  cookies = new Map()

  async get(url, { method = "GET", body, origin } = {}) {
    const headers = {}
    if (method === "POST") headers.origin = origin ?? new URL(url).origin
    if (this.cookies.size)
      headers.cookie = [...this.cookies]
        .map(([name, value]) => `${name}=${value}`)
        .join("; ")
    if (body) headers["content-type"] = "application/x-www-form-urlencoded"
    const answer = await fetch(url, { method, body, headers, redirect: "manual" })
    for (const line of answer.headers.getSetCookie?.() ?? []) {
      const [pair, ...attributes] = line.split(";")
      const [name, value] = pair.split("=")
      if (attributes.some((each) => each.trim().toLowerCase() === "max-age=0"))
        this.cookies.delete(name.trim())
      else this.cookies.set(name.trim(), value)
    }
    return {
      status: answer.status,
      location: answer.headers.get("location"),
      text: await answer.text(),
    }
  }
}
