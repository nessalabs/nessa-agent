import { flow, matrix, page, type Feature, type PlayContext } from "@nessalabs/lightbox"

export default {
  title: "Settings/Enterprise mock",
  about:
    "Mock of Settings › Enterprise: organizations, their rule, people across them, and sharing across them.",
  widths: [1000],
} satisfies Feature

const at = (scenario: string, view = "home") =>
  page(`/enterprise-mock-preview.html?bare=1&scenario=${scenario}&view=${view}`, {
    height: 900,
    ready: ".enterprise-page",
  })

const screens: Readonly<Record<string, readonly [string, string]>> = {
  "On its own": ["alone", "home"],
  Enterprise: ["admin", "home"],
  "Your organization": ["admin", "org"],
  "Another organization": ["admin", "other"],
  People: ["admin", "people"],
  Member: ["member", "home"],
  "Member, another organization": ["member", "other"],
  "Out of date": ["stale", "home"],
  "Only your organization left": ["lastOrg", "home"],
  Share: ["admin", "share"],
  "Share, sharing off": ["sharingOff", "share"],
  "Share, out of date": ["stale", "share"],
}

export const Screens = matrix(
  { screen: Object.keys(screens) },
  page(
    ({ screen }) => {
      const [scenario, view] = screens[screen] as readonly [string, string]
      return `/enterprise-mock-preview.html?bare=1&scenario=${scenario}&view=${view}`
    },
    { height: 900, ready: ".enterprise-page" },
  ),
)

const menu = async ({ press }: PlayContext, owner: string, item: string) => {
  await press(`${owner} actions`)
  await press(item)
}

const retype = async (context: PlayContext, field: string, text: string) => {
  const input = (await context.find(field)) as HTMLInputElement
  const setter = Object.getOwnPropertyDescriptor(
    Object.getPrototypeOf(input),
    "value",
  )?.set
  setter?.call(input, "")
  input.dispatchEvent(new Event("input", { bubbles: true }))
  await context.type(field, text)
}

const rename = async (context: PlayContext, name: string) => {
  await retype(context, 'input[aria-label="Name"]', name)
  await context.key("Enter")
  await context.find({ text: name, among: "h2" })
}

export const CreateEnterprise = flow(at("alone"), {
  "On its own": () => {},
  "Named it": async ({ press, type }) => {
    await press("Create enterprise…")
    await type('input[aria-label="Name"]', "Acme Group")
  },
  "Invites organizations": async ({ press, type }) => {
    await press("Next")
    await type('input[aria-label="Organization name"]', "Orbit")
  },
  Created: async ({ press, find }) => {
    await press("Create")
    await find({ text: "Invited", among: "h3" })
  },
})

export const JoinEnterprise = flow(at("alone"), {
  "On its own": () => {},
  "Pasted the invite": async ({ press, type }) => {
    await press("Join an enterprise…")
    await type('input[aria-label="Invite link"]', "nessa.link/join/7KQ4-M2XP")
  },
  "Everyone matches": async ({ press, find }) => {
    await press("Next")
    await find({ text: "Join Acme Group?" })
  },
  Joined: async ({ press, find }) => {
    await press("Join")
    await find({ text: "Orbit" })
  },
})

export const JoinRefused = flow(at("alone"), {
  "Pasted the invite": async ({ press, type }) => {
    await press("Join an enterprise…")
    await type('input[aria-label="Invite link"]', "nessa.link/join/mismatch")
  },
  "Some people sign in another way": async ({ press, find }) => {
    await press("Next")
    await find({ text: "Can’t join Acme Group yet" })
  },
})

export const CreateOrganization = flow(at("admin"), {
  Enterprise: () => {},
  "Picks how": async ({ press }) => {
    await press("Add organization")
    await press("Create a new one")
  },
  "Named it": async ({ press, type }) => {
    await press("Next")
    await type('input[aria-label="Organization name"]', "Fieldwork Labs")
  },
  "Picks who runs it": async ({ press }) => {
    await press("Next")
    await press(/^Arjun Rao/)
  },
  Created: async ({ press, find }) => {
    await press("Create")
    await find({ text: "Fieldwork Labs", among: ".teams-row-name" })
  },
})

export const InviteOrganization = flow(at("admin"), {
  "Picks how": ({ press }) => press("Add organization"),
  "Named it": async ({ press, type }) => {
    await press("Next")
    await type('input[aria-label="Organization name"]', "Juniper")
  },
  "Invite link": async ({ press, find }) => {
    await press("Create invite")
    await find({ text: "Copy" })
  },
  Invited: async ({ press, find }) => {
    await press("Done")
    await find({ text: "Juniper", among: ".teams-row-name" })
  },
})

export const RenameInvite = flow(at("admin"), {
  Renaming: async (context) => {
    await context.press("Actions for Fieldwork")
    await context.press("Rename")
  },
  Renamed: async (context) => {
    await retype(context, 'input[aria-label="Organization name"]', "Fieldwork Co")
    await context.key("Enter")
    await context.find({ text: "Fieldwork Co", among: ".teams-row-name" })
  },
})

export const WithdrawInvite = flow(at("admin"), {
  "Invite menu": ({ press }) => press("Actions for Fieldwork"),
  Withdrawn: async ({ press, gone }) => {
    await press("Withdraw invite")
    await gone({ text: "Invited", among: "h3" })
  },
})

export const RenameEnterprise = flow(at("admin"), {
  Renaming: (context) => menu(context, "Acme Group", "Rename"),
  Renamed: (context) => rename(context, "Acme Holdings"),
})

export const DeleteEnterprise = flow(at("lastOrg"), {
  "Only your organization left": () => {},
  Asked: (context) => menu(context, "Acme Group", "Delete enterprise…"),
  Deleted: async ({ press, find }) => {
    await press("Delete")
    await find({ text: "Just this organization" })
  },
})

export const RenameOrganization = flow(at("admin", "other"), {
  Renaming: (context) => menu(context, "Orbit", "Rename"),
  Renamed: (context) => rename(context, "Orbit Research"),
})

export const RemoveOrganization = flow(at("admin", "other"), {
  Asked: (context) => menu(context, "Orbit", "Remove from enterprise…"),
  Leaving: async ({ press, find }) => {
    await press("Remove")
    await find({ text: /Leaving/ })
  },
})

export const LeaveEnterprise = flow(at("admin", "org"), {
  Asked: (context) => menu(context, "Nessa Labs", "Leave enterprise…"),
  "On its own": async ({ press, find }) => {
    await press("Leave")
    await find({ text: "Just this organization" })
  },
})

export const HideOrganization = flow(at("admin", "org"), {
  Hidden: ({ click }) => click('[aria-label="Show in people search"]'),
  "Listed as hidden": async ({ press, find }) => {
    await press("Acme Group")
    await find({ text: "Hidden" })
  },
})

export const SuspendAndRemovePerson = flow(at("admin", "people"), {
  "Person menu": ({ press }) => press("Actions for Arjun Rao"),
  Suspended: async ({ press, find }) => {
    await press("Suspend")
    await find({ text: "Suspended" })
  },
  Asked: async ({ press }) => {
    await press("Actions for Arjun Rao")
    await press("Remove from enterprise…")
  },
  Removed: async ({ press, gone }) => {
    await press("Remove")
    await gone({ text: "Arjun Rao" })
  },
})

export const RenamePerson = flow(at("admin", "people"), {
  Renaming: async ({ press }) => {
    await press("Actions for Mira Klein")
    await press("Rename")
  },
  Renamed: async (context) => {
    await retype(context, 'input[aria-label="Person’s name"]', "Mira Klein-Ruiz")
    await context.key("Enter")
    await context.find({ text: "Mira Klein-Ruiz" })
  },
})

export const PeoplePages = flow(at("admin", "people"), {
  "First 32": () => {},
  "Next 32": ({ press }) => press(/^Show 32 more$/),
  Searched: ({ type }) => type('input[aria-label="Find someone"]', "kofi"),
})

export const AddEnterpriseAdmin = flow(at("admin"), {
  Picking: async ({ press }) => {
    await press("Add enterprise admin")
    await press(/^Mira Klein/)
  },
  Added: async ({ press, find }) => {
    await press("Add")
    await find('[aria-label="Admin actions for Mira Klein"]')
  },
})

export const LastEnterpriseAdmin = flow(at("admin"), {
  "One admin left": async ({ press }) => {
    await press("Admin actions for Ravi Weiss")
    await press("Remove as admin")
  },
  Refused: async ({ press, find }) => {
    await press("Admin actions for Saurav Panthee")
    await press("Remove as admin")
    await find({ text: "The enterprise needs an admin." })
  },
})

export const ShareAcrossOrganizations = flow(at("admin", "share"), {
  "Share dialog": () => {},
  "Searched someone you can't share with": async (context) => {
    await retype(context, 'input[aria-label="Add people or teams"]', "Jonas Mensah")
    await context.find({ text: "Not accepting shares" })
  },
  Picked: async (context) => {
    await retype(context, 'input[aria-label="Add people or teams"]', "Research")
    await context.click('[data-share-offer="t-research"]')
  },
  Shared: async ({ press, find }) => {
    await press("Share")
    await find({ text: "Research", among: ".teams-row-name" })
  },
})
