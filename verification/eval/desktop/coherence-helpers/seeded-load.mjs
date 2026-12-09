export const seededLoadSpec = {
  seed: 590,
  now: 1_700_000_000_000,
  sessions: 10_000,
  longTranscripts: 1,
  messages: 8,
  messageCharacters: 4_000,
}

export function seededSearch(spec) {
  const params = new URLSearchParams()
  params.set("seeded", String(spec.seed))
  params.set("now", String(spec.now))
  params.set("sessions", String(spec.sessions))
  params.set("longTranscripts", String(spec.longTranscripts))
  params.set("messages", String(spec.messages))
  params.set("messageCharacters", String(spec.messageCharacters))
  if (spec.unreadTurns !== undefined) params.set("unreadTurns", String(spec.unreadTurns))
  return `?${params.toString()}`
}

export function withSeeded(url, spec) {
  const next = new URL(url)
  next.searchParams.delete("gateway")
  const params = new URLSearchParams(seededSearch(spec).slice(1))
  for (const [key, value] of params) next.searchParams.set(key, value)
  return next.toString()
}
