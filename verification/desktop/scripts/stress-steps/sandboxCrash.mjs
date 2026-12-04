export const placeholder = "P2-6"

export default async function sandboxCrashStep(_run, _step, failures) {
  failures.push("sandboxCrash: not built (thread P2-6e)")
}
