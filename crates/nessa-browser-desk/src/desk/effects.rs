use super::*;

impl AgentDesk {
    pub(super) fn noted_private(&self, tab: TabId) -> bool {
        self.scopes
            .values()
            .flatten()
            .any(|noted| noted.id == tab && noted.private)
    }

    pub(super) fn policy_answer(&self, ask: &PolicyAsk) -> String {
        let (access, revision) = self.access();
        let allowed = self.policy.as_ref().is_some_and(|policy| {
            policy.agent_access() != AgentAccess::Off && policy.allows(&ask.host, ask.port)
        });
        policy_line(
            &ask.id,
            &PolicyReport {
                access,
                revision,
                allowed,
            },
        )
    }

    pub(super) fn view_answer(
        &self,
        id: &str,
        tab: TabId,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> String {
        let (_, revision) = self.access();
        let fact = facts(tab);
        let private = fact.private || self.noted_private(tab);
        let known = self.listed(tab);
        let document = self.documents.get(&tab).copied();
        let view = if private || !known || document.is_none() {
            None
        } else {
            Some(nessa_browser_contracts::TabView {
                residency: if fact.live && self.keys.contains_key(&tab) {
                    TabResidency::Live
                } else {
                    TabResidency::Parked
                },
                document: document.unwrap_or_else(|| DocumentToken::from_number(0)),
            })
        };
        let site = if private {
            None
        } else {
            fact.site.or_else(|| self.listed_site(tab))
        };
        view_line(
            id,
            &ViewReport {
                revision,
                view,
                site,
            },
        )
    }

    pub(super) fn listed_site(&self, tab: TabId) -> Option<PublishedSite> {
        self.scopes
            .values()
            .flatten()
            .find(|noted| noted.id == tab)
            .and_then(|noted| noted.site.clone())
    }

    pub(super) fn begin_navigate(
        &mut self,
        ask: NavigateAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if arrival.too_late(ask.allowed) {
            return Decision::Line(navigate_line(
                &ask.id,
                &ask.request,
                &NavigateReport::Unconfirmed { ran: false },
            ));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(self.navigate_refused(&ask, "incognito"));
        }
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Decision::Line(self.navigate_refused(&ask, "browser_off"));
        }
        if ask.revision != revision {
            return Decision::Line(self.navigate_refused(&ask, "revision_not_applied"));
        }
        let Some(stored) = self.documents.get(&ask.tab).copied() else {
            return Decision::Line(self.navigate_refused(&ask, "unknown_tab"));
        };
        if stored != ask.document {
            return Decision::Line(self.navigate_refused(&ask, "document_mismatch"));
        }
        if !fact.live || !self.listed(ask.tab) || !self.keys.contains_key(&ask.tab) {
            return Decision::Line(self.navigate_refused(&ask, "tab_not_live"));
        }
        let site = PublishedSite::from_page(&ask.url);
        if !self.permits(&site) {
            return Decision::Line(self.navigate_refused(&ask, "host_denied"));
        }
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(self.navigate_refused(&ask, "tab_not_live"));
        };
        let document = self.mint();
        let ticket = self.ticket();
        let (search, fragment) = page_query(&ask.url);
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Navigate {
                id: ask.id,
                request: ask.request,
                tab: ask.tab,
                document,
                site,
                search,
                fragment,
            },
        );
        Decision::Navigate {
            key,
            url: ask.url.as_str().to_owned(),
            ticket,
        }
    }

    pub(super) fn begin_act(
        &mut self,
        ask: ActAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if arrival.too_late(ask.allowed) {
            return Decision::Line(act_line(
                &ask.id,
                &ask.request,
                &ActReport::Unconfirmed { ran: false },
            ));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(self.act_refused(&ask, "incognito"));
        }
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Decision::Line(self.act_refused(&ask, "browser_off"));
        }
        if ask.revision != revision {
            return Decision::Line(self.act_refused(&ask, "revision_not_applied"));
        }
        let Some(stored) = self.documents.get(&ask.tab).copied() else {
            return Decision::Line(self.act_refused(&ask, "unknown_tab"));
        };
        if stored != ask.document {
            return Decision::Line(self.act_refused(&ask, "document_mismatch"));
        }
        if !fact.live || !self.listed(ask.tab) || !self.keys.contains_key(&ask.tab) {
            return Decision::Line(self.act_refused(&ask, "tab_not_live"));
        }
        let Some(site) = fact.site.clone().filter(|site| site.same_origin(&ask.site)) else {
            return Decision::Line(self.act_refused(&ask, "site_changed"));
        };
        if !self.permits(&site) {
            return Decision::Line(self.act_refused(&ask, "host_denied"));
        }
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(self.act_refused(&ask, "tab_not_live"));
        };
        let prints = self.prints_for(&ask);
        let script = act_world_script(
            ask.document,
            &ask.batch,
            &prints,
            arrival.page_clock_until(ask.allowed),
        );
        let ticket = self.ticket();
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Act {
                id: ask.id,
                request: ask.request,
                tab: ask.tab,
                site,
            },
        );
        Decision::Act {
            key,
            script,
            ticket,
        }
    }

    pub fn plant_script(&self, ticket: u64) -> String {
        let Some(Commit::Navigate {
            document,
            site,
            search,
            fragment,
            ..
        }) = self.commits.get(&ticket)
        else {
            return plant_world_script(
                DocumentToken::from_number(0),
                "https://invalid.example",
                "/",
                "",
                "",
            );
        };
        plant_world_script(
            *document,
            &site_origin(site),
            &site_path(site),
            search,
            fragment,
        )
    }

    pub fn complete_navigate(&mut self, ticket: u64, raw: &str) -> String {
        let Some(Commit::Navigate {
            id,
            request,
            tab,
            document,
            site,
            ..
        }) = self.commits.get(&ticket)
        else {
            return String::new();
        };
        let id = id.clone();
        let request = request.clone();
        let tab = *tab;
        let document = *document;
        let site = site.clone();
        let report = navigate_result(raw, tab, document, &site);
        if let NavigateReport::Loaded { document, .. } = &report {
            self.documents.insert(tab, *document);
        }
        navigate_line(&id, &request, &report)
    }

    pub fn refuse_navigate(&mut self, ticket: u64, code: &str) -> String {
        let Some(Commit::Navigate { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        navigate_line(
            id,
            request,
            &NavigateReport::Refused {
                code: code.to_owned(),
            },
        )
    }

    pub fn lose_navigate(&mut self, ticket: u64, ran: bool) -> String {
        let Some(Commit::Navigate { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        navigate_line(id, request, &NavigateReport::Unconfirmed { ran })
    }

    pub fn refuse_act(&mut self, ticket: u64, code: &str) -> String {
        let Some(Commit::Act { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        act_line(
            id,
            request,
            &ActReport::Refused {
                code: code.to_owned(),
            },
        )
    }

    pub fn complete_act(
        &mut self,
        ticket: u64,
        raw: &str,
        current: Option<&PublishedSite>,
    ) -> String {
        let Some(Commit::Act {
            id, request, site, ..
        }) = self.commits.get(&ticket)
        else {
            return String::new();
        };
        let id = id.clone();
        let request = request.clone();
        let site = site.clone();
        if current.is_some_and(|live| !live.same_origin(&site)) {
            return act_line(
                &id,
                &request,
                &ActReport::Refused {
                    code: "site_changed".to_owned(),
                },
            );
        }
        act_line(&id, &request, &act_result(raw))
    }

    pub(super) fn navigate_refused(&self, ask: &NavigateAsk, code: &str) -> String {
        navigate_line(
            &ask.id,
            &ask.request,
            &NavigateReport::Refused {
                code: code.to_owned(),
            },
        )
    }

    pub(super) fn act_refused(&self, ask: &ActAsk, code: &str) -> String {
        act_line(
            &ask.id,
            &ask.request,
            &ActReport::Refused {
                code: code.to_owned(),
            },
        )
    }
}

pub(super) fn shown_element(element: DescribedElement) -> ShownElement {
    ShownElement {
        element: element.element,
        role: element.role,
        name: element.name,
        labelled: element.labelled,
        hidden: element.hidden,
    }
}

pub(super) fn site_origin(site: &PublishedSite) -> String {
    let text = site.as_str();
    let (scheme, rest) = text.split_once("://").unwrap_or(("https", text));
    let host = rest.split('/').next().unwrap_or("");
    format!("{scheme}://{host}")
}

pub(super) fn site_path(site: &PublishedSite) -> String {
    let text = site.as_str();
    let rest = text.split("://").nth(1).unwrap_or("");
    match rest.find('/') {
        Some(index) => rest[index..].to_owned(),
        None => "/".to_owned(),
    }
}

pub(super) fn page_query(url: &PageUrl) -> (String, String) {
    let text = url.as_str();
    let after = text.split("://").nth(1).unwrap_or("");
    let rest = after.split_once('/').map(|(_, path)| path).unwrap_or("");
    let (before_hash, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let search = before_hash
        .split_once('?')
        .map(|(_, query)| format!("?{query}"))
        .unwrap_or_default();
    let fragment = if fragment.is_empty() {
        String::new()
    } else {
        format!("#{fragment}")
    };
    (search, fragment)
}

pub(super) fn navigate_result(
    raw: &str,
    tab: TabId,
    document: DocumentToken,
    site: &PublishedSite,
) -> NavigateReport {
    let value: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    if value.get("mismatch").and_then(Value::as_bool) == Some(true) {
        return NavigateReport::Unconfirmed { ran: true };
    }
    let token = value.get("token").and_then(Value::as_str).unwrap_or("");
    if DocumentToken::parse(token).ok() == Some(document) {
        return NavigateReport::Loaded {
            tab,
            document,
            site: site.clone(),
        };
    }
    NavigateReport::Unconfirmed { ran: true }
}

pub(super) fn act_result(raw: &str) -> ActReport {
    if raw.is_empty() {
        return ActReport::Unconfirmed { ran: false };
    }
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return ActReport::Unconfirmed { ran: false };
    };
    if value.get("mismatch").and_then(Value::as_bool) == Some(true) {
        return ActReport::Refused {
            code: "document_mismatch".to_owned(),
        };
    }
    if value.get("changed").and_then(Value::as_bool) == Some(true) {
        return ActReport::Refused {
            code: "element_changed".to_owned(),
        };
    }
    if let Some(fault) = value.get("fault").and_then(Value::as_str) {
        return ActReport::Unconfirmed {
            ran: fault != "before",
        };
    }
    let steps = value.get("steps").and_then(Value::as_u64).unwrap_or(0);
    ActReport::Done {
        steps: u32::try_from(steps).unwrap_or(u32::MAX),
    }
}
