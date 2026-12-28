export const screens = [
  {
    name: "enterprise-invite-dialog",
    page: "/enterprise-preview.html?state=admin",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.locator('button[aria-label="Invite an organization"]').click()
      await page.locator(".enterprise-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-addadmin-dialog",
    page: "/enterprise-preview.html?state=admin",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page
        .locator('button[aria-label="Add enterprise admin"]:not([disabled])')
        .click()
      await page.locator(".enterprise-dialog").waitFor()
      await page.getByRole("radio").first().click()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-confirming",
    page: "/enterprise-preview.html?state=confirming",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: "Withdraw" }).click()
      await page.locator(".enterprise-signing-in").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-changes.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-confirming-dialog",
    page: "/enterprise-preview.html?state=confirming",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.locator('button[aria-label="Invite an organization"]').click()
      await page.getByLabel("Organization name").fill("Harbor Research")
      await page.getByRole("button", { name: "Create invite" }).click()
      await page.locator(".enterprise-signing-in").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-changes.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-join-dialog",
    page: "/enterprise-preview.html?state=join",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: "Join an enterprise…" }).click()
      await page.locator(".enterprise-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/join-dialog.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-start-dialog",
    page: "/enterprise-preview.html?state=start",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: "Start enterprise…" }).click()
      await page.locator(".enterprise-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/join-dialog.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
]
