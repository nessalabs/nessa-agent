use super::graph_queries::{
    ADD_COMMENT, ADD_REACTION, ISSUES, ISSUE_BY_ID, REMOVE_REACTION, REPOSITORIES_OF,
};
use crate::application::ports::{
    GithubIssues, IssuePage, Repository, Upstream, Whereabouts, NODES_PER_ASK,
};
use crate::application::sign_in::{Generation, SignInStore};
use crate::domain::issue::{GithubIssue, IssueComment, IssueState, Label, ReactionCount};
use crate::domain::reaction::Reaction;
use async_trait::async_trait;
use nessa_gateway::github::application::{
    refreshed, ApiFailure, GithubApi, GithubBody, GithubReadFailure, GithubResponse,
};
use nessa_gateway::github::domain::{rfc3339, AccessToken, GithubReadKind, GithubRepository};
use serde_json::{json, Value};
use std::sync::Arc;

const PAGE_SIZE: u64 = 10;
const COMMENT_WINDOWS: [u64; 3] = [100, 10, 0];

pub struct GraphGithub {
    api: Arc<dyn GithubApi>,
    sign_ins: Arc<dyn SignInStore>,
}

enum Request<'a> {
    Graph(&'static str, &'a Value),
    Repository(&'a GithubRepository, GithubReadKind),
}

impl GraphGithub {
    pub fn new(api: Arc<dyn GithubApi>, sign_ins: Arc<dyn SignInStore>) -> Self {
        Self { api, sign_ins }
    }

    async fn send(&self, token: &AccessToken, request: &Request<'_>) -> GithubResponse {
        match request {
            Request::Graph(document, variables) => {
                self.api
                    .graphql(token, document, (*variables).clone())
                    .await
            }
            Request::Repository(address, kind) => {
                self.api.read_repository(token, address, *kind, None).await
            }
        }
    }

    async fn authorized(
        &self,
        at: Generation,
        request: Request<'_>,
    ) -> Result<GithubResponse, Upstream> {
        let state = self.sign_ins.load().map_err(|_| Upstream::Unavailable)?;
        if state.generation != at {
            return Err(Upstream::Revoked);
        }
        let sign_in = state.sign_in.ok_or(Upstream::Revoked)?;
        let response = self.send(&sign_in.token, &request).await;
        if response.body != Err(GithubReadFailure::Unauthorized) {
            return Ok(response);
        }
        let Some(refresh_token) = sign_in.refresh_token.as_ref() else {
            return Ok(response);
        };
        let tokens = match self.api.refresh_token(refresh_token).await {
            Ok(tokens) => tokens,
            Err(ApiFailure::Rejected | ApiFailure::Unauthorized) => return Err(Upstream::Revoked),
            Err(ApiFailure::Unreachable | ApiFailure::Malformed | ApiFailure::TooLarge) => {
                return Err(Upstream::Unavailable)
            }
        };
        let renewed = refreshed(&sign_in, tokens);
        let current = self
            .sign_ins
            .refresh(at, &sign_in, &renewed)
            .map_err(|_| Upstream::Unavailable)?
            .ok_or(Upstream::Revoked)?;
        Ok(self.send(&current.token, &request).await)
    }

    async fn graph(
        &self,
        at: Generation,
        document: &'static str,
        variables: Value,
    ) -> Result<Graph, Upstream> {
        graph(
            self.authorized(at, Request::Graph(document, &variables))
                .await?,
        )
    }

    async fn windowed(
        &self,
        at: Generation,
        document: &'static str,
        variables: Value,
        windows: &[u64],
    ) -> Result<Graph, Upstream> {
        for comments in windows {
            let mut variables = variables.clone();
            variables["comments"] = json!(comments);
            let response = self
                .authorized(at, Request::Graph(document, &variables))
                .await?;
            if response.body != Err(GithubReadFailure::TooLarge) {
                return graph(response);
            }
        }
        Err(Upstream::Unavailable)
    }
}

#[async_trait]
impl GithubIssues for GraphGithub {
    fn authority(&self) -> Result<Generation, Upstream> {
        let state = self.sign_ins.load().map_err(|_| Upstream::Unavailable)?;
        state
            .sign_in
            .map(|_| state.generation)
            .ok_or(Upstream::Revoked)
    }

    async fn repository(&self, at: Generation, id: u64) -> Result<Repository, Upstream> {
        let address = GithubRepository::by_id(id).map_err(|_| Upstream::Revoked)?;
        let response = self
            .authorized(
                at,
                Request::Repository(&address, GithubReadKind::Repository),
            )
            .await?;
        repository(id, &fresh(response)?.0)
    }

    async fn issues(
        &self,
        at: Generation,
        repository: &Repository,
        since: Option<i64>,
        after: Option<&str>,
    ) -> Result<IssuePage, Upstream> {
        let since = since
            .map(|s| rfc3339(s).ok_or(Upstream::Unavailable))
            .transpose()?;
        let mut size = PAGE_SIZE;
        let graph = loop {
            let variables = json!({"repository": repository.node, "since": since, "after": after, "size": size});
            let windows = if size > 1 {
                &COMMENT_WINDOWS[..1]
            } else {
                &COMMENT_WINDOWS[..]
            };
            match self.windowed(at, ISSUES, variables, windows).await {
                Err(Upstream::Unavailable) if size > 1 => size = 1,
                other => break other?,
            }
        };
        let server_time = graph.date.ok_or(Upstream::Unavailable)?;
        let data = graph.data(Upstream::Revoked)?;
        let listing = &data["node"]["issues"];
        let nodes = listing["nodes"].as_array().ok_or(Upstream::Revoked)?;
        let mut issues = Vec::with_capacity(nodes.len());
        for node in nodes {
            issues.push(parse_issue(node).ok_or(Upstream::Unavailable)?);
        }
        let info = &listing["pageInfo"];
        Ok(IssuePage {
            issues,
            end: info["endCursor"].as_str().map(str::to_owned),
            has_next: info["hasNextPage"].as_bool().ok_or(Upstream::Unavailable)?,
            server_time,
        })
    }

    async fn issue(&self, at: Generation, node: &str) -> Result<Option<GithubIssue>, Upstream> {
        let data = self
            .windowed(at, ISSUE_BY_ID, json!({"id": node}), &COMMENT_WINDOWS)
            .await?
            .found()?;
        let Some(node) = data else { return Ok(None) };
        let node = &node["node"];
        if node["__typename"] != "Issue" {
            return Ok(None);
        }
        parse_issue(node).ok_or(Upstream::Unavailable).map(Some)
    }

    async fn repositories_of(
        &self,
        at: Generation,
        nodes: &[String],
    ) -> Result<Vec<Option<u64>>, Upstream> {
        if nodes.is_empty() || nodes.len() > NODES_PER_ASK {
            return Err(Upstream::Unavailable);
        }
        let graph = self
            .graph(at, REPOSITORIES_OF, json!({"ids": nodes}))
            .await?;
        let Some(data) = graph.partial()? else {
            return Ok(vec![None; nodes.len()]);
        };
        let found = data["nodes"].as_array().ok_or(Upstream::Unavailable)?;
        if found.len() != nodes.len() {
            return Err(Upstream::Unavailable);
        }
        Ok(found
            .iter()
            .map(|node| {
                node["repository"]["databaseId"]
                    .as_u64()
                    .filter(|id| *id > 0)
            })
            .collect())
    }

    async fn whereabouts(
        &self,
        at: Generation,
        repository: u64,
        number: u64,
    ) -> Result<Whereabouts, Upstream> {
        let address = GithubRepository::by_id(repository).map_err(|_| Upstream::Unavailable)?;
        let response = self
            .authorized(
                at,
                Request::Repository(&address, GithubReadKind::Issue(number)),
            )
            .await?;
        match whereabouts(response)? {
            Landing::Seen(seen) => Ok(seen),
            Landing::Named {
                owner,
                name,
                number,
            } => {
                let address =
                    GithubRepository::new(&owner, &name).map_err(|_| Upstream::Unavailable)?;
                let response = self
                    .authorized(
                        at,
                        Request::Repository(&address, GithubReadKind::Repository),
                    )
                    .await?;
                let (value, _) = fresh(response)?;
                let repository = value["id"]
                    .as_u64()
                    .filter(|id| *id > 0)
                    .ok_or(Upstream::Unavailable)?;
                Ok(Whereabouts::MovedTo { repository, number })
            }
        }
    }

    async fn add_comment(
        &self,
        at: Generation,
        subject: &str,
        body: &str,
    ) -> Result<String, Upstream> {
        let data = self
            .graph(at, ADD_COMMENT, json!({"subject": subject, "body": body}))
            .await?
            .data(Upstream::Gone)?;
        data["addComment"]["commentEdge"]["node"]["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .ok_or(Upstream::Unavailable)
    }

    async fn set_reaction(
        &self,
        at: Generation,
        subject: &str,
        reaction: Reaction,
        on: bool,
    ) -> Result<(), Upstream> {
        let document = if on { ADD_REACTION } else { REMOVE_REACTION };
        self.graph(
            at,
            document,
            json!({"subject": subject, "content": reaction.content()}),
        )
        .await?
        .data(Upstream::Gone)?;
        Ok(())
    }
}

pub(super) struct Graph {
    envelope: Value,
    date: Option<i64>,
}

impl Graph {
    fn partial(self) -> Result<Option<Value>, Upstream> {
        match self.envelope.get("data") {
            Some(data) if data.is_object() && self.envelope.get("errors").is_some() => {
                let data = data.clone();
                self.found()?;
                Ok(Some(data))
            }
            _ => self.found(),
        }
    }

    fn data(self, missing: Upstream) -> Result<Value, Upstream> {
        self.found()?.ok_or(missing)
    }

    fn found(self) -> Result<Option<Value>, Upstream> {
        let errors = match self.envelope.get("errors") {
            None | Some(Value::Null) => {
                return match self.envelope.get("data") {
                    Some(data) if data.is_object() => Ok(Some(data.clone())),
                    _ => Err(Upstream::Unavailable),
                }
            }
            Some(Value::Array(errors)) if !errors.is_empty() => errors,
            Some(_) => return Err(Upstream::Unavailable),
        };
        let kinds = errors
            .iter()
            .map(|error| error.get("type").and_then(Value::as_str).unwrap_or(""))
            .collect::<Vec<_>>();
        if kinds.contains(&"RATE_LIMITED") {
            return Err(Upstream::RateLimited);
        }
        if kinds
            .iter()
            .all(|kind| matches!(*kind, "NOT_FOUND" | "FORBIDDEN"))
        {
            return Ok(None);
        }
        Err(Upstream::Unavailable)
    }
}

pub(super) fn fresh(response: GithubResponse) -> Result<(Value, Option<i64>), Upstream> {
    match response.body {
        Ok(GithubBody::Fresh { value, .. }) => Ok((value, response.meta.date)),
        Ok(GithubBody::NotModified) => Err(Upstream::Unavailable),
        Err(
            GithubReadFailure::NotFound
            | GithubReadFailure::Unauthorized
            | GithubReadFailure::Forbidden
            | GithubReadFailure::Moved,
        ) => Err(Upstream::Revoked),
        Err(GithubReadFailure::RateLimited) => Err(Upstream::RateLimited),
        Err(_) => Err(Upstream::Unavailable),
    }
}

pub(super) fn graph(response: GithubResponse) -> Result<Graph, Upstream> {
    let (envelope, date) = fresh(response)?;
    Ok(Graph { envelope, date })
}

pub(super) fn whereabouts(response: GithubResponse) -> Result<Landing, Upstream> {
    match response.body {
        Ok(GithubBody::Fresh { .. }) => Ok(Landing::Seen(Whereabouts::Here)),
        Err(GithubReadFailure::Moved) => response
            .meta
            .location
            .as_deref()
            .and_then(moved_to)
            .ok_or(Upstream::Unavailable),
        Err(
            GithubReadFailure::NotFound
            | GithubReadFailure::Forbidden
            | GithubReadFailure::Unauthorized,
        ) => Ok(Landing::Seen(Whereabouts::Gone)),
        Err(GithubReadFailure::RateLimited) => Err(Upstream::RateLimited),
        Ok(GithubBody::NotModified) | Err(_) => Err(Upstream::Unavailable),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Landing {
    Seen(Whereabouts),
    Named {
        owner: String,
        name: String,
        number: u64,
    },
}

fn moved_to(location: &str) -> Option<Landing> {
    let path = location.split(['?', '#']).next()?;
    let mut parts = path.trim_end_matches('/').rsplit('/');
    let number = decimal(parts.next()?)?;
    if parts.next()? != "issues" {
        return None;
    }
    let last = parts.next()?;
    match parts.next()? {
        "repositories" => Some(Landing::Seen(Whereabouts::MovedTo {
            repository: decimal(last)?,
            number,
        })),
        owner if parts.next()? == "repos" => Some(Landing::Named {
            owner: owner.to_owned(),
            name: last.to_owned(),
            number,
        }),
        _ => None,
    }
}

fn decimal(text: &str) -> Option<u64> {
    if text.is_empty() || text.starts_with('0') || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

pub(super) fn repository(id: u64, value: &Value) -> Result<Repository, Upstream> {
    let node = value["node_id"].as_str().filter(|n| !n.is_empty());
    let name = value["full_name"].as_str().filter(|n| n.contains('/'));
    match (value["id"].as_u64(), node, name) {
        (Some(found), Some(node), Some(name)) if found == id => Ok(Repository {
            id,
            node: node.to_owned(),
            name: name.to_owned(),
        }),
        _ => Err(Upstream::Unavailable),
    }
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn login(value: &Value) -> String {
    value["login"].as_str().unwrap_or("ghost").to_owned()
}

fn reactions(value: &Value) -> Option<Vec<ReactionCount>> {
    let mut counts = Vec::new();
    for group in value["reactionGroups"].as_array()? {
        let reaction = Reaction::from_content(group["content"].as_str()?)?;
        counts.push(ReactionCount {
            reaction,
            count: group["reactors"]["totalCount"].as_u64()?,
            mine: group["viewerHasReacted"].as_bool()?,
        });
    }
    counts.sort_by_key(|count| count.reaction);
    Some(counts)
}

fn comment(value: &Value) -> Option<IssueComment> {
    Some(IssueComment {
        id: text(&value["id"]).filter(|id| !id.is_empty())?,
        author: login(&value["author"]),
        body: text(&value["body"])?,
        reactions: reactions(value)?,
    })
}

pub(super) fn parse_issue(value: &Value) -> Option<GithubIssue> {
    let state = match (value["state"].as_str()?, value["stateReason"].as_str()) {
        ("OPEN", _) => IssueState::Open,
        ("CLOSED", Some("NOT_PLANNED")) => IssueState::NotPlanned,
        ("CLOSED", _) => IssueState::Closed,
        _ => return None,
    };
    let comments = value["comments"]["nodes"]
        .as_array()?
        .iter()
        .map(comment)
        .collect::<Option<Vec<_>>>()?;
    let labels = value["labels"]["nodes"]
        .as_array()?
        .iter()
        .map(|label| {
            Some(Label {
                name: text(&label["name"])?,
                color: text(&label["color"])?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let assignees = value["assignees"]["nodes"]
        .as_array()?
        .iter()
        .map(|person| text(&person["login"]))
        .collect::<Option<Vec<_>>>()?;
    Some(GithubIssue {
        handle: text(&value["id"]).filter(|id| !id.is_empty())?,
        node: text(&value["id"]).filter(|id| !id.is_empty())?,
        transferred_from: value["timelineItems"]["nodes"]
            .as_array()
            .and_then(|events| events.last())
            .and_then(|event| event["fromRepository"]["databaseId"].as_u64())
            .filter(|id| *id > 0),
        repository: value["repository"]["databaseId"]
            .as_u64()
            .filter(|id| *id > 0)?,
        repository_name: text(&value["repository"]["nameWithOwner"]).filter(|n| n.contains('/'))?,
        number: value["number"].as_u64().filter(|n| *n > 0)?,
        title: text(&value["title"])?,
        body: text(&value["body"])?,
        state,
        author: login(&value["author"]),
        labels,
        assignees,
        milestone: value["milestone"]["title"].as_str().map(str::to_owned),
        locked: value["locked"].as_bool()?,
        url: text(&value["url"]).filter(|url| url.starts_with("https://"))?,
        reactions: reactions(value)?,
        comments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_gateway::github::application::GithubAnswerMeta;

    fn answer(body: Result<Value, GithubReadFailure>) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta {
                date: Some(1_800_000_000),
                ..GithubAnswerMeta::default()
            },
            body: body.map(|value| GithubBody::Fresh { value, bytes: 0 }),
        }
    }

    fn errors(kinds: &[&str]) -> Result<Option<Value>, Upstream> {
        let errors: Vec<Value> = kinds.iter().map(|kind| json!({"type": kind})).collect();
        graph(answer(Ok(json!({"data": null, "errors": errors}))))?.found()
    }

    #[test]
    fn graphql_errors_are_read_by_their_type() {
        assert_eq!(errors(&["NOT_FOUND"]), Ok(None));
        assert_eq!(errors(&["NOT_FOUND", "FORBIDDEN"]), Ok(None));
        assert_eq!(
            errors(&["FORBIDDEN", "INTERNAL"]),
            Err(Upstream::Unavailable)
        );
        assert_eq!(
            errors(&["RATE_LIMITED", "NOT_FOUND"]),
            Err(Upstream::RateLimited)
        );
        assert_eq!(errors(&["INTERNAL"]), Err(Upstream::Unavailable));
        assert_eq!(errors(&[]), Err(Upstream::Unavailable));
        let data = graph(answer(Ok(json!({"data": {"node": null}})))).unwrap();
        assert_eq!(data.date, Some(1_800_000_000));
        assert_eq!(data.data(Upstream::Gone), Ok(json!({"node": null})));
        assert_eq!(
            graph(answer(Ok(json!({"data": "text"}))))
                .unwrap()
                .data(Upstream::Gone),
            Err(Upstream::Unavailable)
        );
        let missing = json!({"data": null, "errors": [{"type": "FORBIDDEN"}]});
        assert_eq!(
            graph(answer(Ok(missing))).unwrap().data(Upstream::Gone),
            Err(Upstream::Gone)
        );
    }

    #[test]
    fn http_failures_map_to_scope_loss_limits_or_outage() {
        for failure in [
            GithubReadFailure::NotFound,
            GithubReadFailure::Unauthorized,
            GithubReadFailure::Forbidden,
            GithubReadFailure::Moved,
        ] {
            assert_eq!(fresh(answer(Err(failure))).err(), Some(Upstream::Revoked));
        }
        assert_eq!(
            fresh(answer(Err(GithubReadFailure::RateLimited))).err(),
            Some(Upstream::RateLimited)
        );
        assert_eq!(
            fresh(answer(Err(GithubReadFailure::InvalidAnswer))).err(),
            Some(Upstream::Unavailable)
        );
    }

    fn moved(location: Option<&str>) -> GithubResponse {
        let mut response = answer(Err(GithubReadFailure::Moved));
        response.meta.location = location.map(str::to_owned);
        response
    }

    #[test]
    fn a_moved_issue_names_where_it_went() {
        assert_eq!(
            whereabouts(moved(Some(
                "https://api.github.com/repositories/42/issues/7"
            ))),
            Ok(Landing::Seen(Whereabouts::MovedTo {
                repository: 42,
                number: 7
            }))
        );
        assert_eq!(
            whereabouts(moved(Some(
                "https://api.github.com/repos/acme/api/issues/7"
            ))),
            Ok(Landing::Named {
                owner: "acme".into(),
                name: "api".into(),
                number: 7
            })
        );
        for location in [
            None,
            Some("https://api.github.com/repositories/42/pulls/7"),
            Some("https://api.github.com/repositories/042/issues/7"),
            Some("https://api.github.com/repositories/42/issues/"),
            Some("https://api.github.com/acme/api/issues/7"),
        ] {
            assert_eq!(
                whereabouts(moved(location)),
                Err(Upstream::Unavailable),
                "{location:?}"
            );
        }
        assert_eq!(
            whereabouts(answer(Ok(json!({})))),
            Ok(Landing::Seen(Whereabouts::Here))
        );
        assert_eq!(
            whereabouts(answer(Err(GithubReadFailure::NotFound))),
            Ok(Landing::Seen(Whereabouts::Gone))
        );
        assert_eq!(
            whereabouts(answer(Err(GithubReadFailure::RateLimited))),
            Err(Upstream::RateLimited)
        );
    }

    #[test]
    fn a_repository_must_be_the_one_asked_for() {
        let value = json!({"id": 7, "node_id": "R_7", "full_name": "acme/api"});
        assert_eq!(
            repository(7, &value),
            Ok(Repository {
                id: 7,
                node: "R_7".into(),
                name: "acme/api".into()
            })
        );
        assert_eq!(repository(8, &value), Err(Upstream::Unavailable));
        assert_eq!(
            repository(7, &json!({"id": 7, "node_id": "", "full_name": "acme/api"})),
            Err(Upstream::Unavailable)
        );
    }

    fn issue() -> Value {
        json!({
            "id": "I_1", "number": 3, "title": "T", "body": "B",
            "state": "CLOSED", "stateReason": "NOT_PLANNED",
            "url": "https://github.com/acme/api/issues/3", "locked": false,
            "author": null, "repository": {"databaseId": 7, "nameWithOwner": "acme/api"},
            "milestone": {"title": "M1"},
            "labels": {"nodes": [{"name": "bug", "color": "d73a4a"}]},
            "assignees": {"nodes": [{"login": "octo"}]},
            "reactionGroups": [
                {"content": "HEART", "viewerHasReacted": false, "reactors": {"totalCount": 2}},
                {"content": "THUMBS_UP", "viewerHasReacted": true, "reactors": {"totalCount": 1}}
            ],
            "comments": {"pageInfo": {"hasNextPage": false, "endCursor": null},
                         "nodes": [{"id": "IC_1", "body": "c", "author": {"login": "a"}, "reactionGroups": []}]}
        })
    }

    #[test]
    fn an_issue_node_is_read_with_its_state_reactions_and_comments() {
        let parsed = parse_issue(&issue()).unwrap();
        assert_eq!(parsed.state, IssueState::NotPlanned);
        assert_eq!(parsed.author, "ghost");
        assert_eq!(parsed.milestone.as_deref(), Some("M1"));
        assert_eq!(
            parsed
                .reactions
                .iter()
                .map(|r| r.reaction)
                .collect::<Vec<_>>(),
            vec![Reaction::ThumbsUp, Reaction::Heart]
        );
        assert_eq!(parsed.comments[0].id, "IC_1");
        for (field, value) in [
            ("url", json!("http://github.com/x")),
            ("state", json!("MERGED")),
            ("number", json!(0)),
            ("locked", Value::Null),
            (
                "reactionGroups",
                json!([{"content": "PARTY", "viewerHasReacted": true, "reactors": {"totalCount": 1}}]),
            ),
        ] {
            let mut broken = issue();
            broken[field] = value;
            assert!(parse_issue(&broken).is_none(), "{field}");
        }
    }
}
