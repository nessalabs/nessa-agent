import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"

export const OLD_PLACES = "verification/eval/census/old-places.json"
export const LEGACY_BRIDGE = "verification/eval/legacy"
export const LEGACY_AREAS = ["turns", "enterprise", "issues", "desktop"]
export const PHASES = {
  A1: "turns",
  A2: "enterprise",
  A3: "issues",
  A4: "desktop",
  "last-area": null,
}
export const AREAS = [...LEGACY_AREAS, "core"]

export const GUARDED = [
  "verification/desktop/",
  "verification/agents/",
  "verification/conversation/",
  "verification/hook-behavior/",
  "verification/host-service/",
  "verification/native-device/",
  "verification/specs/",
  "scripts/mcp-test-server/",
  "scripts/conversation-smoke/",
  "scripts/agent-launch/",
  "scripts/scale/",
]

const LEGACY_FIELDS = ["stress", "pair", "checks", "chaos", "nested", "placeholders"]

function covers(place, file) {
  return place.endsWith("/**") ? file.startsWith(place.slice(0, -2)) : place === file
}

export function legacyEntries(list) {
  return LEGACY_FIELDS.reduce(
    (count, field) => count + (Array.isArray(list?.[field]) ? list[field].length : 0),
    0,
  )
}

export function oldPlaceFailures({ places, files, legacyLists, bridgeExists }) {
  const failures = []
  const paths = new Set()
  for (const place of places) {
    if (paths.has(place.path))
      failures.push(`${OLD_PLACES}: ${place.path} is listed twice`)
    paths.add(place.path)
    if (!AREAS.includes(place.area))
      failures.push(
        `${OLD_PLACES}: ${place.path} has area ${place.area}, not one of ${AREAS.join(", ")}`,
      )
    if (!Object.hasOwn(PHASES, place.phase))
      failures.push(
        `${OLD_PLACES}: ${place.path} has phase ${place.phase}, not one of ${Object.keys(PHASES).join(", ")}`,
      )
    else if (PHASES[place.phase] !== null && PHASES[place.phase] !== place.area)
      failures.push(
        `${OLD_PLACES}: ${place.path} is deleted in ${place.phase}, which moves ${PHASES[place.phase]}, not ${place.area}`,
      )
    if (!files.some((file) => covers(place.path, file)))
      failures.push(
        `${OLD_PLACES}: ${place.path} no longer exists; take it off the list in the change that deletes it`,
      )
  }
  for (const file of files)
    if (
      GUARDED.some((root) => file.startsWith(root)) &&
      !places.some((place) => covers(place.path, file))
    )
      failures.push(
        `${file}: is new in an old test place; new checks go under verification/eval/ (docs/design/eval-suite.md)`,
      )
  const listed = legacyLists.reduce((count, { list }) => count + legacyEntries(list), 0)
  if (bridgeExists && legacyLists.length > 0 && listed === 0)
    failures.push(
      `${LEGACY_BRIDGE}: every legacy.json is empty, so the bridge goes in the same change`,
    )
  if (bridgeExists && legacyLists.length === 0)
    failures.push(`${LEGACY_BRIDGE}: no area has a legacy.json, so the bridge goes too`)
  if (!bridgeExists)
    for (const { path, list } of legacyLists)
      if (legacyEntries(list) > 0)
        failures.push(
          `${path}: lists old steps or checks, but ${LEGACY_BRIDGE} that runs them is gone`,
        )
  return failures
}

export function readOldPlaceInputs(root, files) {
  const places = JSON.parse(readFileSync(join(root, OLD_PLACES), "utf8"))
  const legacyLists = LEGACY_AREAS.map((area) => `verification/eval/${area}/legacy.json`)
    .filter((path) => existsSync(join(root, path)))
    .map((path) => ({ path, list: JSON.parse(readFileSync(join(root, path), "utf8")) }))
  const bridge = join(root, LEGACY_BRIDGE)
  const bridgeExists = existsSync(bridge) && readdirSync(bridge).length > 0
  return { places, files, legacyLists, bridgeExists }
}
