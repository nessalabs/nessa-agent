macro_rules! reacted {
    () => {
        "fragment Reacted on Reactable { reactionGroups { content viewerHasReacted reactors { totalCount } } }"
    };
}

macro_rules! comment_fields {
    () => {
        "pageInfo { hasNextPage endCursor } nodes { id body author { login } ...Reacted }"
    };
}

macro_rules! issue_fields {
    () => {
        concat!(
            "fragment IssueFields on Issue { id number title body state stateReason url locked ",
            "author { login } repository { databaseId nameWithOwner } milestone { title } ",
            "labels(first: 100) { nodes { name color } } assignees(first: 20) { nodes { login } } ",
            "timelineItems(itemTypes: [TRANSFERRED_EVENT], last: 1) { nodes { ... on TransferredEvent { fromRepository { databaseId } } } } ",
            "...Reacted comments(first: 100) { ",
            comment_fields!(),
            " } }"
        )
    };
}

pub const ISSUES: &str = concat!(
    "query($repository: ID!, $since: DateTime, $after: String, $size: Int!) { ",
    "node(id: $repository) { ... on Repository { ",
    "issues(first: $size, after: $after, orderBy: {field: CREATED_AT, direction: ASC}, filterBy: {since: $since}) { ",
    "pageInfo { hasNextPage endCursor } nodes { ...IssueFields } } } } } ",
    issue_fields!(),
    " ",
    reacted!()
);

pub const ISSUE_BY_ID: &str = concat!(
    "query($id: ID!) { node(id: $id) { __typename ...IssueFields } } ",
    issue_fields!(),
    " ",
    reacted!()
);

pub const COMMENTS: &str = concat!(
    "query($id: ID!, $after: String) { node(id: $id) { ... on Issue { comments(first: 100, after: $after) { ",
    comment_fields!(),
    " } } } } ",
    reacted!()
);

pub const LATEST_COMMENTS: &str = concat!(
    "query($id: ID!, $before: String) { node(id: $id) { ... on Issue { comments(last: 100, before: $before) { ",
    "pageInfo { hasPreviousPage startCursor } nodes { id body author { login } ...Reacted }",
    " } } } } ",
    reacted!()
);

pub const ADD_COMMENT: &str = "mutation($subject: ID!, $body: String!) { addComment(input: {subjectId: $subject, body: $body}) { commentEdge { node { id } } } }";

pub const ADD_REACTION: &str = "mutation($subject: ID!, $content: ReactionContent!) { addReaction(input: {subjectId: $subject, content: $content}) { reaction { content } } }";

pub const REMOVE_REACTION: &str = "mutation($subject: ID!, $content: ReactionContent!) { removeReaction(input: {subjectId: $subject, content: $content}) { reaction { content } } }";

pub const REPOSITORIES_OF: &str =
    "query($ids: [ID!]!) { nodes(ids: $ids) { ... on Issue { id repository { databaseId } } } }";
