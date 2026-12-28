const ACCESSES = ["read", "change"]
const REACHES = ["own", "everywhere"]
const EVERYTHING = "everything"
const SCHEMA_REF = "#/$defs/PluginRight"

const pascal = (name) =>
  name
    .split(".")
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("")

export function appRights(manifest) {
  const groups = manifest.rightGroups
  if (!groups || typeof groups !== "object" || Array.isArray(groups))
    throw new Error("Product manifest rightGroups must be an object")
  for (const [group, spec] of Object.entries(groups)) {
    if (group === EVERYTHING)
      throw new Error(`Right group ${EVERYTHING} is the name of the right to all of them`)
    if (!/^[a-z]+$/.test(group))
      throw new Error(`Right group ${group} must be one lowercase word`)
    const named = Object.entries(spec ?? {})
    if (
      named.length === 0 ||
      !named.every(
        ([access, reaches]) =>
          ACCESSES.includes(access) &&
          Array.isArray(reaches) &&
          reaches.length > 0 &&
          reaches.join() === REACHES.filter((reach) => reaches.includes(reach)).join(),
      )
    )
      throw new Error(`Right group ${group} must list the reaches of each access it has`)
  }
  const methods = {}
  for (const [method, spec] of Object.entries(manifest.methods)) {
    if (!Object.hasOwn(spec, "right")) continue
    const [group, access, reach = "own", ...rest] = String(spec.right).split(".")
    if (!Object.hasOwn(groups, group) || !ACCESSES.includes(access) || rest.length > 0)
      throw new Error(
        `Product method ${method} right must be <group>.<read|change> of a declared group, or that and .everywhere`,
      )
    const named = spec.right.endsWith(".own") ? undefined : groups[group][access]
    if (!named?.includes(reach))
      throw new Error(
        `Product method ${method} right ${spec.right} is not a declared right`,
      )
    methods[method] = { group, access, reach }
  }
  const asked = new Set(
    Object.values(methods).map(
      ({ group, access, reach }) => `${group}.${access}.${reach}`,
    ),
  )
  const rights = Object.entries(groups).flatMap(([group, spec]) => {
    for (const access of ACCESSES)
      if (
        Object.hasOwn(spec, access) &&
        !asked.has(`${group}.${access}.${spec[access][0]}`)
      )
        throw new Error(
          `Right group ${group} lists ${access} ${spec[access][0]}, which no method asks for`,
        )
    return REACHES.flatMap((reach) =>
      ACCESSES.filter((access) => spec[access]?.includes(reach)).map((access) => ({
        name: `${group}.${access}${reach === "own" ? "" : ".everywhere"}`,
        group,
        access,
        reach,
      })),
    )
  })
  return {
    groups: Object.keys(groups),
    methods,
    rights: [...rights, { name: EVERYTHING }],
  }
}

const includes = (held, asked) =>
  held.name === EVERYTHING ||
  (held.group === asked.group &&
    ACCESSES.indexOf(held.access) >= ACCESSES.indexOf(asked.access) &&
    REACHES.indexOf(held.reach) >= REACHES.indexOf(asked.reach))

const startsOff = (right) => right.name === EVERYTHING || right.reach === "everywhere"

const includedBy = (held, rights) => rights.filter((right) => includes(held, right))

export function publishAppRights(schema, { rights }) {
  schema.$defs.PluginRight.enum = rights.map((right) => right.name)
  const visit = (node) => {
    if (!node || typeof node !== "object") return
    if (node.type === "array" && node.items?.$ref === SCHEMA_REF)
      node.maxItems = rights.length
    for (const child of Object.values(node)) visit(child)
  }
  visit(schema.$defs)
}

function closedEnum(name, about, values) {
  return `/// ${about}
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ${name} {
${values.map((value) => `    /// \`${value}\`\n    ${pascal(value)},`).join("\n")}
}

impl ${name} {
    /// The name the manifest declares.
    pub const fn as_str(self) -> &'static str {
        match self {
${values.map((value) => `            Self::${pascal(value)} => ${JSON.stringify(value)},`).join("\n")}
        }
    }
}
`
}

export function appRightsRust({ groups, rights }) {
  const covers = ({ name, group, access, reach }) =>
    `            Self::${pascal(name)} => ${
      group === undefined
        ? "None"
        : `Some(AppMethodRight { group: AppRightGroup::${pascal(group)}, access: AppRightAccess::${pascal(access)}, reach: AppRightReach::${pascal(reach)} })`
    },`
  return `//! What an app may be allowed to do, generated from
//! \`protocol/product/manifest.json\`. Do not edit.

${closedEnum("AppRightGroup", "What a right is about.", groups)}
${closedEnum("AppRightAccess", "How far a right goes. A right to change includes reading.", ACCESSES)}
${closedEnum("AppRightReach", "Whose work a right covers: the app's own, or everything its person has.", REACHES)}
/// What a method asks of an app that calls it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppMethodRight {
    /// The group the method is in.
    pub group: AppRightGroup,
    /// Whether it reads or changes.
    pub access: AppRightAccess,
    /// The least reach it is asked for. Some calls touch what is never only
    /// the app's own.
    pub reach: AppRightReach,
}

/// One right an app asks for and its person allows.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum PluginRight {
${rights.map((right) => `    /// \`${right.name}\`\n    ${pascal(right.name)},`).join("\n")}
}

impl PluginRight {
    /// Every right, in manifest order.
    pub const ALL: [Self; ${rights.length}] = [
${rights.map((right) => `        Self::${pascal(right.name)},`).join("\n")}
    ];

    /// The right spelled \`name\`, or \`None\` when there is no such right.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|right| right.as_str() == name)
    }

    /// The right as a package asks for it.
    pub const fn as_str(self) -> &'static str {
        match self {
${rights.map((right) => `            Self::${pascal(right.name)} => ${JSON.stringify(right.name)},`).join("\n")}
        }
    }

    /// The one part of Nessa the right names, or \`None\` for the right to
    /// everything, which names none and includes them all.
    pub const fn covers(self) -> Option<AppMethodRight> {
        match self {
${rights.map(covers).join("\n")}
        }
    }

    /// Every right this one gives, itself among them: to change is to read,
    /// and everywhere is the app's own too.
    pub const fn included(self) -> &'static [Self] {
        match self {
${rights
  .map(
    (right) =>
      `            Self::${pascal(right.name)} => &[${includedBy(right, rights)
        .map((each) => `Self::${pascal(each.name)}`)
        .join(", ")}],`,
  )
  .join("\n")}
        }
    }

    /// Whether holding this right gives \`other\`.
    pub fn includes(self, other: Self) -> bool {
        self.included().contains(&other)
    }

    /// Whether the right is off until the person turns it on: it reaches
    /// everywhere.
    pub const fn starts_off(self) -> bool {
        matches!(
            self,
            ${rights
              .filter(startsOff)
              .map((right) => `Self::${pascal(right.name)}`)
              .join(" | ")}
        )
    }
}
`
}

export function appRightsIncludedTs({ rights }) {
  const rows = rights.map(
    (right) =>
      `${JSON.stringify(right.name)}: ${JSON.stringify(includedBy(right, rights).map((each) => each.name))},`,
  )
  return `/** Every right each right gives, itself among them. */
export const appRightsIncluded: Readonly<Record<PluginRight, readonly PluginRight[]>> = {
${rows.join("\n")}
}
/** The rights that are off until the person turns them on. */
export const appRightsStartOff: readonly PluginRight[] = ${JSON.stringify(
    rights.filter(startsOff).map((right) => right.name),
  )}
`
}

export function appRightConversionsRust({ rights }) {
  const arms = (from, to) =>
    rights
      .map((right) => `${from}::${pascal(right.name)} => ${to}::${pascal(right.name)},`)
      .join("\n            ")
  const held = "nessa_types::app_rights::PluginRight"
  return `impl From<${held}> for PluginRight {
    fn from(right: ${held}) -> Self {
        match right {
            ${arms(held, "Self")}
        }
    }
}
impl From<PluginRight> for ${held} {
    fn from(right: PluginRight) -> Self {
        match right {
            ${arms("PluginRight", "Self")}
        }
    }
}
`
}

export function methodRightRust(right) {
  if (right === undefined) return "None"
  return `Some(nessa_types::app_rights::AppMethodRight { group: nessa_types::app_rights::AppRightGroup::${pascal(right.group)}, access: nessa_types::app_rights::AppRightAccess::${pascal(right.access)}, reach: nessa_types::app_rights::AppRightReach::${pascal(right.reach)} })`
}
