import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

export function overlayPlacementViolations(path, source) {
  if (normalizedPath(path) !== "src-tauri/src/panel.rs") return []

  const code = maskRustNonCode(source)
  const builder = code.match(/fn\s+build_setup_window\b[\s\S]*?\n\}/)?.[0]
  if (!builder) {
    return [
      "panel.rs no longer declares build_setup_window; move the overlay placement check with it",
    ]
  }

  const failures = []
  if (/\.\s*center\s*\(/.test(builder)) {
    failures.push(
      "the setup window builder must not ask to be centred; Host::place_overlay positions it, and a builder position is re-applied after that call",
    )
  }
  if (/\.\s*position\s*\(/.test(builder)) {
    failures.push(
      "the setup window builder must not ask for a position; Host::place_overlay positions it, and a builder position is re-applied after that call",
    )
  }
  return failures
}
