import names from "../../../protocol/product/names.json" with { type: "json" }

export const workPermissions: readonly string[] = Object.entries(names.permissions)
  .filter(([, permission]) => "holder" in permission && permission.holder === "work")
  .map(([name]) => name)
