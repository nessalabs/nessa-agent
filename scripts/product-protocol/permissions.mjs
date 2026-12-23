const WORK = "work"

export function workPermissions({ permissions }, methods) {
  for (const [permission, { holder, heldWith }] of Object.entries(permissions)) {
    if (holder !== undefined && holder !== WORK)
      throw new Error(`Permission ${permission} has the unknown holder ${holder}`)
    if ((holder === undefined) === (heldWith === undefined))
      throw new Error(`Permission ${permission} names exactly one of holder and heldWith`)
  }
  const work = Object.keys(permissions).filter(
    (permission) => permissions[permission].holder === WORK,
  )
  const asked = new Set(Object.values(methods).map(({ grant }) => grant))
  for (const permission of work)
    if (!asked.has(permission))
      throw new Error(`No product method asks for the permission ${permission}`)
  return work
}

export function phonePermissions({ ownerPhone }, methods) {
  const asked = new Set(Object.values(methods).map(({ grant }) => grant))
  for (const permission of ownerPhone)
    if (!asked.has(permission))
      throw new Error(`No product method asks for the phone's permission ${permission}`)
  if (new Set(ownerPhone).size !== ownerPhone.length)
    throw new Error("The phone's permissions repeat one")
  return ownerPhone
}

const rustList = (list) => list.map((each) => JSON.stringify(each)).join(", ")

export function permissionsRust(work, phone) {
  return `//! What a credential may be given, generated from
//! \`protocol/product/names.json\`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; ${work.length}] = [${rustList(work)}];

/// What an owner's phone is given, in the order it is issued: what the methods
/// its app may call ask for, and nothing else.
pub const OWNER_PHONE: [&str; ${phone.length}] = [${rustList(phone)}];

/// \`others\` and every permission of [\`WORK\`].
pub fn work_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).collect()
}
`
}

export function permissionsTs(work, phone) {
  return `/** What a person's own work asks for, one permission for each thing and what is done to it. */
export const workPermissions = ${JSON.stringify(work)} as const
/** What an owner's phone is given, in the order the gateway issues it. */
export const ownerPhonePermissions = ${JSON.stringify(phone)} as const
`
}
