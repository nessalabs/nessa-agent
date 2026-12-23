const WORK = "work"

export function workPermissions({ permissions }, methods) {
  for (const [permission, { holder }] of Object.entries(permissions))
    if (holder !== undefined && holder !== WORK)
      throw new Error(`Permission ${permission} has the unknown holder ${holder}`)
  const work = Object.keys(permissions).filter(
    (permission) => permissions[permission].holder === WORK,
  )
  const asked = new Set(Object.values(methods).map(({ grant }) => grant))
  for (const permission of work)
    if (!asked.has(permission))
      throw new Error(`No product method asks for the permission ${permission}`)
  return work
}

export function permissionsRust(work) {
  return `//! What a credential may be given, generated from
//! \`protocol/product/names.json\`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; ${work.length}] = [${work.map((each) => JSON.stringify(each)).join(", ")}];

/// \`others\` and every permission of [\`WORK\`].
pub fn work_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).collect()
}
`
}

export function permissionsTs(work) {
  return `/** What a person's own work asks for, one permission for each thing and what is done to it. */
export const workPermissions = ${JSON.stringify(work)} as const
`
}
