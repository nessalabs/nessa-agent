// Creating, listing, and revoking a remembered permission rule is the owner's.
// A shared user is a Grant, and nothing here permits one. Settling a review
// is not in this file: each stored rule is its own policy, built from the row.

@id("rule.grant")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
);

// A browser read is remembered for one site or not at all. A rule with no
// site would allow that read on every site. Navigate and act are refused
// below even when they name a site.
@id("rule.grant.browser_needs_site")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  ["browser_tabs", "browser_read", "browser_screenshot"].contains(resource.name) &&
  !(resource has site)
};

// Navigate and act are asked every time. A remembered rule cannot answer them.
@id("rule.grant.browser_acts")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  ["browser_navigate", "browser_act"].contains(resource.name)
};

@id("rule.revoke")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.revoke",
  resource is Nessa::Tool
);

@id("rule.list")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.list",
  resource is Nessa::Tool
);
