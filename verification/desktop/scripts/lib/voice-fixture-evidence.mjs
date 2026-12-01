import { readFileSync, readdirSync } from "node:fs"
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
  try {
    return readdirSync(audit).map((name) => join(audit, name))
  } catch (error) {
    if (error?.code === "ENOENT") return []
    throw error
  }
}

export async function withVoiceFixtureEvidence(
  action,
  { failures, key, readLog, readAudit },
) {
  try {
    return await action()
  } finally {
    for (const [source, list, leak] of [
      ["gateway log", readLog, "the gateway logged the voice key"],
      ["voice audit", readAudit, "a voice audit record holds the key"],
    ]) {
      let leaked = false
      let unreadable = false
      try {
        for (const read of list()) {
          try {
            if (read().includes(key)) leaked = true
          } catch {
            unreadable = true
          }
        }
      } catch {
        unreadable = true
      }
      if (unreadable)
        failures.push(`could not inspect the ${source} for the fake voice key`)
      if (leaked) failures.push(leak)
    }
  }
}

export function voiceFixtureEvidence(stack, instance, failures, action) {
  return withVoiceFixtureEvidence(action, {
    failures,
    key: stack.realtime.key,
    readLog: () => [() => stack.gateway.log()],
    readAudit: () =>
      voiceAuditFiles(stack.gateway.directory, instance).map(
        (file) => () => readFileSync(file, "utf8"),
      ),
  })
}
