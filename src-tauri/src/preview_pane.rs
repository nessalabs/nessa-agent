use crate::composition::BrowserDeps;
use crate::platform::Host;
use base64::Engine;
use lifecycle::{Children, NativeBrowser};
#[cfg(unix)]
use nessa_browser_contracts::BRIDGE_ANSWER_WAIT;
use profile::{refusal_code, refusal_message, ProfileRefusal};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::Instant;
#[cfg(unix)]
mod bridge;
mod capture;
mod content_process;
mod cookie_helper;
mod download;
mod enforce;
mod enterprise;
mod everyday;
mod infrastructure;
mod lifecycle;
mod memory;
mod page_color;
mod point;
#[cfg(target_os = "macos")]
mod pointer;
mod popup;
mod profile;
mod snapshot;
mod swipe;
mod waker;
use content_process::ContentProcess;
use tauri::{Url, WebviewWindow};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    Rect, WebView, WebViewBuilder,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::Browser;
#[cfg(not(target_os = "linux"))]
type Browser = WebView;

enum Pending {
    Probe(tokio::sync::mpsc::Receiver<String>),
    Picture(tokio::sync::mpsc::Receiver<String>),
    Point(point::Asked),
}

type Reply = (Option<Page>, Option<Pending>);

enum Request {
    Apply(
        Box<WebviewWindow>,
        String,
        Action,
        tokio::sync::oneshot::Sender<Result<Reply, String>>,
    ),
    Clear,
    UseProfile(PathBuf),
    Profile(ProfileQuery, tokio::sync::oneshot::Sender<ProfileAnswer>),
    Everyday(
        everyday::EverydayQuery,
        tokio::sync::oneshot::Sender<everyday::EverydayAnswer>,
    ),
    Page {
        key: String,
        page: String,
        body: String,
    },
    Menu(String),
    Note {
        key: String,
        url: String,
        title: String,
    },
    TopStrip {
        key: String,
        url: String,
        reply: tokio::sync::oneshot::Sender<Option<tokio::sync::mpsc::Receiver<String>>>,
    },
    PageCame(String),
    PageLoaded(String),
    Refused(String),
    #[cfg_attr(not(unix), allow(dead_code))]
    Agent {
        line: String,
        arrived: Instant,
        reply: std::sync::mpsc::Sender<String>,
        app: tauri::AppHandle,
    },
    AgentScript {
        ticket: u64,
        raw: String,
    },
    AgentPicture {
        ticket: u64,
        url: Option<String>,
    },
    #[cfg_attr(not(unix), allow(dead_code))]
    AgentAck {
        line: String,
    },
    SwipeAsk(nessa_browser_contracts::everyday::Ask),
    SwipeAnswer {
        gesture: u64,
        raw: String,
    },
    HelperDone {
        run: nessa_browser_policy::RunId,
        output: Result<zeroize::Zeroizing<Vec<u8>>, nessa_browser_policy::RunFault>,
    },
    #[cfg_attr(not(unix), allow(dead_code))]
    AgentCancel {
        line: String,
    },
    AgentEffect {
        ticket: u64,
        raw: String,
        navigate: bool,
    },
    Describe {
        query: nessa_browser_desk::DescribeQuery,
        reply: tokio::sync::oneshot::Sender<nessa_browser_desk::DescribeAnswer>,
        app: tauri::AppHandle,
    },
    Described {
        run: Box<nessa_browser_desk::DescribeRun>,
        raw: String,
        reply: tokio::sync::oneshot::Sender<nessa_browser_desk::DescribeAnswer>,
    },
}

type Wake = Box<dyn Fn() + Send + Sync>;

#[derive(Clone)]
pub struct BrowserCommands {
    requests: mpsc::Sender<Request>,
    wake: Arc<OnceLock<Wake>>,
}
pub struct BrowserLoop {
    requests: mpsc::Receiver<Request>,
    children: Children<WryBrowser>,
    agent: nessa_browser_desk::AgentDesk,
    commands: BrowserCommands,
    pending: std::collections::HashMap<u64, std::sync::mpsc::Sender<String>>,
}

pub fn compose(host: &'static dyn Host) -> (BrowserCommands, BrowserLoop) {
    let (sender, requests) = mpsc::channel();
    let commands = BrowserCommands {
        requests: sender,
        wake: Arc::new(OnceLock::new()),
    };
    (
        commands.clone(),
        BrowserLoop {
            requests,
            children: Children::new(WryBrowser::new(host, commands.clone())),
            agent: nessa_browser_desk::AgentDesk::new(),
            commands,
            pending: std::collections::HashMap::new(),
        },
    )
}

impl BrowserCommands {
    pub fn clear(&self) {
        self.enqueue(Request::Clear);
    }

    pub fn use_profile(&self, root: PathBuf) {
        self.enqueue(Request::UseProfile(root));
    }

    fn page(&self, key: String, page: String, body: String) {
        self.enqueue(Request::Page { key, page, body });
    }

    fn menu(&self, id: String) {
        self.enqueue(Request::Menu(id));
    }

    fn note(&self, key: String, url: String, title: String) {
        self.enqueue(Request::Note { key, url, title });
    }

    fn enqueue(&self, request: Request) {
        if self.requests.send(request).is_ok() {
            if let Some(wake) = self.wake.get() {
                wake();
            }
        }
    }

    fn wake_with(&self, wake: impl Fn() + Send + Sync + 'static) {
        let _ = self.wake.set(Box::new(wake));
    }

    #[cfg(unix)]
    fn ask(&self, line: &str, arrived: Instant, app: tauri::AppHandle) -> Option<String> {
        let (reply, received) = std::sync::mpsc::channel();
        self.enqueue(Request::Agent {
            line: line.to_owned(),
            arrived,
            reply,
            app,
        });
        match received.recv_timeout(BRIDGE_ANSWER_WAIT) {
            Ok(line) => Some(line),
            Err(_) => {
                drop(received);
                None
            }
        }
    }

    #[cfg(unix)]
    fn ack(&self, line: &str) {
        self.enqueue(Request::AgentAck {
            line: line.to_owned(),
        });
    }

    #[cfg(unix)]
    fn cancel(&self, line: &str) {
        self.enqueue(Request::AgentCancel {
            line: line.to_owned(),
        });
    }
}

pub fn listen(app: tauri::AppHandle, commands: BrowserCommands) {
    match waker::from_any_thread(app.clone()) {
        Ok(wake) => commands.wake_with(wake),
        Err(error) => tracing::error!(
            target: "nessa.browser",
            %error,
            "browser requests wait for the next event: nothing can wake the main thread"
        ),
    }
    #[cfg(unix)]
    {
        let folder = tauri::Manager::try_state::<BrowserDeps>(&app)
            .and_then(|deps| deps.gateway_folder.clone());
        match folder {
            Some(folder) => bridge::serve(app, commands, &folder),
            None => tracing::warn!(
                target: "nessa.browser",
                "agents cannot use the browser: the gateway's folder is not known"
            ),
        }
    }
}

impl BrowserLoop {
    pub fn drain(&mut self) {
        while let Ok(request) = self.requests.try_recv() {
            match request {
                Request::Apply(window, key, action, reply) => {
                    if let Action::Publish { scope, tabs } = &action {
                        let values = tabs
                            .iter()
                            .map(|tab| {
                                serde_json::json!({
                                    "id": tab.id,
                                    "title": tab.title,
                                    "url": tab.url,
                                    "front": tab.front,
                                    "private": tab.private,
                                })
                            })
                            .collect();
                        self.agent.publish(scope, values);
                        let _ = reply.send(Ok((None, None)));
                        continue;
                    }
                    if let Action::Show { tab: Some(tab), .. } = &action {
                        self.agent.note_show(&key, tab);
                    }
                    if let Action::Adopt { tab } = &action {
                        self.adopt(&key, tab);
                    }
                    if matches!(action, Action::Close) {
                        self.agent.note_close(&key);
                    }
                    let visit = match &action {
                        Action::Show { url, .. } | Action::Navigate { url } => Some(url.clone()),
                        _ => None,
                    };
                    let of_popup = action.is_a_popups();
                    let result = self.children.apply(&window, key.clone(), action);
                    if result.is_ok() && !of_popup {
                        if let Some(url) = visit {
                            self.note(&key, &url, "");
                        }
                        if let Ok((Some(page), _)) = &result {
                            let title = page.title.clone().unwrap_or_default();
                            let url = page.url.clone();
                            self.note(&key, &url, &title);
                        }
                    }
                    let _ = reply.send(result);
                }
                Request::Clear => self.clear(),
                Request::UseProfile(root) => {
                    self.agent.set_policy(enforce::agent_policy(&root));
                    self.children.backend_mut().use_root(root);
                }
                Request::Profile(query, reply) => {
                    let wiped = matches!(query, ProfileQuery::SignOut);
                    let answer = self.answer(query);
                    if wiped {
                        match self.children.backend().profile_root() {
                            Some(root) => self.agent.set_policy(enforce::agent_policy(&root)),
                            None => self.agent.set_policy(None),
                        }
                    }
                    let _ = reply.send(answer);
                }
                Request::Everyday(query, reply) => {
                    let _ = reply.send(self.everyday(query));
                }
                Request::Page { key, page, body } => self.page(&key, &page, &body),
                Request::Menu(id) => self.menu(&id),
                Request::Note { key, url, title } => {
                    if let Some(child) = self.children.child_mut(&key) {
                        child.note_visit(&url, &title);
                    }
                }
                Request::TopStrip { key, url, reply } => {
                    let strip = self.children.with_view(&key, |child| {
                        let same = current_url(&child.view).is_ok_and(|live| live == url);
                        same.then(|| snapshot::top_color(&child.view)).flatten()
                    });
                    let _ = reply.send(strip.flatten());
                }
                Request::PageCame(key) => {
                    self.children.with_view(&key, BrowserChild::page_came);
                }
                Request::PageLoaded(key) => {
                    self.children.with_view(&key, BrowserChild::page_painted);
                }
                Request::Refused(key) => {
                    self.children
                        .with_view(&key, |child| child.popups.tell_refused());
                }
                Request::Agent {
                    line,
                    arrived,
                    reply,
                    app,
                } => self.agent_request(&line, arrived, reply, app),
                Request::AgentScript { ticket, raw } => {
                    let current = self
                        .agent
                        .ticket_tab(ticket)
                        .and_then(|tab| self.published_now(tab));
                    let line = self.agent.complete_read(ticket, &raw, current.as_ref());
                    self.deliver(ticket, line);
                }
                Request::AgentPicture { ticket, url } => {
                    let current = self
                        .agent
                        .ticket_tab(ticket)
                        .and_then(|tab| self.published_now(tab));
                    let bytes = url.as_deref().and_then(decode_picture).unwrap_or_default();
                    let line = self.agent.complete_shot(ticket, &bytes, current.as_ref());
                    self.deliver(ticket, line);
                }
                Request::Describe { query, reply, app } => self.describe(&app, &query, reply),
                Request::Described { run, raw, reply } => {
                    let _ = reply.send(self.agent.described(&run, &raw));
                }
                Request::SwipeAsk(ask) => self.ask_page(&ask),
                Request::SwipeAnswer { gesture, raw } => {
                    self.children.backend().swipes.answered(gesture, &raw);
                }
                Request::AgentAck { line } => self.agent.ack(&line),
                Request::HelperDone { run, output } => self.helper_done(run, output),
                Request::AgentCancel { line } => self.agent.abandon(&line),
                Request::AgentEffect {
                    ticket,
                    raw,
                    navigate,
                } => {
                    let current = self
                        .agent
                        .ticket_tab(ticket)
                        .and_then(|tab| self.published_now(tab));
                    let line = if navigate {
                        self.agent.complete_navigate(ticket, &raw)
                    } else {
                        self.agent.complete_act(ticket, &raw, current.as_ref())
                    };
                    self.deliver(ticket, line);
                }
            }
        }
    }

    fn ask_page(&self, ask: &nessa_browser_contracts::everyday::Ask) {
        let commands = self.commands.clone();
        let gesture = ask.gesture;
        let started = self.children.with_view(&ask.key, |child| {
            let app = tauri::Manager::app_handle(&child.window).clone();
            child.view.evaluate_script_in_world_with_callback(
                nessa_browser_desk::read_world(),
                &swipe::ask_script(ask),
                move |raw| {
                    let commands = commands.clone();
                    let _ = app.run_on_main_thread(move || {
                        commands.enqueue(Request::SwipeAnswer { gesture, raw });
                    });
                },
            )
        });
        if started.and_then(Result::ok).is_none() {
            self.children.backend().swipes.answered(gesture, "");
        }
    }

    fn describe(
        &mut self,
        app: &tauri::AppHandle,
        query: &nessa_browser_desk::DescribeQuery,
        reply: tokio::sync::oneshot::Sender<nessa_browser_desk::DescribeAnswer>,
    ) {
        let run = match self.agent.describe_run(query) {
            Some(nessa_browser_desk::DescribeStep::Run(run)) => run,
            Some(nessa_browser_desk::DescribeStep::Replay(answer)) => {
                let _ = reply.send(answer);
                return;
            }
            None => {
                let _ = reply.send(nessa_browser_desk::DescribeAnswer::Unavailable);
                return;
            }
        };
        let private = self
            .children
            .with_view(&run.key, |view| view.private)
            .unwrap_or(true);
        if private {
            let _ = reply.send(nessa_browser_desk::DescribeAnswer::Unavailable);
            return;
        }
        let commands = self.commands.clone();
        let app = app.clone();
        let key = run.key.clone();
        let script = run.script.clone();
        let reply = std::sync::Arc::new(std::sync::Mutex::new(Some(reply)));
        let held = std::sync::Arc::clone(&reply);
        let run = std::sync::Arc::new(std::sync::Mutex::new(Some(Box::new(run))));
        let started = self.children.with_view(&key, move |view| {
            view.view.evaluate_script_in_world_with_callback(
                nessa_browser_desk::read_world(),
                &script,
                move |raw| {
                    let reply = held.lock().ok().and_then(|mut reply| reply.take());
                    let run = run.lock().ok().and_then(|mut run| run.take());
                    if let (Some(reply), Some(run)) = (reply, run) {
                        let _ = app.run_on_main_thread(move || {
                            commands.enqueue(Request::Described { run, raw, reply });
                        });
                    }
                },
            )
        });
        if started.and_then(Result::ok).is_none() {
            if let Some(reply) = reply.lock().ok().and_then(|mut reply| reply.take()) {
                let _ = reply.send(nessa_browser_desk::DescribeAnswer::Unavailable);
            }
        }
    }

    fn agent_request(
        &mut self,
        line: &str,
        arrived: Instant,
        reply: std::sync::mpsc::Sender<String>,
        app: tauri::AppHandle,
    ) {
        let facts = self.tab_facts();
        let arrival = nessa_browser_desk::Arrival {
            waited: nessa_timer::clock::os::now().saturating_duration_since(arrived),
            wall: nessa_timer::clock::wall_now(),
        };
        let decision = self.agent.handle(line, arrival, |tab| {
            facts
                .get(&tab)
                .cloned()
                .unwrap_or(nessa_browser_desk::TabFacts {
                    live: false,
                    site: None,
                    private: false,
                })
        });
        match decision {
            nessa_browser_desk::Decision::Line(text) => {
                let _ = reply.send(text);
            }
            nessa_browser_desk::Decision::Extract {
                key,
                script,
                ticket,
            } => {
                self.pending.insert(ticket, reply);
                self.start_read(&app, &key, &script, ticket);
            }
            nessa_browser_desk::Decision::Shoot { key, ticket } => {
                self.pending.insert(ticket, reply);
                self.start_shot(&app, &key, ticket);
            }
            nessa_browser_desk::Decision::Navigate { key, url, ticket } => {
                self.pending.insert(ticket, reply);
                self.start_navigate(&app, &key, &url, ticket);
            }
            nessa_browser_desk::Decision::Act {
                key,
                script,
                ticket,
            } => {
                self.pending.insert(ticket, reply);
                self.start_act(&app, &key, &script, ticket);
            }
        }
    }

    fn start_navigate(&mut self, app: &tauri::AppHandle, key: &str, url: &str, ticket: u64) {
        let private = self
            .children
            .with_view(key, |view| view.private)
            .unwrap_or(true);
        let allowed = self.children.backend().navigation_allowed(url);
        if private || !allowed {
            let code = if private { "incognito" } else { "host_denied" };
            let line = self.agent.refuse_navigate(ticket, code);
            self.deliver(ticket, line);
            self.agent.abandon_ticket(ticket);
            return;
        }
        if self.children.load_key(key, url).is_err() {
            let line = self.agent.lose_navigate(ticket, true);
            self.deliver(ticket, line);
            self.agent.abandon_ticket(ticket);
            return;
        }
        let script = self.agent.plant_script(ticket);
        self.start_effect(app, key, &script, ticket, true);
    }

    fn start_act(&mut self, app: &tauri::AppHandle, key: &str, script: &str, ticket: u64) {
        let private = self
            .children
            .with_view(key, |view| view.private)
            .unwrap_or(true);
        if private {
            let line = self.agent.refuse_act(ticket, "incognito");
            self.deliver(ticket, line);
            self.agent.abandon_ticket(ticket);
            return;
        }
        self.start_effect(app, key, script, ticket, false);
    }

    fn start_effect(
        &mut self,
        app: &tauri::AppHandle,
        key: &str,
        script: &str,
        ticket: u64,
        navigate: bool,
    ) {
        let commands = self.commands.clone();
        let app = app.clone();
        let script = script.to_owned();
        let started = self.children.with_view(key, move |view| {
            let commands = commands.clone();
            let app = app.clone();
            view.view.evaluate_script_in_world_with_callback(
                nessa_browser_desk::read_world(),
                &script,
                move |raw| {
                    let _ = app.run_on_main_thread(move || {
                        commands.enqueue(Request::AgentEffect {
                            ticket,
                            raw,
                            navigate,
                        });
                    });
                },
            )
        });
        if started.and_then(Result::ok).is_none() {
            let line = if navigate {
                self.agent.lose_navigate(ticket, true)
            } else {
                self.agent.complete_act(ticket, "", None)
            };
            self.deliver(ticket, line);
            self.agent.abandon_ticket(ticket);
        }
    }

    fn tab_facts(
        &self,
    ) -> std::collections::HashMap<nessa_browser_contracts::TabId, nessa_browser_desk::TabFacts>
    {
        let mut facts = std::collections::HashMap::new();
        for (tab, key) in self.agent.bindings() {
            let site = self.children.with_view(&key, |view| {
                current_url(&view.view)
                    .ok()
                    .as_deref()
                    .and_then(nessa_browser_desk::published_address)
            });
            let private = self
                .children
                .with_view(&key, |view| view.private)
                .unwrap_or(false);
            facts.insert(
                tab,
                nessa_browser_desk::TabFacts {
                    live: self.children.contains(&key),
                    site: site.flatten(),
                    private,
                },
            );
        }
        facts
    }

    fn start_read(&mut self, app: &tauri::AppHandle, key: &str, script: &str, ticket: u64) {
        let commands = self.commands.clone();
        let app = app.clone();
        let script = script.to_owned();
        let started = self.children.with_view(key, move |view| {
            let commands = commands.clone();
            let app = app.clone();
            view.view.evaluate_script_in_world_with_callback(
                nessa_browser_desk::read_world(),
                &script,
                move |raw| {
                    let _ = app.run_on_main_thread(move || {
                        commands.enqueue(Request::AgentScript { ticket, raw });
                    });
                },
            )
        });
        if started.and_then(Result::ok).is_none() {
            let line = self.agent.complete_read(ticket, "", None);
            self.deliver(ticket, line);
            self.agent.abandon_ticket(ticket);
        }
    }

    fn published_now(
        &self,
        tab: nessa_browser_contracts::TabId,
    ) -> Option<nessa_browser_contracts::PublishedSite> {
        let key = self.agent.key_of(tab)?.to_owned();
        self.children
            .with_view(&key, |view| {
                current_url(&view.view)
                    .ok()
                    .as_deref()
                    .and_then(nessa_browser_desk::published_address)
            })
            .flatten()
    }

    fn start_shot(&mut self, app: &tauri::AppHandle, key: &str, ticket: u64) {
        let receiver = self
            .children
            .with_view(key, |child| child.picture(false))
            .flatten();
        let Some(mut receiver) = receiver else {
            let current = self.agent.shot_site(ticket);
            let line = self.agent.complete_shot(ticket, &[], current.as_ref());
            self.deliver(ticket, line);
            self.agent.abandon_ticket(ticket);
            return;
        };
        let commands = self.commands.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            let url = receiver.blocking_recv();
            let _ = app.run_on_main_thread(move || {
                commands.enqueue(Request::AgentPicture { ticket, url });
            });
        });
    }

    fn helper_done(
        &mut self,
        run: nessa_browser_policy::RunId,
        output: Result<zeroize::Zeroizing<Vec<u8>>, nessa_browser_policy::RunFault>,
    ) {
        let session = self.children.backend().enterprise.helpers().clone();
        let children = &self.children;
        let keys = children.keys();
        session.settle(
            run,
            output,
            |waiting, apply| {
                let store = waiting
                    .iter()
                    .map(|surface| surface.key().to_owned())
                    .chain(keys.iter().cloned())
                    .find(|key| children.with_view(key, |child| !child.private) == Some(true));
                let Some(store) = store else {
                    return Err(nessa_browser_policy::ApplyFault::NotSet);
                };
                children
                    .with_view(&store, |child| apply(&cookie_helper::WryJar(&child.view)))
                    .unwrap_or(Err(nessa_browser_policy::ApplyFault::NotSet))
            },
            |surface, hosts| {
                let _ = children.with_view(surface.key(), |child| match surface {
                    _ if child.private => {}
                    cookie_helper::HelperSurface::Tab(_) => {
                        if cookie_helper::on_host(child.view.url().ok(), hosts) {
                            let _ = child.view.reload();
                        }
                    }
                    cookie_helper::HelperSurface::Popup(_) => child.popups.reload_on(hosts),
                });
            },
        );
    }

    fn deliver(&mut self, ticket: u64, line: String) {
        if let Some(reply) = self.pending.remove(&ticket) {
            let _ = reply.send(line);
        }
    }

    fn everyday(&mut self, query: everyday::EverydayQuery) -> everyday::EverydayAnswer {
        let Some(key) = query.key().map(str::to_owned) else {
            if matches!(query, everyday::EverydayQuery::ClearHistory) {
                for key in self.children.keys() {
                    self.children.with_view(&key, BrowserChild::forget_trail);
                }
            }
            return everyday::answer_history(&self.children.backend().everyday, query);
        };
        let Some(child) = self.children.child_mut(&key) else {
            return everyday::EverydayAnswer::refused("Browser pane closed");
        };
        match child.answer(query) {
            everyday::EverydayAnswer::Load { url } => {
                self.load(key, url);
                everyday::EverydayAnswer::Ok
            }
            answer => answer,
        }
    }

    fn load(&mut self, key: String, url: String) {
        let Some(window) = self.children.with_view(&key, |child| child.window.clone()) else {
            return;
        };
        let _ = self.children.apply(&window, key, Action::Navigate { url });
    }

    fn page(&mut self, key: &str, page: &str, body: &str) {
        if let Some(child) = self.children.child_mut(key) {
            child.on_page(page, body);
        }
    }

    fn menu(&mut self, id: &str) {
        let Some(armed) = self.children.backend_mut().take_armed(id) else {
            return;
        };
        let key = armed.key.clone();
        let url = self
            .children
            .child_mut(&key)
            .and_then(|child| child.run(armed.command));
        if let Some(url) = url {
            self.load(key, url);
        }
    }

    fn adopt(&mut self, key: &str, tab: &str) {
        let Ok(id) = nessa_browser_contracts::identity::TabId::parse(tab) else {
            return;
        };
        if let Some(child) = self.children.child_mut(key) {
            child.tab = Some(id);
            self.agent.note_show(key, tab);
        }
    }

    fn note(&mut self, key: &str, url: &str, title: &str) {
        if let Some(child) = self.children.child_mut(key) {
            child.note_visit(url, title);
        }
    }

    fn answer(&mut self, query: ProfileQuery) -> ProfileAnswer {
        match query {
            ProfileQuery::SignIns => self.children.backend_mut().sign_ins(),
            ProfileQuery::Helpers => ProfileAnswer::Helpers {
                helpers: self.children.backend().enterprise.helpers().rows(),
            },
            ProfileQuery::SignOut => {
                let open =
                    usize::from(self.children.close_all().is_err() || !self.children.is_clear());
                if let Err(refusal) = profile::sign_out_allowed(open, 0) {
                    return refused(refusal);
                }
                self.children.backend_mut().wipe()
            }
        }
    }
    pub fn clear(&mut self) {
        if let Err(error) = self.children.close_all() {
            tracing::warn!(%error,"could not close browser children");
        }
    }
}
#[derive(Deserialize)]
pub struct Bounds {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}
impl Bounds {
    fn rect(&self) -> Result<Rect, String> {
        if ![self.left, self.top, self.width, self.height]
            .iter()
            .all(|&n| n.is_finite() && (0.0..=65536.0).contains(&n))
        {
            return Err("Invalid browser pane bounds".into());
        }
        Ok(Rect {
            position: LogicalPosition::new(self.left, self.top).into(),
            size: LogicalSize::new(self.width, self.height).into(),
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Show {
        url: String,
        bounds: Option<Bounds>,
        #[serde(default)]
        tab: Option<String>,
        #[serde(default)]
        private: bool,
    },
    Publish {
        scope: String,
        tabs: Vec<ListedTab>,
    },
    Adopt {
        tab: String,
    },
    Navigate {
        url: String,
    },
    Place {
        bounds: Option<Bounds>,
    },
    Yield,
    Read,
    Glance,
    Snapshot {
        #[serde(default)]
        full: bool,
    },
    Point {
        on: bool,
        #[serde(default)]
        keep: Vec<String>,
        #[serde(default)]
        taken: Option<String>,
    },
    Zoom {
        factor: f64,
    },
    Print,
    #[serde(skip_deserializing)]
    Back,
    #[serde(skip_deserializing)]
    Forward,
    Reload,
    OpenInBrowser,
    Close,
    Popup {
        id: u64,
        act: popup::PopupAct,
    },
}

impl Action {
    fn is_a_popups(&self) -> bool {
        matches!(self, Self::Popup { .. })
    }
}

#[derive(Deserialize)]
pub struct ListedTab {
    id: String,
    title: String,
    url: String,
    front: bool,
    #[serde(default)]
    private: bool,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProfileQuery {
    SignIns,
    SignOut,
    Helpers,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProfileAnswer {
    Kept,
    NoneSignedIn,
    Wiped,
    Helpers {
        helpers: Vec<cookie_helper::HelperRow>,
    },
    Refused {
        code: &'static str,
        message: &'static str,
    },
}

fn refused(refusal: ProfileRefusal) -> ProfileAnswer {
    ProfileAnswer::Refused {
        code: refusal_code(refusal),
        message: refusal_message(refusal),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    url: String,
    favicon: Option<String>,
    favicon_settled: bool,
    title: Option<String>,
    color: Option<String>,
    audible: bool,
    snapshot: Option<String>,
    can_go_back: bool,
    can_go_forward: bool,
    passkey_asks: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    memory: Option<memory::PageMemory>,
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pointed: Option<point::Pointed>,
}

impl Page {
    fn at(url: String, (can_go_back, can_go_forward): (bool, bool), passkey_asks: u32) -> Self {
        Page {
            url,
            favicon: None,
            favicon_settled: false,
            title: None,
            color: None,
            audible: false,
            snapshot: None,
            can_go_back,
            can_go_forward,
            passkey_asks,
            memory: None,
            blocked: None,
            pointed: None,
        }
    }

    fn blocked(url: String, message: &'static str) -> Self {
        let mut page = Self::at(url, (false, false), 0);
        page.blocked = Some(message.to_owned());
        page
    }
}

type ProbeAnswer = (String, Option<String>, bool, String, Option<String>, bool);

const PICTURE_PREFIXES: [&str; 2] = ["data:image/png;base64,", "data:image/jpeg;base64,"];
const PICTURE_LIMIT: usize = 8 << 20;

fn decode_picture(url: &str) -> Option<Vec<u8>> {
    let prefix = PICTURE_PREFIXES
        .iter()
        .find(|prefix| url.starts_with(**prefix))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(url[prefix.len()..].trim())
        .ok()?;
    if bytes.is_empty() || bytes.len() > PICTURE_LIMIT {
        None
    } else {
        Some(bytes)
    }
}

fn website(text: &str) -> Result<Url, String> {
    Url::parse(text)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        })
        .ok_or_else(|| "Enter an HTTP or HTTPS address".into())
}

#[cfg(target_os = "macos")]
fn current_url(view: &WebView) -> Result<String, String> {
    use wry::WebViewExtMacOS;
    Ok(
        unsafe { view.webview().URL().and_then(|url| url.absoluteString()) }
            .map(|url| url.to_string())
            .unwrap_or_default(),
    )
}

#[cfg(not(target_os = "macos"))]
fn current_url(view: &WebView) -> Result<String, String> {
    view.url().map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn history(view: &WebView, action: &Action) -> (bool, bool) {
    use wry::WebViewExtMacOS;
    let web = view.webview();
    unsafe {
        match action {
            Action::Back => {
                web.goBack();
            }
            Action::Forward => {
                web.goForward();
            }
            _ => {}
        }
        (web.canGoBack(), web.canGoForward())
    }
}
#[cfg(target_os = "linux")]
fn history(view: &WebView, action: &Action) -> (bool, bool) {
    use webkit2gtk::WebViewExt;
    use wry::WebViewExtUnix;
    let web = view.webview();
    match action {
        Action::Back => web.go_back(),
        Action::Forward => web.go_forward(),
        _ => {}
    }
    (web.can_go_back(), web.can_go_forward())
}
#[cfg(windows)]
fn history(view: &WebView, action: &Action) -> (bool, bool) {
    use wry::WebViewExtWindows;
    let web = view.webview();
    unsafe {
        match action {
            Action::Back => {
                let _ = web.GoBack();
            }
            Action::Forward => {
                let _ = web.GoForward();
            }
            _ => {}
        }
        let (mut back, mut forward) = (Default::default(), Default::default());
        let _ = web.CanGoBack(&mut back);
        let _ = web.CanGoForward(&mut forward);
        (back.as_bool(), forward.as_bool())
    }
}
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn history(_: &WebView, _: &Action) -> (bool, bool) {
    (false, false)
}

#[tauri::command]
pub async fn browser_profile(
    window: WebviewWindow,
    deps: tauri::State<'_, BrowserDeps>,
    query: ProfileQuery,
) -> Result<ProfileAnswer, String> {
    if crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)
        .is_err()
    {
        return Ok(refused(ProfileRefusal::NotReady));
    }
    let (reply, result) = tokio::sync::oneshot::channel();
    let commands = deps.browser_commands.clone();
    window
        .run_on_main_thread(move || {
            commands.enqueue(Request::Profile(query, reply));
        })
        .map_err(|err| err.to_string())?;
    let answer = result
        .await
        .map_err(|_| "Desktop window closed".to_owned())?;
    if matches!(answer, ProfileAnswer::Wiped) {
        use tauri::Emitter;
        let _ = window.emit(crate::host::BROWSER_HISTORY, ());
    }
    Ok(answer)
}

#[tauri::command]
pub async fn browser_everyday(
    window: WebviewWindow,
    deps: tauri::State<'_, BrowserDeps>,
    query: everyday::EverydayQuery,
) -> Result<everyday::EverydayAnswer, String> {
    if crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)
        .is_err()
    {
        return Ok(everyday::EverydayAnswer::refused(
            "Browser pane requires the desktop window",
        ));
    }
    let changes_history = matches!(
        query,
        everyday::EverydayQuery::ForgetVisit { .. } | everyday::EverydayQuery::ClearHistory
    );
    let (reply, result) = tokio::sync::oneshot::channel();
    let commands = deps.browser_commands.clone();
    window
        .run_on_main_thread(move || {
            commands.enqueue(Request::Everyday(query, reply));
        })
        .map_err(|err| err.to_string())?;
    let answer = result
        .await
        .map_err(|_| "Desktop window closed".to_owned())?;
    if changes_history && matches!(answer, everyday::EverydayAnswer::Ok) {
        use tauri::Emitter;
        let _ = window.emit(crate::host::BROWSER_HISTORY, ());
    }
    Ok(answer)
}

#[tauri::command]
pub async fn browser_describe(
    window: WebviewWindow,
    deps: tauri::State<'_, BrowserDeps>,
    query: nessa_browser_desk::DescribeQuery,
) -> Result<nessa_browser_desk::DescribeAnswer, String> {
    if crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)
        .is_err()
    {
        return Ok(nessa_browser_desk::DescribeAnswer::Unavailable);
    }
    let (reply, result) = tokio::sync::oneshot::channel();
    let commands = deps.browser_commands.clone();
    let app = tauri::Manager::app_handle(&window).clone();
    window
        .run_on_main_thread(move || {
            commands.enqueue(Request::Describe { query, reply, app });
        })
        .map_err(|err| err.to_string())?;
    Ok(
        nessa_timer::clock::timeout(std::time::Duration::from_millis(2_000), result)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(nessa_browser_desk::DescribeAnswer::Unavailable),
    )
}

pub fn take_browser_menu(app: &tauri::AppHandle, id: &str) -> bool {
    use tauri::Manager;
    if !id.starts_with("browser-menu-") {
        return false;
    }
    if let Some(deps) = app.try_state::<BrowserDeps>() {
        deps.browser_commands.menu(id.to_owned());
    }
    true
}

#[tauri::command]
pub async fn preview_pane(
    window: WebviewWindow,
    deps: tauri::State<'_, BrowserDeps>,
    key: String,
    action: Action,
) -> Result<Option<Page>, String> {
    if crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)
        .is_err()
        || key.len() > 64
    {
        return Err("Browser pane requires the desktop window".into());
    }
    let noted = (!action.is_a_popups() && !matches!(action, Action::Glance)).then(|| key.clone());
    let of_popup = action.is_a_popups();
    let (reply, result) = tokio::sync::oneshot::channel();
    let commands = deps.browser_commands.clone();
    let parent = window.clone();
    let asked = key.clone();
    window
        .run_on_main_thread(move || {
            commands.enqueue(Request::Apply(Box::new(parent), asked, action, reply));
        })
        .map_err(|err| err.to_string())?;
    let (mut page, pending) = result
        .await
        .map_err(|_| "Desktop window closed".to_owned())??;
    match (&mut page, pending) {
        (Some(page), Some(Pending::Probe(mut probe))) => {
            if let Ok(Some(json)) =
                nessa_timer::clock::timeout(std::time::Duration::from_millis(350), probe.recv())
                    .await
            {
                if json.len() <= 16_384 {
                    if let Ok((url, png, settled, title, color, pictured)) =
                        serde_json::from_str::<ProbeAnswer>(&json)
                    {
                        if url == page.url {
                            page.favicon_settled = settled;
                            page.favicon = png.filter(|icon| {
                                icon.starts_with("data:image/png;base64,iVBORw0KGgo")
                            });
                            page.title = Some(title.chars().take(300).collect())
                                .filter(|title: &String| !title.is_empty());
                            page.color = color.filter(|color| page_color::is_page_color(color));
                            if pictured && !of_popup {
                                let painted =
                                    top_color(&window, &deps.browser_commands, key, &page.url)
                                        .await;
                                page.color = painted.or(page.color.take());
                            }
                        }
                    }
                }
            }
        }
        (Some(page), Some(Pending::Picture(mut picture))) => {
            if let Ok(Some(image)) =
                nessa_timer::clock::timeout(std::time::Duration::from_millis(2_000), picture.recv())
                    .await
            {
                if image.len() <= PICTURE_LIMIT
                    && PICTURE_PREFIXES
                        .iter()
                        .any(|prefix| image.starts_with(prefix))
                {
                    page.snapshot = Some(image);
                }
            }
        }
        (Some(page), Some(Pending::Point(asked))) => page.pointed = point::answer(asked).await,
        _ => {}
    }
    if let (Some(noted), Some(page)) = (noted, page.as_ref()) {
        if let Some(title) = page.title.clone() {
            deps.browser_commands.note(noted, page.url.clone(), title);
        }
    }
    Ok(page)
}
async fn top_color(
    window: &WebviewWindow,
    commands: &BrowserCommands,
    key: String,
    url: &str,
) -> Option<String> {
    let (reply, strip) = tokio::sync::oneshot::channel();
    let commands = commands.clone();
    let url = url.to_owned();
    window
        .run_on_main_thread(move || {
            commands.enqueue(Request::TopStrip { key, url, reply });
        })
        .ok()?;
    let mut color = strip.await.ok()??;
    nessa_timer::clock::timeout(std::time::Duration::from_millis(350), color.recv())
        .await
        .ok()?
}

fn probe(view: &WebView) -> Option<Pending> {
    let (sender, receiver) = tokio::sync::mpsc::channel(1);
    view.evaluate_script_with_callback(include_str!("browser-probe.js"), move |json| {
        let _ = sender.try_send(json);
    })
    .ok()?;
    Some(Pending::Probe(receiver))
}

fn decide_started(url: String, destination: &mut PathBuf) -> bool {
    if website(&url).is_err() {
        return false;
    }
    let Some(path) = download::choose_save_path(&download::suggested_download_name(&url)) else {
        return false;
    };
    match download::decide_download(&url, Some(path)) {
        download::DownloadDecision::Save(path) => {
            *destination = path;
            true
        }
        download::DownloadDecision::Cancel => false,
    }
}

struct PageRules<'a> {
    popups: &'a Rc<popup::Popups>,
    stores: &'a Rc<std::cell::RefCell<everyday::EverydayStores>>,
    window: &'a WebviewWindow,
    commands: &'a BrowserCommands,
    key: &'a str,
    private: bool,
    channel: &'a str,
    settling: &'a str,
    gate: &'a Rc<std::cell::RefCell<nessa_browser_policy::EnforcementGate>>,
}

fn with_rules<'a>(builder: WebViewBuilder<'a>, rules: &PageRules<'_>) -> WebViewBuilder<'a> {
    let opened = Rc::downgrade(rules.popups);
    let stores_started = Rc::clone(rules.stores);
    let window_started = rules.window.clone();
    let stores_finished = Rc::clone(rules.stores);
    let window_finished = rules.window.clone();
    let builder = if everyday::LISTS {
        let (commands, key) = (rules.commands.clone(), rules.key.to_owned());
        builder.with_on_page_load_handler(move |event, _| {
            commands.enqueue(match event {
                wry::PageLoadEvent::Started => Request::PageCame(key.clone()),
                wry::PageLoadEvent::Finished => Request::PageLoaded(key.clone()),
            });
        })
    } else {
        builder
    };
    let commands = rules.commands.clone();
    let key = rules.key.to_owned();
    let private = rules.private;
    let script = everyday::page_script(rules.channel, rules.settling);
    let gate = Rc::clone(rules.gate);
    let download_notice = rules.popups.notifier();
    let builder = rules.popups.secure_page(builder, move |request| {
        let page = request.uri().to_string();
        commands.page(key.clone(), page, request.into_body());
    });
    let helper = rules.popups.helper_hook();
    enforce::navigation_rules(
        builder,
        rules.gate,
        rules.popups.refusals(),
        rules.popups.on_refused(),
        rules.popups.notifier(),
        || {},
        move |url| {
            if let Some(hook) = &helper {
                hook(url);
            }
        },
    )
    .with_initialization_script(script)
    .with_initialization_script_in_world(swipe::page_script(), nessa_browser_desk::read_world())
    .with_initialization_script_in_world(point::page_script(), nessa_browser_desk::read_world())
    .with_download_started_handler(move |url, destination| {
        if !enforce::download_allowed(&gate, &url, &download_notice) {
            return false;
        }
        everyday::begin_download(&stores_started, &window_started, private, url, destination)
    })
    .with_download_completed_handler(move |url, _path, success| {
        everyday::end_download(&stores_finished, &window_finished, &url, success);
    })
    .with_new_window_req_handler(move |url, features| {
        let Some(popups) = opened.upgrade() else {
            return wry::NewWindowResponse::Deny;
        };
        popup::accept(&popups, url, features)
    })
}

fn host_os() -> profile::HostOs {
    #[cfg(target_os = "macos")]
    {
        profile::HostOs::Macos(macos_major())
    }
    #[cfg(target_os = "linux")]
    {
        profile::HostOs::Linux
    }
    #[cfg(windows)]
    {
        profile::HostOs::Windows
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        profile::HostOs::Other
    }
}

#[cfg(target_os = "macos")]
fn macos_major() -> u32 {
    use objc2_foundation::NSProcessInfo;
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    u32::try_from(version.majorVersion).unwrap_or(0)
}

struct InstallProfile {
    root: Option<PathBuf>,
    known_empty: bool,
    #[cfg(any(target_os = "linux", windows))]
    context: Option<wry::WebContext>,
    #[cfg(windows)]
    environment: Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment>,
}

impl InstallProfile {
    fn sign_ins(&self) -> ProfileAnswer {
        if self.known_empty {
            ProfileAnswer::NoneSignedIn
        } else {
            ProfileAnswer::Kept
        }
    }

    fn use_root(&mut self, root: PathBuf) {
        if std::fs::create_dir_all(&root).is_err() {
            return;
        }
        self.root = Some(root);
    }

    fn wipe(&mut self) -> ProfileAnswer {
        if let Err(refusal) = profile::open_browser(host_os()) {
            return refused(refusal);
        }
        #[cfg(target_os = "macos")]
        {
            match remove_store() {
                Ok(()) => {
                    self.known_empty = true;
                    ProfileAnswer::Wiped
                }
                Err(refusal) => refused(refusal),
            }
        }
        #[cfg(any(target_os = "linux", windows))]
        {
            let Some(root) = self.root.clone() else {
                return refused(ProfileRefusal::NotReady);
            };
            self.context.take();
            #[cfg(windows)]
            {
                self.environment.take();
            }
            let removed = match std::fs::remove_dir_all(&root) {
                Ok(()) => true,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
                Err(_) => false,
            };
            if !removed || std::fs::create_dir_all(&root).is_err() {
                self.context = Some(wry::WebContext::new(Some(root)));
                refused(ProfileRefusal::NotCleared)
            } else {
                self.context = Some(wry::WebContext::new(Some(root)));
                self.known_empty = true;
                ProfileAnswer::Wiped
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        {
            refused(ProfileRefusal::NotReady)
        }
    }
}

#[cfg(target_os = "macos")]
fn remove_store() -> Result<(), ProfileRefusal> {
    use objc2_core_foundation::{kCFRunLoopDefaultMode, CFRunLoop};
    use wry::WebViewExtDarwin;
    let (sender, receiver) = std::sync::mpsc::channel();
    WebView::remove_data_store(&profile::BROWSER_STORE_ID, move |result| {
        let _ = sender.send(result.is_ok());
    });
    let started = nessa_timer::clock::os::now();
    loop {
        match receiver.try_recv() {
            Ok(true) => return Ok(()),
            Ok(false) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err(ProfileRefusal::NotCleared);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if nessa_timer::clock::os::now() - started > std::time::Duration::from_secs(5) {
                    return Err(ProfileRefusal::NotCleared);
                }
                let mode = unsafe { kCFRunLoopDefaultMode };
                let _ = CFRunLoop::run_in_mode(mode, 0.05, true);
            }
        }
    }
}

struct WryBrowser {
    host: &'static dyn Host,
    profile: std::cell::RefCell<InstallProfile>,
    everyday: Rc<std::cell::RefCell<everyday::EverydayStores>>,
    commands: BrowserCommands,
    gate: Rc<std::cell::RefCell<nessa_browser_policy::EnforcementGate>>,
    enterprise: enterprise::EnterpriseSession,
    swipes: swipe::Swipes,
}

impl WryBrowser {
    fn new(host: &'static dyn Host, commands: BrowserCommands) -> Self {
        Self {
            host,
            swipes: swipe::Swipes::new(commands.clone()),
            everyday: Rc::new(std::cell::RefCell::new(everyday::EverydayStores::new())),
            commands,
            gate: enforce::gate(),
            profile: std::cell::RefCell::new(InstallProfile {
                root: None,
                known_empty: false,
                #[cfg(any(target_os = "linux", windows))]
                context: None,
                #[cfg(windows)]
                environment: None,
            }),
            enterprise: enterprise::EnterpriseSession::new(),
        }
    }

    fn use_root(&self, root: PathBuf) {
        enforce::reload(&self.gate, &root);
        self.profile.borrow_mut().use_root(root.clone());
        self.everyday
            .borrow_mut()
            .use_path(root.join("everyday.json"));
        if self.profile.borrow().root.as_ref() == Some(&root) {
            self.enterprise.reload(&root);
        }
    }

    fn sign_ins(&self) -> ProfileAnswer {
        self.profile.borrow().sign_ins()
    }

    fn wipe(&self) -> ProfileAnswer {
        let answer = self.profile.borrow_mut().wipe();
        let mut forgotten = true;
        if matches!(answer, ProfileAnswer::Wiped) {
            forgotten = self.everyday.borrow_mut().wipe();
            if let Some(root) = self.profile.borrow().root.clone() {
                enforce::reload_after_wipe(&self.gate, &root);
                self.enterprise.reload(&root);
            } else {
                *self.gate.borrow_mut() = nessa_browser_policy::EnforcementGate::open();
            }
        }
        if !forgotten {
            return refused(ProfileRefusal::HistoryStays);
        }
        answer
    }

    fn profile_root(&self) -> Option<PathBuf> {
        self.profile.borrow().root.clone()
    }

    fn navigation_allowed(&self, url: &str) -> bool {
        self.gate
            .borrow_mut()
            .navigation_allowed(nessa_browser_policy::Surface::Navigate, url)
            .allowed()
    }

    fn load_child(&self, child: &BrowserChild, url: &str) -> Result<(), String> {
        if child.private {
            return Err("incognito".to_owned());
        }
        if !self.navigation_allowed(url) {
            return Err("host_denied".to_owned());
        }
        child.view.load_url(url).map_err(|error| error.to_string())
    }

    fn take_armed(&self, id: &str) -> Option<everyday::Armed> {
        self.everyday.borrow_mut().take_armed(id)
    }
}

struct BrowserChild {
    key: String,
    popups: Rc<popup::Popups>,
    view: Browser,
    process: ContentProcess,
    tab: Option<nessa_browser_contracts::identity::TabId>,
    private: bool,
    window: WebviewWindow,
    everyday: Rc<std::cell::RefCell<everyday::EverydayStores>>,
    host: &'static dyn Host,
    channel: String,
    settling: String,
    blocked: std::cell::Cell<Option<&'static str>>,
    painted: std::cell::Cell<bool>,
    swipes: swipe::Swipes,
    trail: std::cell::RefCell<nessa_browser_contracts::everyday::Trail>,
    seen: std::cell::RefCell<everyday::Seen>,
}

impl Drop for BrowserChild {
    fn drop(&mut self) {
        self.popups.release();
        self.swipes.closed(&self.key);
        if self.private {
            if let Ok(mut stores) = self.everyday.try_borrow_mut() {
                stores.private_closed();
            }
        }
    }
}

impl NativeBrowser for WryBrowser {
    type View = BrowserChild;
    type Parent = WebviewWindow;

    fn create(
        &self,
        window: &WebviewWindow,
        key: &str,
        url: &Url,
        bounds: Option<Bounds>,
        tab: Option<String>,
        private: bool,
    ) -> Result<BrowserChild, String> {
        profile::open_browser(host_os()).map_err(|refusal| refusal_message(refusal).to_owned())?;
        let mut profile = self.profile.borrow_mut();
        if profile.root.is_none() {
            return Err(refusal_message(ProfileRefusal::NotReady).to_owned());
        }
        let process = ContentProcess::default();
        let tab = tab.and_then(|text| nessa_browser_contracts::identity::TabId::parse(&text).ok());
        let popups = popup::Popups::new(
            window.clone(),
            key.to_owned(),
            Rc::clone(&self.everyday),
            private,
            self.enterprise.clone(),
            Rc::clone(&self.gate),
            self.commands.clone(),
        );
        popups.place(bounds.as_ref());
        if !private {
            let helpers = self.enterprise.helpers();
            popups.set_helper_hooks(
                Rc::new(helpers.hook(
                    cookie_helper::HelperSurface::Tab(key.to_owned()),
                    window,
                    &self.commands,
                )),
                Rc::new(helpers.hook(
                    cookie_helper::HelperSurface::Popup(key.to_owned()),
                    window,
                    &self.commands,
                )),
            );
        }
        let rect = bounds
            .as_ref()
            .map(Bounds::rect)
            .transpose()?
            .unwrap_or_default();
        #[cfg(not(target_os = "linux"))]
        let visible = bounds.is_some();
        let channel = everyday::page_secret();
        let settling = everyday::page_secret();
        let view = {
            let rules = PageRules {
                popups: &popups,
                stores: &self.everyday,
                window,
                commands: &self.commands,
                key,
                private,
                channel: &channel,
                settling: &settling,
                gate: &self.gate,
            };
            #[cfg(target_os = "linux")]
            let view = if private {
                let builder = with_rules(
                    WebViewBuilder::new()
                        .with_incognito(true)
                        .with_visible(false)
                        .with_bounds(rect),
                    &rules,
                );
                linux::attach(window, builder, bounds)?
            } else {
                if profile.context.is_none() {
                    let root = profile.root.clone();
                    profile.context = Some(wry::WebContext::new(root));
                }
                let context = profile.context.as_mut().expect("browser profile");
                let builder = with_rules(
                    WebViewBuilder::new_with_web_context(context)
                        .with_visible(false)
                        .with_bounds(rect),
                    &rules,
                );
                linux::attach(window, builder, bounds)?
            };
            #[cfg(windows)]
            let view = if private {
                with_rules(
                    popups.negotiate(
                        WebViewBuilder::new()
                            .with_incognito(true)
                            .with_visible(visible)
                            .with_bounds(rect),
                    ),
                    &rules,
                )
                .build_as_child(window)
                .map_err(|err| err.to_string())?
            } else {
                use wry::{WebViewBuilderExtWindows, WebViewExtWindows};
                if let Some(environment) = profile.environment.clone() {
                    with_rules(
                        WebViewBuilder::new()
                            .with_environment(environment)
                            .with_visible(visible)
                            .with_bounds(rect),
                        &rules,
                    )
                    .build_as_child(window)
                    .map_err(|err| err.to_string())?
                } else {
                    if profile.context.is_none() {
                        let root = profile.root.clone();
                        profile.context = Some(wry::WebContext::new(root));
                    }
                    let view = {
                        let context = profile.context.as_mut().expect("browser profile");
                        with_rules(
                            popups.negotiate(
                                WebViewBuilder::new_with_web_context(context)
                                    .with_visible(visible)
                                    .with_bounds(rect),
                            ),
                            &rules,
                        )
                        .build_as_child(window)
                        .map_err(|err| err.to_string())?
                    };
                    profile.environment = Some(view.environment());
                    view
                }
            };
            #[cfg(target_os = "macos")]
            let view = {
                use wry::WebViewBuilderExtDarwin;
                let builder = if private {
                    WebViewBuilder::new().with_incognito(true)
                } else {
                    WebViewBuilder::new().with_data_store_identifier(profile::BROWSER_STORE_ID)
                };
                let builder = with_rules(builder.with_visible(visible).with_bounds(rect), &rules);
                let builder = process.observe(builder);
                let view = builder
                    .build_as_child(window)
                    .map_err(|err| err.to_string())?;
                pointer::only_top_page_hears(&wry::WebViewExtMacOS::webview(&view));
                view
            };
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            let view = {
                let _ = (rect, visible, &popups);
                return Err(refusal_message(ProfileRefusal::NotReady).to_owned());
            };
            #[cfg(any(target_os = "linux", windows))]
            process.observe(&view)?;
            view
        };
        let blocked = {
            let decision = self
                .gate
                .borrow_mut()
                .navigation_allowed(nessa_browser_policy::Surface::Navigate, url.as_str());
            if decision.allowed() {
                None
            } else {
                Some(decision.message())
            }
        };
        snapshot::opaque(&view, false);
        if blocked.is_some() {
            enforce::show_blocked(&view)?;
        } else {
            view.load_url(url.as_str()).map_err(|err| err.to_string())?;
        }
        if private {
            self.everyday.borrow_mut().private_opened();
        } else {
            profile.known_empty = false;
        }
        drop(profile);
        self.swipes.opened(key, window, &view);
        let trail = nessa_browser_contracts::everyday::Trail::open(
            &self.everyday.borrow().kept(tab, private),
            nessa_browser_contracts::page::PageUrl::parse(url.as_str())
                .ok()
                .as_ref(),
        );
        Ok(BrowserChild {
            trail: std::cell::RefCell::new(trail),
            seen: std::cell::RefCell::default(),
            swipes: self.swipes.clone(),
            key: key.to_owned(),
            popups,
            view,
            process,
            tab,
            private,
            window: window.clone(),
            everyday: Rc::clone(&self.everyday),
            host: self.host,
            channel,
            settling,
            blocked: std::cell::Cell::new(blocked),
            painted: std::cell::Cell::new(false),
        })
    }

    fn refusal(&self, view: &BrowserChild) -> Option<&'static str> {
        view.blocked.get()
    }

    fn navigate(&self, child: &BrowserChild, url: &Url) -> Result<Reply, String> {
        child.process.check()?;
        let decision = self
            .gate
            .borrow_mut()
            .navigation_allowed(nessa_browser_policy::Surface::Navigate, url.as_str());
        if !decision.allowed() {
            enforce::show_blocked(&child.view)?;
            child.blocked.set(Some(decision.message()));
            return Ok((
                Some(Page::blocked(url.to_string(), decision.message())),
                None,
            ));
        }
        child.blocked.set(None);
        child
            .view
            .load_url(url.as_str())
            .map_err(|err| err.to_string())?;
        Ok((None, None))
    }

    fn close(&self, view: BrowserChild) -> Result<(), (BrowserChild, String)> {
        drop(view);
        Ok(())
    }

    fn load_direct(&self, view: &BrowserChild, url: &str) -> Result<(), String> {
        self.load_child(view, url)
    }

    fn perform(&self, child: &BrowserChild, action: Action) -> Result<Reply, String> {
        if !matches!(
            action,
            Action::Place { bounds: None } | Action::Popup { .. }
        ) {
            child.process.check()?;
        }
        let view = &child.view;
        match action {
            Action::Place { bounds } => {
                child.popups.place(bounds.as_ref());
                if let Some(bounds) = bounds {
                    #[cfg(target_os = "linux")]
                    linux::place(view, bounds.rect()?);
                    #[cfg(not(target_os = "linux"))]
                    view.set_bounds(bounds.rect()?)
                        .map_err(|err| err.to_string())?;
                    view.set_visible(true)
                } else {
                    view.set_visible(false)
                }
            }
            Action::Yield => {
                let shell: &tauri::Webview = child.window.as_ref();
                shell.set_focus().map_err(|error| error.to_string())?;
                return Ok((None, None));
            }
            Action::Popup { id, act } => return child.popups.act(id, act),
            Action::Reload => view.reload(),
            Action::Zoom { factor } => {
                if !factor.is_finite() || !(0.25..=5.0).contains(&factor) {
                    return Err("Invalid page zoom".into());
                }
                view.zoom(factor)
            }
            Action::Print => view.print(),
            Action::OpenInBrowser => {
                let live = current_url(view)?;
                if live == nessa_browser_policy::blocked_page_url() {
                    return Err(nessa_browser_policy::BLOCKED_SITE.to_owned());
                }
                let url = website(&live)?;
                self.host.open_externally(url.as_str())?;
                return Ok((None, None));
            }
            Action::Read | Action::Glance => {
                let mut page = Page::at(
                    current_url(view)?,
                    child.ways(),
                    child.popups.passkey_asks(),
                );
                page.audible = snapshot::playing_audio(view);
                page.memory = memory::page_memory(view);
                return Ok((Some(page), probe(view)));
            }
            Action::Snapshot { full } => {
                let page = Page::at(
                    current_url(view)?,
                    child.ways(),
                    child.popups.passkey_asks(),
                );
                return Ok((Some(page), child.picture(full).map(Pending::Picture)));
            }
            Action::Point { on, keep, taken } => {
                let page = Page::at(
                    current_url(view)?,
                    child.ways(),
                    child.popups.passkey_asks(),
                );
                let asked = point::ask(view, on, &keep, taken.as_deref())?;
                return Ok((Some(page), asked.map(Pending::Point)));
            }
            Action::Back
            | Action::Forward
            | Action::Navigate { .. }
            | Action::Show { .. }
            | Action::Publish { .. }
            | Action::Adopt { .. }
            | Action::Close => unreachable!(),
        }
        .map_err(|e| e.to_string())?;
        Ok((None, None))
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn spec_browser_042_each_request_wakes_the_main_thread_once_it_is_waiting() {
        let (sender, requests) = mpsc::channel();
        let commands = BrowserCommands {
            requests: sender,
            wake: Arc::new(OnceLock::new()),
        };
        commands.clear();
        assert!(matches!(requests.try_recv(), Ok(Request::Clear)));

        let requests = Arc::new(Mutex::new(requests));
        let (woken, wakes) = mpsc::channel();
        let waiting = Arc::clone(&requests);
        commands.wake_with(move || {
            let found = waiting.lock().unwrap().try_recv().is_ok();
            woken.send(found).unwrap();
        });
        let bridge = commands.clone();
        std::thread::spawn(move || {
            bridge.enqueue(Request::AgentAck {
                line: String::new(),
            });
        })
        .join()
        .unwrap();
        commands.menu("menu".to_owned());

        assert_eq!(wakes.try_iter().collect::<Vec<_>>(), [true, true]);
    }
}
