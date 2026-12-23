const ACCESSES = ["read", "change"]
const REACHES = ["own", "everywhere"]
const SCHEMA_REF = "#/$defs/AppRight"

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
    const [group, access, ...rest] = String(spec.right).split(".")
    if (!Object.hasOwn(groups, group) || !ACCESSES.includes(access) || rest.length > 0)
      throw new Error(
        `Product method ${method} right must be <group>.<read|change> of a declared group`,
      )
    methods[method] = { group, access }
  }
  const asked = new Set(
    Object.values(methods).map(({ group, access }) => `${group}.${access}`),
  )
  const rights = Object.entries(groups).flatMap(([group, spec]) => {
    for (const access of ACCESSES)
      if (Object.hasOwn(spec, access) !== asked.has(`${group}.${access}`))
        throw new Error(
          `Right group ${group} must list ${access} exactly when a method asks for it`,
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
  return { groups: Object.keys(groups), methods, rights }
}

const includes = (held, asked) =>
  held.group === asked.group &&
  ACCESSES.indexOf(held.access) >= ACCESSES.indexOf(asked.access) &&
  REACHES.indexOf(held.reach) >= REACHES.indexOf(asked.reach)

const includedBy = (held, rights) => rights.filter((right) => includes(held, right))

export function publishAppRights(schema, { rights }) {
  schema.$defs.AppRight.enum = rights.map((right) => right.name)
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
  const by = (field, type) =>
    rights
      .map(
        (right) =>
          `            Self::${pascal(right.name)} => ${type}::${pascal(right[field])},`,
      )
      .join("\n")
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
}

impl AppMethodRight {
    /// The least reach a right to this can have. A group with nothing that is
    /// the app's own is only ever asked for everywhere.
    pub const fn least_reach(self) -> AppRightReach {
        match (self.group, self.access) {
${rights
  .filter(
    (right) =>
      right.reach === "everywhere" &&
      !rights.some(
        (own) =>
          own.group === right.group && own.access === right.access && own.reach === "own",
      ),
  )
  .map(
    (right) =>
      `            (AppRightGroup::${pascal(right.group)}, AppRightAccess::${pascal(right.access)}) => AppRightReach::Everywhere,`,
  )
  .join("\n")}
            _ => AppRightReach::Own,
        }
    }
}

/// One right an app asks for and its person allows.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AppRight {
${rights.map((right) => `    /// \`${right.name}\`\n    ${pascal(right.name)},`).join("\n")}
}

impl AppRight {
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

    /// What the right is about.
    pub const fn group(self) -> AppRightGroup {
        match self {
${by("group", "AppRightGroup")}
        }
    }

    /// Whether it reads or changes.
    pub const fn access(self) -> AppRightAccess {
        match self {
${by("access", "AppRightAccess")}
        }
    }

    /// Whose work it covers.
    pub const fn reach(self) -> AppRightReach {
        match self {
${by("reach", "AppRightReach")}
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
}
`
}

export function appRightsIncludedTs({ rights }) {
  const rows = rights.map(
    (right) =>
      `${JSON.stringify(right.name)}: ${JSON.stringify(includedBy(right, rights).map((each) => each.name))},`,
  )
  return `/** Every right each right gives, itself among them. */
export const appRightsIncluded: Readonly<Record<AppRight, readonly AppRight[]>> = {
${rows.join("\n")}
}
`
}

export function appRightConversionsRust({ rights }) {
  const arms = (from, to) =>
    rights
      .map((right) => `${from}::${pascal(right.name)} => ${to}::${pascal(right.name)},`)
      .join("\n            ")
  const held = "nessa_types::app_rights::AppRight"
  return `impl From<${held}> for AppRight {
    fn from(right: ${held}) -> Self {
        match right {
            ${arms(held, "Self")}
        }
    }
}
impl From<AppRight> for ${held} {
    fn from(right: AppRight) -> Self {
        match right {
            ${arms("AppRight", "Self")}
        }
    }
}
`
}

export function methodRightRust(right) {
  if (right === undefined) return "None"
  return `Some(nessa_types::app_rights::AppMethodRight { group: nessa_types::app_rights::AppRightGroup::${pascal(right.group)}, access: nessa_types::app_rights::AppRightAccess::${pascal(right.access)} })`
}
