// Creating, listing, and revoking a remembered permission rule is the owner's.
// A shared user is a Grant, and nothing here permits one. Settling a review
// is not in this file: each stored rule is its own policy, built from the row.

@id("rule.grant")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
);

@id("rule.grant.browser_needs_site")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  resource.name == "browser_read" &&
  !(resource has site)
};

@id("rule.grant.reads_are_one_rule")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  ["browser_tabs", "browser_screenshot"].contains(resource.name)
};

@id("rule.grant.browser_acts")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  ["browser_navigate", "browser_act"].contains(resource.name)
};

@id("rule.grant.site_only_on_reads")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  resource has site &&
  resource.name != "browser_read"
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
