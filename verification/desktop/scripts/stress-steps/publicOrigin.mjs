export const placeholder = "P2-H"

export default async function publicOriginStep(_run, _step, failures) {
  failures.push("publicOrigin: not built (thread P2-H-A)")
}
