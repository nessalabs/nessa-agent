export function gatewayAbsentNotice({ listening, port, stage, sentence }) {
  if (listening) return null
  if (typeof sentence !== "string" || sentence.length === 0)
    throw new Error("gateway absence notice needs its sentence")
  return `${sentence} (127.0.0.1:${port}, stage ${stage})`
}
