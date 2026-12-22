@id("app_version.installable")
permit (
  principal is NessaAppVersion::Team,
  action == NessaAppVersion::Action::"install",
  resource is NessaAppVersion::Version
);

@id("app_version.team_approved")
permit (
  principal is NessaAppVersion::Team,
  action == NessaAppVersion::Action::"installOnCheck",
  resource is NessaAppVersion::Version
)
when
{
  !resource.sourceDomains.isEmpty() &&
  principal.approved.contains({ app: resource.app, digest: resource.digest })
};

@id("app_version.made_by_nessa")
permit (
  principal is NessaAppVersion::Team,
  action == NessaAppVersion::Action::"madeByNessa",
  resource is NessaAppVersion::Version
)
when { resource.shipped };

@id("app_version.blocked_source")
forbid (
  principal is NessaAppVersion::Team,
  action in
    [NessaAppVersion::Action::"install",
     NessaAppVersion::Action::"installOnCheck",
     NessaAppVersion::Action::"madeByNessa"],
  resource is NessaAppVersion::Version
)
when
{
  principal.blockedSources.containsAny(resource.sourceDomains)
};
