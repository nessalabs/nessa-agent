use super::*;

impl AgentDesk {
    pub fn complete_read(
        &mut self,
        ticket: u64,
        raw: &str,
        current: Option<&PublishedSite>,
    ) -> String {
        let Some(expected) = self.commits.get(&ticket).and_then(|commit| match commit {
            Commit::Read { pending, .. } => Some(pending.site.clone()),
            Commit::Shot { .. } | Commit::Navigate { .. } | Commit::Act { .. } => None,
        }) else {
            return String::new();
        };
        if !raw.is_empty() && !current.is_some_and(|site| site.same_origin(&expected)) {
            return self.refuse_read_ticket(ticket, "site_changed");
        }
        let Some(Commit::Read { pending, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        let bound = pending.bound;
        let expected = pending.document;
        let parsed = parse_capture(raw, expected, bound);
        let remembered =
            if let Some(Commit::Read { pending, attempt }) = self.commits.get_mut(&ticket) {
                *attempt = match parsed {
                    Ok((document, capture)) => Attempt::Page { document, capture },
                    Err("unconfirmed") => Attempt::Unconfirmed,
                    Err("document_mismatch") => Attempt::Refused(Refusal::DocumentMismatch),
                    Err(code) => Attempt::Code(code),
                };
                match attempt {
                    Attempt::Page { document, .. } => Some((pending.tab, *document)),
                    _ => None,
                }
            } else {
                None
            };
        if let Some((tab, document)) = remembered {
            self.documents.insert(tab, document);
        }
        match self.commits.get(&ticket) {
            Some(Commit::Read { pending, attempt }) => match attempt {
                Attempt::Page { document, capture } => {
                    let body = nessa_browser_contracts::present_against(
                        *document,
                        pending.shape,
                        capture,
                        self.reads.baseline(pending.tab),
                    );
                    read_line(
                        &pending.id,
                        &WireRead::Delivered {
                            request: pending.request.clone(),
                            site: Some(pending.site.clone()),
                            body,
                        },
                    )
                }
                Attempt::Refused(reason) => {
                    refused_read(&pending.id, &pending.request, refusal_name(*reason))
                }
                Attempt::Code(code) => refused_read(&pending.id, &pending.request, code),
                Attempt::Unconfirmed => read_line(
                    &pending.id,
                    &WireRead::Unconfirmed {
                        request: pending.request.clone(),
                    },
                ),
            },
            _ => String::new(),
        }
    }

    pub fn shot_site(&self, ticket: u64) -> Option<PublishedSite> {
        match self.commits.get(&ticket) {
            Some(Commit::Shot { site, .. }) => Some(site.clone()),
            _ => None,
        }
    }

    pub fn complete_shot(
        &mut self,
        ticket: u64,
        bytes: &[u8],
        current: Option<&PublishedSite>,
    ) -> String {
        let Some(expected) = self.shot_site(ticket) else {
            return String::new();
        };
        if !current.is_some_and(|site| site.same_origin(&expected)) {
            return self.refuse_shot_ticket(ticket);
        }
        let Some(Commit::Shot { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        let id = id.clone();
        let request = request.clone();
        let fitted = fit_screenshot(bytes).ok();
        let line = match &fitted {
            Some(image) => screenshot_line(
                &id,
                &ShotWire::Delivered {
                    request: request.clone(),
                    image: image.clone(),
                },
            ),
            None => screenshot_line(
                &id,
                &ShotWire::Refused {
                    request,
                    code: "image_rejected".to_owned(),
                },
            ),
        };
        if let Some(Commit::Shot { image, .. }) = self.commits.get_mut(&ticket) {
            *image = fitted.as_ref().map(|fitted| fitted.image().clone());
        }
        line
    }

    pub(super) fn read(
        &mut self,
        ask: HostAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if let Some(outcome) = self.reads.outcome(&ask.request) {
            return Decision::Line(read_from_outcome(&ask.id, &ask.site, outcome));
        }
        if self.inflight.contains_key(&ask.id) {
            return Decision::Line(read_line(
                &ask.id,
                &WireRead::Unconfirmed {
                    request: ask.request,
                },
            ));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(refused_read(&ask.id, &ask.request, "incognito"));
        }
        if let Err(stopped) = self.gate(&ask, arrival, fact.live) {
            return Decision::Line(match stopped {
                Stopped::Late => read_line(
                    &ask.id,
                    &WireRead::Unconfirmed {
                        request: ask.request,
                    },
                ),
                Stopped::Refused(code) => refused_read(&ask.id, &ask.request, code),
            });
        }
        let Some(site) = fact.site else {
            return Decision::Line(refused_read(&ask.id, &ask.request, "site_changed"));
        };
        if !site.same_origin(&ask.site) {
            return Decision::Line(refused_read(&ask.id, &ask.request, "site_changed"));
        }
        let bound = ask.document.is_some();
        let document = match ask.document {
            Some(token) => token,
            None => self.mint(),
        };
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(refused_read(&ask.id, &ask.request, "tab_not_live"));
        };
        let script = read_world_script(ask.document, document);
        let ticket = self.ticket();
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Read {
                pending: PendingRead {
                    id: ask.id,
                    request: ask.request,
                    tab: ask.tab,
                    shape: ask.shape,
                    site,
                    document,
                    bound,
                },
                attempt: Attempt::Unconfirmed,
            },
        );
        Decision::Extract {
            key,
            script,
            ticket,
        }
    }

    pub(super) fn shot(
        &mut self,
        ask: HostAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if let Some(outcome) = self.shots.outcome(&ask.request) {
            return Decision::Line(shot_from_outcome(&ask.id, outcome));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(shot_refused(&ask, "incognito"));
        }
        if let Err(stopped) = self.gate(&ask, arrival, fact.live) {
            return Decision::Line(match stopped {
                Stopped::Late => screenshot_line(
                    &ask.id,
                    &ShotWire::Unconfirmed {
                        request: ask.request,
                    },
                ),
                Stopped::Refused(code) => shot_refused(&ask, code),
            });
        }
        let Some(site) = fact.site.filter(|site| site.same_origin(&ask.site)) else {
            return Decision::Line(shot_refused(&ask, "site_changed"));
        };
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(shot_refused(&ask, "tab_not_live"));
        };
        let ticket = self.ticket();
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Shot {
                id: ask.id,
                request: ask.request,
                tab: ask.tab,
                site,
                image: None,
            },
        );
        Decision::Shoot { key, ticket }
    }
}

pub(super) fn parse_capture(
    raw: &str,
    expected: DocumentToken,
    bound: bool,
) -> Result<(DocumentToken, PageCapture), &'static str> {
    if raw.is_empty() || raw.len() > MAX_SCRIPT_BYTES {
        return Err("unconfirmed");
    }
    let value: Value = serde_json::from_str(raw).map_err(|_| "unconfirmed")?;
    if value.get("mismatch").and_then(Value::as_bool) == Some(true) {
        return Err("document_mismatch");
    }
    let token = value
        .get("token")
        .and_then(Value::as_str)
        .ok_or("document_mismatch")?;
    let token = DocumentToken::parse(token).map_err(|_| "document_mismatch")?;
    if bound && token != expected {
        return Err("document_mismatch");
    }
    let text = value.get("text").and_then(Value::as_str).unwrap_or("");
    let text_omitted = value
        .get("textOmitted")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(1_000_000) as usize;
    let elements_omitted = value
        .get("elementsOmitted")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(1_000_000) as usize;
    let mut elements = Vec::new();
    if let Some(list) = value.get("elements").and_then(Value::as_array) {
        for item in list.iter().take(200) {
            let role = item
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("generic");
            let name = item.get("name").and_then(Value::as_str).unwrap_or("");
            elements.push(clipped_element(role, name));
        }
    }
    Ok((
        token,
        PageCapture {
            text: text.to_owned(),
            elements,
            text_omitted,
            elements_omitted,
        },
    ))
}

impl AgentDesk {
    pub(super) fn refuse_read_ticket(&mut self, ticket: u64, code: &'static str) -> String {
        let Some(Commit::Read { pending, attempt }) = self.commits.get_mut(&ticket) else {
            return String::new();
        };
        *attempt = Attempt::Code(code);
        refused_read(&pending.id, &pending.request, code)
    }

    pub(super) fn refuse_shot_ticket(&mut self, ticket: u64) -> String {
        let Some(Commit::Shot {
            id, request, image, ..
        }) = self.commits.get_mut(&ticket)
        else {
            return String::new();
        };
        *image = None;
        screenshot_line(
            id,
            &ShotWire::Refused {
                request: request.clone(),
                code: "site_changed".to_owned(),
            },
        )
    }
}

pub(super) fn refused_read(id: &str, request: &RequestId, code: &'static str) -> String {
    read_line(
        id,
        &WireRead::Refused {
            request: request.clone(),
            code: code.to_owned(),
        },
    )
}

pub(super) fn shot_refused(ask: &HostAsk, code: &str) -> String {
    screenshot_line(
        &ask.id,
        &ShotWire::Refused {
            request: ask.request.clone(),
            code: code.to_owned(),
        },
    )
}

pub(super) fn read_from_outcome(
    id: &str,
    site: &PublishedSite,
    outcome: EffectOutcome<nessa_browser_contracts::ReadResult>,
) -> String {
    match outcome {
        EffectOutcome::Ok { request, body } => read_line(
            id,
            &WireRead::Delivered {
                request,
                site: Some(site.clone()),
                body,
            },
        ),
        EffectOutcome::Refused { request, reason } => {
            refused_read(id, &request, refusal_name(reason))
        }
        EffectOutcome::Unconfirmed { request } => read_line(id, &WireRead::Unconfirmed { request }),
    }
}

pub(super) fn shot_from_outcome(
    id: &str,
    outcome: EffectOutcome<nessa_browser_contracts::ScreenshotResult>,
) -> String {
    match outcome {
        EffectOutcome::Ok { request, body } => {
            let Some(image) = fit_screenshot(body.bytes()).ok() else {
                return screenshot_line(
                    id,
                    &ShotWire::Refused {
                        request,
                        code: "image_rejected".to_owned(),
                    },
                );
            };
            screenshot_line(id, &ShotWire::Delivered { request, image })
        }
        EffectOutcome::Refused { request, reason } => screenshot_line(
            id,
            &ShotWire::Refused {
                request,
                code: refusal_name(reason).to_owned(),
            },
        ),
        EffectOutcome::Unconfirmed { request } => {
            screenshot_line(id, &ShotWire::Unconfirmed { request })
        }
    }
}

pub fn read_world() -> &'static str {
    READ_WORLD
}
