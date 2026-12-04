export const placeholder = "P3-2"

export default async function nativeRoutingStep(_run, _step, failures) {
  failures.push("nativeRouting: not built (thread P3-2a)")
}
