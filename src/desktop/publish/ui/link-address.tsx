import "./link-address.css"

export function linkText(url: string): string {
  return url.replace(/^https:\/\//, "").replace(/#key=.*$/, "…")
}

export function LinkAddress({ url }: { url: string }) {
  const text = linkText(url)
  const at = text.indexOf("#")
  if (at < 0) return <span className="publish-link-address">{text}</span>
  return (
    <span className="publish-link-address publish-link-private" title={text}>
      <span>{text.slice(0, at)}</span>
      <b>{text.slice(at)}</b>
    </span>
  )
}
