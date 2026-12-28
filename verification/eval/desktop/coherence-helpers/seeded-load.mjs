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
