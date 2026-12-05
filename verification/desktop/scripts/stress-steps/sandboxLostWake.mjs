export const placeholder = "P2-6"

export default async function sandboxLostWakeStep(_run, _step, failures) {
  failures.push("sandboxLostWake: not built (thread P2-6e)")
}
