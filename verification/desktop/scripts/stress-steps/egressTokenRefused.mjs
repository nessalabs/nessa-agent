export const placeholder = "P2-5"

export default async function egressTokenRefusedStep(_run, _step, failures) {
  failures.push("egressTokenRefused: not built (thread P2-5a)")
}
