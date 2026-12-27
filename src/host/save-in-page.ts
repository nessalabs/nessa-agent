export const SAVE_URL_LIFETIME_MS = 30_000

export function saveInPage(bytes: Blob, name: string): "saved" {
  const url = URL.createObjectURL(bytes)
  const link = document.createElement("a")
  link.href = url
  link.download = name
  link.rel = "noopener"
  link.style.display = "none"
  document.body.append(link)
  try {
    link.click()
  } finally {
    link.remove()
    setTimeout(() => URL.revokeObjectURL(url), SAVE_URL_LIFETIME_MS)
  }
  return "saved"
}
