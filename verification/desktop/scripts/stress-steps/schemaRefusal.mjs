export const placeholder = "P2-H"

export default async function schemaRefusalStep(_run, _step, failures) {
  failures.push("schemaRefusal: not built (thread P2-H-B)")
}
