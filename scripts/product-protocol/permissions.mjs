const HOLDERS = ["work", "read"]

export function heldPermissions({ permissions, alsoHeld }, methods) {
  for (const [permission, { holder, heldWith }] of Object.entries(permissions)) {
    if (holder !== undefined && !HOLDERS.includes(holder))
      throw new Error(`Permission ${permission} has the unknown holder ${holder}`)
    if ((holder === undefined) === (heldWith === undefined))
      throw new Error(`Permission ${permission} names exactly one of holder and heldWith`)
  }
  for (const permission of alsoHeld)
    if (Object.hasOwn(permissions, permission))
      throw new Error(`Permission ${permission} is listed twice`)
  const asked = asking(methods)
  const [work, read] = HOLDERS.map((group) =>
    Object.keys(permissions).filter(
      (permission) => permissions[permission].holder === group,
    ),
  )
  for (const permission of [...work, ...read])
    if (!asked.has(permission))
      throw new Error(`No product method asks for the permission ${permission}`)
  return { work, read, known: [...work, ...read, ...alsoHeld].sort() }
}

function asking(methods) {
  return new Set(Object.values(methods).map(({ grant }) => grant))
}

export function pairedPermissions(names, methods) {
  const asked = asking(methods)
  const lists = { phone: names.ownerPhone, reader: names.pairedReader }
  for (const [who, list] of Object.entries(lists)) {
    for (const permission of list)
      if (!asked.has(permission))
        throw new Error(
          `No product method asks for the ${who}'s permission ${permission}`,
        )
    if (new Set(list).size !== list.length)
      throw new Error(`The ${who}'s permissions repeat one`)
    if (list[0] !== names.paired.permission)
      throw new Error(`The ${who}'s permissions start with ${names.paired.permission}`)
  }
  return lists
}

const rustList = (list) => list.map((each) => JSON.stringify(each)).join(", ")

export function permissionsRust({ work, read, known, phone, reader }) {
  return `//! What a credential may be given, generated from
//! \`protocol/product/names.json\`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; ${work.length}] = [${rustList(work)}];

/// What reading the gateway and what it keeps asks for.
pub const READ: [&str; ${read.length}] = [${rustList(read)}];

/// Every permission a credential may hold.
pub const KNOWN: [&str; ${known.length}] = [${rustList(known)}];

/// What an owner's phone is given, in the order it is issued: what the methods
/// its app may call ask for, and nothing else.
pub const OWNER_PHONE: [&str; ${phone.length}] = [${rustList(phone)}];

/// What a paired device or gateway that reads is given, in the order it is
/// issued. A share decides which conversations it reads.
pub const PAIRED_READER: [&str; ${reader.length}] = [${rustList(reader)}];

/// \`others\` and every permission of [\`WORK\`].
pub fn work_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).collect()
}

/// \`others\` and every permission of [\`WORK\`] and [\`READ\`].
pub fn person_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).chain(READ).collect()
}
`
}

export function permissionsTs({ work, read, known, phone, reader }) {
  return `/** What a person's own work asks for, one permission for each thing and what is done to it. */
export const workPermissions = ${JSON.stringify(work)} as const
/** What reading the gateway and what it keeps asks for. */
export const readPermissions = ${JSON.stringify(read)} as const
/** Every permission a credential may hold. A credential may still list others; they allow nothing. */
export const knownPermissions: ReadonlySet<string> = new Set(${JSON.stringify(known)})
/** What an owner's phone is given, in the order the gateway issues it. */
export const ownerPhonePermissions = ${JSON.stringify(phone)} as const
/** What a paired device or gateway that reads is given, in the order the gateway issues it. */
export const pairedReaderPermissions = ${JSON.stringify(reader)} as const
`
}
