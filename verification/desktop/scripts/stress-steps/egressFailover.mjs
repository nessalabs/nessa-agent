export const placeholder = "P2-5"

export default async function egressFailoverStep(_run, _step, failures) {
  failures.push("egressFailover: not built (thread P2-5a)")
}
