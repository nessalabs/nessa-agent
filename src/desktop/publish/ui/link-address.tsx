import "./link-address.css"

export function linkText(url: string): string {
  return url.replace(/^https:\/\//, "")
}

export function LinkAddress({ url }: { url: string }) {
  return <span className="publish-link-address">{linkText(url)}</span>
}
