export const placeholder = "P2-H"

export default async function hostedRestoreStep(_run, _step, failures) {
  failures.push("hostedRestore: not built (thread P2-H-B)")
}
