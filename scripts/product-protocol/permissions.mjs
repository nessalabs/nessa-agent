const HOLDERS = ["work", "read", "manage"]

export function heldPermissions({ permissions }, methods) {
  for (const [permission, { holder }] of Object.entries(permissions))
    if (!HOLDERS.includes(holder))
      throw new Error(`Permission ${permission} has the unknown holder ${holder}`)
  const asked = asking(methods)
  const [work, read, manage] = HOLDERS.map((group) =>
    Object.keys(permissions).filter(
      (permission) => permissions[permission].holder === group,
    ),
  )
  for (const permission of [...work, ...read, ...manage])
    if (!asked.has(permission))
      throw new Error(`No product method asks for the permission ${permission}`)
  return { work, read, manage }
}

function asking(methods) {
  return new Set(Object.values(methods).map(({ grant }) => grant))
}

function ownerPhonePermissions(names, methods) {
  const { work, read, manage } = heldPermissions(names, methods)
  const first = names.paired.permission
  return [first, ...[...work, ...read, ...manage].filter((each) => each !== first)]
}

export function pairedPermissions(names, methods) {
  const asked = asking(methods)
  const lists = {
    phone: ownerPhonePermissions(names, methods),
    reader: names.pairedReader,
    gateway: names.gatewayReader,
  }
  for (const [who, list] of Object.entries(lists)) {
    for (const permission of list)
      if (!asked.has(permission))
        throw new Error(
          `No product method asks for the ${who}'s permission ${permission}`,
        )
    if (new Set(list).size !== list.length)
      throw new Error(`The ${who}'s permissions repeat one`)
    if (who !== "gateway" && list[0] !== names.paired.permission)
      throw new Error(`The ${who}'s permissions start with ${names.paired.permission}`)
  }
  return lists
}

const rustList = (list) => list.map((each) => JSON.stringify(each)).join(", ")

export function permissionsRust({ work, read, manage, gateway, phone, reader }) {
  return `//! What a credential may be given, generated from
//! \`protocol/product/names.json\`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; ${work.length}] = [${rustList(work)}];

/// What reading the gateway and what it keeps asks for.
pub const READ: [&str; ${read.length}] = [${rustList(read)}];

/// What administering the gateway asks for.
pub const MANAGE: [&str; ${manage.length}] = [${rustList(manage)}];

/// What seeing whether the gateway and its agents are well asks for.
pub const GATEWAY_READER: [&str; ${gateway.length}] = [${rustList(gateway)}];

/// What an owner's phone is given, in the order it is issued: every permission
/// its owner holds.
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

/// \`others\` and every permission of [\`MANAGE\`].
pub fn manage_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(MANAGE).collect()
}

/// Every permission of [\`WORK\`], [\`READ\`] and [\`MANAGE\`].
pub fn owner() -> Vec<&'static str> {
    person_and(&MANAGE)
}
`
}

export function permissionsTs({ work, read, manage, gateway, phone, reader }) {
  return `/** What a person's own work asks for, one permission for each thing and what is done to it. */
export const workPermissions = ${JSON.stringify(work)} as const
/** What reading the gateway and what it keeps asks for. */
export const readPermissions = ${JSON.stringify(read)} as const
/** What administering the gateway asks for. */
export const managePermissions = ${JSON.stringify(manage)} as const
/** What seeing whether the gateway and its agents are well asks for. */
export const gatewayReaderPermissions = ${JSON.stringify(gateway)} as const
/** What an owner's phone is given, in the order the gateway issues it: every permission its owner holds. */
export const ownerPhonePermissions = ${JSON.stringify(phone)} as const
/** What a paired device or gateway that reads is given, in the order the gateway issues it. */
export const pairedReaderPermissions = ${JSON.stringify(reader)} as const
`
}
