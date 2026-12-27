import { AdminRefusal, type EnterpriseAdmin } from "../adapters/enterprise-admin"
import { cancelledCode } from "../model/admin-call"
import type { DirectoryPerson } from "../model/enterprise-admin"

const people: readonly DirectoryPerson[] = [
  {
    person: "p1",
    name: "Maya Chen",
    email: null,
    standing: "active",
    organizations: [{ organization: "o1", name: "Nessa Labs" }],
  },
  {
    person: "p2",
    name: "Jonas Weber",
    email: null,
    standing: "active",
    organizations: [{ organization: "o2", name: "Orbit" }],
  },
  {
    person: "p3",
    name: "Priya Nair",
    email: null,
    standing: "suspended",
    organizations: [{ organization: "o2", name: "Orbit" }],
  },
]

const pause = <T>(value: T) =>
  new Promise<T>((resolve) => setTimeout(() => resolve(value), 120))

export const previewAdmin: EnterpriseAdmin = {
  invites: () =>
    pause({
      complete: true,
      invites: [
        {
          invite: "i1",
          organizationName: "Field Operations",
          issuedBy: { person: "p1", name: "Maya Chen" },
          expiresAtMs: 1_800_400_000_000,
        },
      ],
    }),
  admins: () =>
    pause([{ person: "p1", name: "Maya Chen", organizationName: "Nessa Labs" }]),
  people: (query) =>
    pause({
      people: people.filter((person) =>
        person.name.toLowerCase().includes(query.trim().toLowerCase()),
      ),
      after: null,
    }),
  inspectInvite: (token) =>
    token.includes("bad")
      ? Promise.reject(new AdminRefusal("invite_token_invalid"))
      : pause({
          enterpriseName: "Acme Group",
          organizationName: "Nessa Labs",
          expiresAtMs: 0,
          authorityOrigin: "https://acme.example",
          fingerprint: "7KQ4-M2XP-9D3F-R8TW",
        }),
  join: () => pause(undefined),
  run: (change) =>
    pause(
      change.kind === "invite"
        ? {
            invite: {
              invite: "i2",
              token: "NESSA-INVITE-1.eyJ2IjoxfQ",
              fingerprint: "7KQ4-M2XP-9D3F-R8TW",
              expiresAtMs: 0,
            },
          }
        : {},
    ),
}

export const confirmingAdmin: EnterpriseAdmin = {
  ...previewAdmin,
  run: (_change, _revision, { signal, signingIn }) =>
    new Promise((_resolve, reject) => {
      signal.addEventListener("abort", () => reject(new AdminRefusal(cancelledCode)))
      signingIn(() => {})
    }),
}
