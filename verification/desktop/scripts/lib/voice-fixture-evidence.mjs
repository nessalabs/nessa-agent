import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"

export function voiceAuditFiles(directory, instance) {
  const audit = join(
    directory,
    "ci",
    "instances",
    instance,
    "conversations",
    "audit",
    "voice",
  )
  return existsSync(audit) ? readdirSync(audit).map((name) => join(audit, name)) : []
}

export async function withVoiceFixtureEvidence(
  action,
  { failures, key, readLog, readAudit },
) {
  try {
    return await action()
  } finally {
    for (const [source, read, leak] of [
      ["gateway log", readLog, "the gateway logged the voice key"],
      ["voice audit", readAudit, "a voice audit record holds the key"],
    ]) {
      try {
        if (read().some((text) => text.includes(key))) failures.push(leak)
      } catch {
        failures.push(`could not inspect the ${source} for the fake voice key`)
      }
    }
  }
}

export function voiceFixtureEvidence(stack, instance, failures, action) {
  return withVoiceFixtureEvidence(action, {
    failures,
    key: stack.realtime.key,
    readLog: () => [stack.gateway.log()],
    readAudit: () =>
      voiceAuditFiles(stack.gateway.directory, instance).map((file) =>
        readFileSync(file, "utf8"),
      ),
  })
}
