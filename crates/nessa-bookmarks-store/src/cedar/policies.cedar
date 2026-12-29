@id("bookmarks.the-person-themselves")
permit (
    principal is NessaBookmarks::Person,
    action == NessaBookmarks::Action::"use",
    resource is NessaBookmarks::Bookmarks
)
when { context.admittedAs == "owner" && resource.owner == principal };
