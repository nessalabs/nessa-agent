@id("definitions.the-person-themselves")
permit (
    principal is NessaDefinitions::Person,
    action == NessaDefinitions::Action::"use",
    resource is NessaDefinitions::Definitions
)
when { context.admittedAs == "owner" && resource.owner == principal };
