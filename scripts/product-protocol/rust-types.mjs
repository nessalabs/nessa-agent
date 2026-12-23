export function validateRefusedNulls(definitions) {
  for (const [name, definition] of Object.entries(definitions)) {
    const required = new Set(definition.required ?? [])
    const honoured = new Set(
      Object.entries(definition.properties ?? {})
        .filter(([field]) => !required.has(field))
        .map(([, node]) => node),
    )
    const visit = (node) => {
      if (node === null || typeof node !== "object") return
      if (Object.hasOwn(node, "x-refuses-null") && !honoured.has(node))
        throw new Error(
          `${name}: x-refuses-null is only for an optional field of a generated type`,
        )
      for (const child of Object.values(node)) visit(child)
    }
    visit(definition)
  }
}
