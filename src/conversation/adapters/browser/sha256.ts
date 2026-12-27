export async function sha256Digest(bytes: Blob): Promise<string> {
  const hash = new Uint8Array(
    await crypto.subtle.digest("SHA-256", await bytes.arrayBuffer()),
  )
  return `sha256:${Array.from(hash, (byte) => byte.toString(16).padStart(2, "0")).join("")}`
}
