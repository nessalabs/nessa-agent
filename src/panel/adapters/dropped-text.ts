export function droppedText(data: Pick<DataTransfer, "getData">): string {
  const plain = data.getData("text/plain")
  const html = data.getData("text/html")
  if (html) {
    const document = new DOMParser().parseFromString(html, "text/html")
    if (document.querySelector("img") && document.body.textContent?.trim())
      return plain || document.body.textContent
  }
  const urls = data
    .getData("text/uri-list")
    .split(/\r?\n/)
    .filter((line) => line.trim() && !line.startsWith("#"))
    .join("\n")
  return urls || plain
}
