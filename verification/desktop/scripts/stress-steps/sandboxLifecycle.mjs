export const placeholder = "P2-6"

export default async function sandboxLifecycleStep(_run, _step, failures) {
  failures.push("sandboxLifecycle: not built (thread P2-6e)")
}
