use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "synthetic-token";
pub const REFRESH: &str = "synthetic-refresh";

#[derive(Clone, Default)]
pub struct Reactions(pub BTreeMap<&'static str, (u64, bool)>);

#[derive(Clone)]
pub struct Comment {
    pub id: String,
    pub author: Option<String>,
    pub body: String,
    pub reactions: Reactions,
}

#[derive(Clone)]
pub struct Issue {
    pub id: String,
    pub from: Option<u64>,
    pub number: u64,
    pub title: String,
    pub body: String,
    pub closed: Option<&'static str>,
    pub updated: i64,
    pub comments: Vec<Comment>,
    pub reactions: Reactions,
}

#[derive(Clone)]
pub struct Repo {
    pub id: u64,
    pub node: String,
    pub name: String,
    pub issues: Vec<Issue>,
    pub readable: bool,
}

#[derive(Default)]
pub struct World {
    pub clock: i64,
    pub moved: BTreeMap<(u64, u64), (u64, u64)>,
    pub repos: Vec<Repo>,
    pub next: u64,
    pub posted: Vec<(String, String)>,
    pub comment_page: usize,
    pub down: bool,
    pub still_listed: Vec<(u64, String)>,
    pub named_redirects: bool,
    pub refreshes: u32,
    pub on_refresh: Option<Box<dyn Fn() + Send>>,
    pub on_read: Option<Box<dyn Fn() + Send>>,
}

pub type Shared = Arc<Mutex<World>>;

const ANSWER_LIMIT: usize = 4 * 1024 * 1024;

impl World {
    pub fn new() -> Self {
        Self {
            clock: 1_800_000_000,
            comment_page: 100,
            ..Self::default()
        }
    }

    pub fn tick(&mut self) -> i64 {
        self.clock += 1;
        self.clock
    }

    pub fn add_repo(&mut self, id: u64, name: &str) {
        self.repos.push(Repo {
            id,
            node: format!("R_{id}"),
            name: name.into(),
            issues: Vec::new(),
            readable: true,
        });
    }

    pub fn add_issue(&mut self, repo: u64, title: &str) -> String {
        let now = self.tick();
        self.next += 1;
        let id = format!("I_{}", self.next);
        let repo = self.repo_mut(repo);
        let number = repo.issues.len() as u64 + 1;
        repo.issues.push(Issue {
            id: id.clone(),
            from: None,
            number,
            title: title.into(),
            body: format!("Body of {title}"),
            closed: None,
            updated: now,
            comments: Vec::new(),
            reactions: Reactions::default(),
        });
        id
    }

    pub fn add_comment(&mut self, issue: &str, body: &str) -> String {
        let now = self.tick();
        self.next += 1;
        let id = format!("IC_{}", self.next);
        let found = self.issue_mut(issue).expect("issue");
        found.comments.push(Comment {
            id: id.clone(),
            author: Some("reader".into()),
            body: body.into(),
            reactions: Reactions::default(),
        });
        found.updated = now;
        id
    }

    pub fn edit(&mut self, issue: &str, title: &str) {
        let now = self.tick();
        let found = self.issue_mut(issue).expect("issue");
        found.title = title.into();
        found.updated = now;
    }

    pub fn delete(&mut self, issue: &str) {
        for repo in &mut self.repos {
            repo.issues.retain(|candidate| candidate.id != issue);
        }
    }

    pub fn transfer(&mut self, issue: &str, to: u64) -> String {
        let now = self.tick();
        let mut moved = None;
        for repo in &mut self.repos {
            if let Some(at) = repo.issues.iter().position(|c| c.id == issue) {
                moved = Some((repo.id, repo.issues.remove(at)));
            }
        }
        let (from, mut moved) = moved.expect("issue");
        let old = moved.number;
        self.next += 1;
        moved.id = format!("I_{}", self.next);
        moved.from = Some(from);
        moved.updated = now;
        let id = moved.id.clone();
        let repo = self.repo_mut(to);
        let number = repo.issues.iter().map(|i| i.number).max().unwrap_or(0) + 1;
        moved.number = number;
        repo.issues.push(moved);
        self.moved.insert((from, old), (to, number));
        id
    }

    pub fn repo_mut(&mut self, id: u64) -> &mut Repo {
        self.repos.iter_mut().find(|r| r.id == id).expect("repo")
    }

    fn issue_mut(&mut self, id: &str) -> Option<&mut Issue> {
        self.repos
            .iter_mut()
            .flat_map(|r| r.issues.iter_mut())
            .find(|i| i.id == id)
    }

    fn find(&self, id: &str) -> Option<(&Repo, &Issue)> {
        self.repos
            .iter()
            .filter(|r| r.readable)
            .flat_map(|r| r.issues.iter().map(move |i| (r, i)))
            .find(|(_, i)| i.id == id)
    }

    fn react(&mut self, subject: &str, content: &'static str, on: bool) -> bool {
        let now = self.tick();
        for repo in self.repos.iter_mut().filter(|r| r.readable) {
            for issue in &mut repo.issues {
                let target = if issue.id == subject {
                    Some(&mut issue.reactions)
                } else {
                    issue
                        .comments
                        .iter_mut()
                        .find(|c| c.id == subject)
                        .map(|c| &mut c.reactions)
                };
                if let Some(reactions) = target {
                    let entry = reactions.0.entry(content).or_insert((0, false));
                    if entry.1 != on {
                        entry.1 = on;
                        entry.0 = if on { entry.0 + 1 } else { entry.0 - 1 };
                        issue.updated = now;
                    }
                    return true;
                }
            }
        }
        false
    }
}

fn groups(reactions: &Reactions) -> Value {
    Value::Array(
        reactions
            .0
            .iter()
            .map(|(content, (count, mine))| {
                json!({"content": content, "viewerHasReacted": mine, "reactors": {"totalCount": count}})
            })
            .collect(),
    )
}

fn latest_comments(issue: &Issue, size: usize) -> Value {
    let from = issue.comments.len().saturating_sub(size);
    comment_page(issue, from, size)
}

fn comment_page(issue: &Issue, from: usize, size: usize) -> Value {
    let nodes: Vec<Value> = issue
        .comments
        .iter()
        .skip(from)
        .take(size)
        .map(|c| {
            json!({"id": c.id, "body": c.body,
                   "author": c.author.as_ref().map(|login| json!({"login": login})),
                   "reactionGroups": groups(&c.reactions)})
        })
        .collect();
    let end = from + nodes.len();
    json!({"pageInfo": {"hasNextPage": end < issue.comments.len(), "endCursor": end.to_string()},
           "nodes": nodes})
}

fn issue_node(world: &World, repo: &Repo, issue: &Issue, comments: usize) -> Value {
    let (state, reason) = match issue.closed {
        None => ("OPEN", Value::Null),
        Some(reason) => ("CLOSED", json!(reason)),
    };
    json!({
        "__typename": "Issue",
        "id": issue.id, "number": issue.number, "title": issue.title, "body": issue.body,
        "state": state, "stateReason": reason,
        "url": format!("https://github.com/{}/issues/{}", repo.name, issue.number),
        "locked": false, "author": {"login": "octo"},
        "repository": {"databaseId": repo.id, "nameWithOwner": repo.name},
        "milestone": null,
        "labels": {"nodes": [{"name": "bug", "color": "d73a4a"}]},
        "assignees": {"nodes": []},
        "reactionGroups": groups(&issue.reactions),
        "timelineItems": {"nodes": issue.from.map(|from| json!({"fromRepository": {"databaseId": from}})).into_iter().collect::<Vec<_>>()},
        "comments": latest_comments(issue, comments.min(world.comment_page)),
    })
}

fn date(clock: i64) -> HeaderValue {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(clock as u64);
    HeaderValue::from_str(&httpdate::fmt_http_date(time)).unwrap()
}

fn answer(world: &World, status: StatusCode, body: Value) -> Response {
    let mut response = (status, Json(body)).into_response();
    response.headers_mut().insert("date", date(world.clock));
    response
}

fn signed_in(headers: &HeaderMap) -> bool {
    headers.get("authorization").and_then(|v| v.to_str().ok()) == Some(&format!("Bearer {TOKEN}"))
}

async fn repository(
    State(world): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let world = world.lock().unwrap();
    if world.down {
        return answer(&world, StatusCode::BAD_GATEWAY, json!({}));
    }
    if !signed_in(&headers) {
        return answer(
            &world,
            StatusCode::UNAUTHORIZED,
            json!({"message": "Bad credentials"}),
        );
    }
    match world.repos.iter().find(|r| r.id == id && r.readable) {
        Some(repo) => answer(
            &world,
            StatusCode::OK,
            json!({"id": repo.id, "node_id": repo.node, "full_name": repo.name, "private": true}),
        ),
        None => answer(
            &world,
            StatusCode::NOT_FOUND,
            json!({"message": "Not Found"}),
        ),
    }
}

async fn repository_named(
    State(world): State<Shared>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
) -> Response {
    let id = world
        .lock()
        .unwrap()
        .repos
        .iter()
        .find(|r| r.name == format!("{owner}/{name}"))
        .map(|r| r.id);
    match id {
        Some(id) => repository(State(world), headers, Path(id)).await,
        None => {
            let world = world.lock().unwrap();
            answer(
                &world,
                StatusCode::NOT_FOUND,
                json!({"message": "Not Found"}),
            )
        }
    }
}

fn not_found() -> Value {
    json!({"data": {"node": null}, "errors": [{"type": "NOT_FOUND", "message": "Could not resolve to a node"}]})
}

async fn graphql(
    State(world): State<Shared>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Response {
    let mut world = world.lock().unwrap();
    if world.down {
        return answer(&world, StatusCode::BAD_GATEWAY, json!({}));
    }
    if !signed_in(&headers) {
        return answer(
            &world,
            StatusCode::UNAUTHORIZED,
            json!({"message": "Bad credentials"}),
        );
    }
    let query = request["query"].as_str().unwrap_or("");
    let variables = &request["variables"];
    if !query.contains("mutation") {
        if let Some(hook) = world.on_read.as_ref() {
            hook();
        }
    }
    let comments = variables["comments"].as_u64().unwrap_or(0) as usize;
    let body = if query.contains("addComment(") {
        let subject = variables["subject"].as_str().unwrap_or("").to_owned();
        let text = variables["body"].as_str().unwrap_or("").to_owned();
        if world.find(&subject).is_none() {
            not_found()
        } else {
            let id = world.add_comment(&subject, &text);
            world.posted.push((subject, text));
            json!({"data": {"addComment": {"commentEdge": {"node": {"id": id}}}}})
        }
    } else if query.contains("addReaction(") || query.contains("removeReaction(") {
        let subject = variables["subject"].as_str().unwrap_or("").to_owned();
        let content: &'static str = match variables["content"].as_str().unwrap_or("") {
            "THUMBS_UP" => "THUMBS_UP",
            "THUMBS_DOWN" => "THUMBS_DOWN",
            "LAUGH" => "LAUGH",
            "HOORAY" => "HOORAY",
            "CONFUSED" => "CONFUSED",
            "HEART" => "HEART",
            "ROCKET" => "ROCKET",
            "EYES" => "EYES",
            _ => {
                return answer(
                    &world,
                    StatusCode::OK,
                    json!({"errors": [{"type": "INVALID"}]}),
                )
            }
        };
        let on = query.contains("addReaction(");
        if world.react(&subject, content, on) {
            json!({"data": {"reaction": {"reaction": {"content": content}}}})
        } else {
            not_found()
        }
    } else if query.contains("issues(first") {
        let node = variables["repository"].as_str().unwrap_or("");
        let since = variables["since"].as_str().and_then(time_from);
        let after: usize = variables["after"]
            .as_str()
            .and_then(|a| a.parse().ok())
            .unwrap_or(0);
        let size = variables["size"].as_u64().unwrap_or(10) as usize;
        match world.repos.iter().find(|r| r.node == node && r.readable) {
            None => not_found(),
            Some(repo) => {
                let listed: Vec<&Issue> = repo
                    .issues
                    .iter()
                    .filter(|i| since.is_none_or(|since| i.updated >= since))
                    .collect();
                let mut nodes: Vec<Value> = listed
                    .iter()
                    .map(|i| issue_node(&world, repo, i, comments))
                    .collect();
                for (_, id) in world.still_listed.iter().filter(|(at, _)| *at == repo.id) {
                    if let Some((elsewhere, issue)) = world.find(id) {
                        nodes.push(issue_node(&world, elsewhere, issue, comments));
                    }
                }
                let total = nodes.len();
                let page: Vec<Value> = nodes.into_iter().skip(after).take(size).collect();
                let end = after + page.len();
                json!({"data": {"node": {"issues": {
                    "pageInfo": {"hasNextPage": end < total, "endCursor": end.to_string()},
                    "nodes": page}}}})
            }
        }
    } else if query.contains("nodes(ids:") {
        let found: Vec<Value> = variables["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|id| match world.find(id.as_str().unwrap_or("")) {
                Some((repo, issue)) => {
                    json!({"id": issue.id, "repository": {"databaseId": repo.id}})
                }
                None => Value::Null,
            })
            .collect();
        if found.iter().any(Value::is_null) {
            json!({"data": {"nodes": found}, "errors": [{"type": "NOT_FOUND", "message": "Could not resolve to a node"}]})
        } else {
            json!({"data": {"nodes": found}})
        }
    } else if query.contains("__typename") {
        let id = variables["id"].as_str().unwrap_or("");
        match world.find(id) {
            None => not_found(),
            Some((repo, issue)) => {
                json!({"data": {"node": issue_node(&world, repo, issue, comments)}})
            }
        }
    } else {
        json!({"errors": [{"type": "UNKNOWN_QUERY"}]})
    };
    if serde_json::to_vec(&body).map_or(0, |b| b.len()) > ANSWER_LIMIT {
        return answer(
            &world,
            StatusCode::OK,
            json!({"padding": "x".repeat(ANSWER_LIMIT)}),
        );
    }
    answer(&world, StatusCode::OK, body)
}

fn time_from(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 20 || bytes[19] != b'Z' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

async fn refresh(State(world): State<Shared>, body: String) -> Response {
    let mut world = world.lock().unwrap();
    if body.contains("grant_type=refresh_token")
        && body.contains(&format!("refresh_token={REFRESH}"))
    {
        world.refreshes += 1;
        if let Some(hook) = world.on_refresh.as_ref() {
            hook();
        }
        answer(
            &world,
            StatusCode::OK,
            json!({"access_token": TOKEN, "token_type": "bearer"}),
        )
    } else {
        answer(
            &world,
            StatusCode::OK,
            json!({"error": "bad_refresh_token"}),
        )
    }
}

async fn issue_by_number(
    State(world): State<Shared>,
    headers: HeaderMap,
    Path((id, number)): Path<(u64, u64)>,
) -> Response {
    let world = world.lock().unwrap();
    if !signed_in(&headers) {
        return answer(&world, StatusCode::UNAUTHORIZED, json!({}));
    }
    if let Some((to, moved)) = world.moved.get(&(id, number)) {
        let mut response = answer(&world, StatusCode::MOVED_PERMANENTLY, json!({}));
        response.headers_mut().insert(
            "location",
            HeaderValue::from_str(&if world.named_redirects {
                let name = &world.repos.iter().find(|r| r.id == *to).unwrap().name;
                format!("https://api.github.com/repos/{name}/issues/{moved}")
            } else {
                format!("https://api.github.com/repositories/{to}/issues/{moved}")
            })
            .unwrap(),
        );
        return response;
    }
    let found = world
        .repos
        .iter()
        .find(|r| r.id == id && r.readable)
        .and_then(|r| r.issues.iter().find(|i| i.number == number));
    match found {
        Some(issue) => answer(
            &world,
            StatusCode::OK,
            json!({"node_id": issue.id, "number": issue.number}),
        ),
        None => answer(
            &world,
            StatusCode::NOT_FOUND,
            json!({"message": "Not Found"}),
        ),
    }
}

pub async fn start(world: Shared) -> String {
    let app = Router::new()
        .route("/repositories/{id}", get(repository))
        .route("/repos/{owner}/{name}", get(repository_named))
        .route("/repositories/{id}/issues/{number}", get(issue_by_number))
        .route("/graphql", post(graphql))
        .route("/login/oauth/access_token", post(refresh))
        .with_state(world);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let base = format!("http://{address}/");
    json!({"clientId": "Iv1.synthetic", "slug": "nessa-synthetic", "webUrl": base, "apiUrl": base})
        .to_string()
}
