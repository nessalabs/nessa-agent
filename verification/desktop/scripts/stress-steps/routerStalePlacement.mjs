export const placeholder = "P3-2"

export default async function routerStalePlacementStep(_run, _step, failures) {
  failures.push("routerStalePlacement: not built (thread P3-2a)")
}
