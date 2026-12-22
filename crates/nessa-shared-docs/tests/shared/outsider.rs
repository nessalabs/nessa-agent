use crate::world::{World, PAGE};
use nessa_account_key::application::KeySecret;
use nessa_cloud_contract::{
    ChangePart, EndReason, LiveContent, LiveHost, LiveMessage, LiveMessageRequest, LivePage,
    LiveRefusal, PageRole,
};
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::{DocMerge, MergedDoc};
use nessa_docs::domain::WriterId;
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs_core::edits::Splice;
use nessa_shared_docs::application::{
    digest_of, open, seal, Cover, Cursor, LiveService, PageKeys, RoomLine,
};
use nessa_shared_docs::stand_ins::StandInEntropy;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;

pub struct Outsider {
    pub service: Arc<dyn LiveService>,
    pub page: String,
    pub copy: Box<dyn MergedDoc>,
    pub cursors: Vec<Cursor>,
    pub ended: Option<EndReason>,
    pub refused: Vec<LiveRefusal>,
    pub me: String,
    entropy: Arc<dyn Entropy>,
    keys: Arc<dyn PageKeys>,
    writer: u32,
    room: String,
    key: Option<KeySecret>,
    line: Option<RoomLine>,
    host: Option<LiveHost>,
    unplaced: Vec<(String, Vec<u8>)>,
    made: u32,
}

impl Outsider {
    pub async fn invited(world: &World, account: &str, writer: u32) -> Self {
        world.live.invite(PAGE, account, PageRole::Edit);
        let service = Arc::new(world.live.as_account(account));
        let mut outsider = Self::on(PAGE, service, Arc::new(world.keys.clone()), writer);
        outsider.comes().await;
        outsider
    }

    pub fn on(
        page: &str,
        service: Arc<dyn LiveService>,
        keys: Arc<dyn PageKeys>,
        writer: u32,
    ) -> Self {
        let writer = (1 << 31) + writer;
        Self {
            service,
            page: page.to_owned(),
            copy: YrsMerge.open(WriterId::new(writer)).unwrap(),
            cursors: Vec::new(),
            ended: None,
            refused: Vec::new(),
            me: String::new(),
            entropy: Arc::new(StandInEntropy::from(u64::from(writer) << 32)),
            keys,
            writer,
            room: String::new(),
            key: None,
            line: None,
            host: None,
            unplaced: Vec::new(),
            made: 0,
        }
    }

    pub async fn page(&self) -> LivePage {
        self.service.page(&self.page).await.unwrap()
    }

    pub async fn comes(&mut self) {
        let page = self.page().await;
        self.key = match &page.key {
            Some(key) => Some(self.keys.open(key).await.unwrap()),
            None => None,
        };
        self.room = page.room;
        self.ended = None;
        let line = self.service.connect(&self.room).await.unwrap();
        let join = LiveMessageRequest::Join {
            held: None,
            release: None,
            guest_name: None,
            agent: None,
        };
        line.send.send(join).await.unwrap();
        self.line = Some(line);
        for (request, change) in self.unplaced.clone() {
            self.sends(&request, &change).await;
        }
        self.hears().await;
    }

    fn request(&self) -> String {
        format!("request_{:016x}{:016x}", self.writer, self.made)
    }

    pub async fn sends(&mut self, request: &str, change: &[u8]) {
        let cover = Cover::Change {
            room: &self.room,
            request,
            part: ChangePart::Content,
        };
        let content = seal(&*self.entropy, self.key.as_ref(), cover, change).unwrap();
        let message = LiveMessageRequest::Change {
            request_id: request.to_owned(),
            part: ChangePart::Content,
            content,
            as_host: None,
        };
        if let Some(line) = &self.line {
            let _gone = line.send.send(message).await;
        }
    }

    pub async fn saves(&mut self, state: &[u8], through: u64) {
        self.hears().await;
        self.made += 1;
        let request_id = self.request();
        let cover = Cover::Saved {
            room: &self.room,
            request: &request_id,
        };
        let key = self.key.as_ref();
        let bytes = cover.seal_bytes(&*self.entropy, key, state).unwrap();
        let uploaded = self
            .service
            .upload(&self.room, &digest_of(&bytes), bytes)
            .await;
        let host = self.host.as_ref().unwrap();
        assert_eq!(host.connection, self.me);
        let save = LiveMessageRequest::Save {
            request_id: request_id.clone(),
            as_host: host.term,
            through,
            content: uploaded.unwrap(),
            key: self.key.as_ref().map(|key| key.key.clone()),
        };
        self.line.as_ref().unwrap().send.send(save).await.unwrap();
        self.hears().await;
        assert!(self.refused.is_empty(), "{:?}", self.refused);
    }

    pub async fn raw(&mut self, change: &[u8]) {
        self.made += 1;
        let request = self.request();
        self.sends(&request, change).await;
    }

    pub async fn splice(&mut self, at: usize, delete: usize, insert: &str) {
        let splice = Splice {
            at,
            delete,
            insert: insert.into(),
        };
        if let Some(change) = self.copy.splice(&[splice]).unwrap() {
            self.made += 1;
            let request = self.request();
            self.unplaced.push((request.clone(), change.clone()));
            self.sends(&request, &change).await;
        }
    }

    pub async fn adds(&mut self, text: &str) {
        self.hears().await;
        self.splice(self.copy.text().len(), 0, text).await;
    }

    pub async fn points(&mut self, at: Option<Vec<u8>>) {
        let cover = Cover::Signal {
            room: &self.room,
            connection: &self.me,
        };
        let cursor = Cursor {
            writer: WriterId::new(self.writer),
            name: None,
            agent: false,
            at,
        };
        let content = seal(&*self.entropy, self.key.as_ref(), cover, &cursor.write()).unwrap();
        let line = self.line.as_ref().unwrap();
        line.send
            .send(LiveMessageRequest::Signal { content })
            .await
            .unwrap();
    }

    pub fn is_here(&self) -> bool {
        self.line.is_some()
    }

    pub async fn hears(&mut self) {
        clock::sleep(Duration::from_millis(1)).await;
        while let Some(line) = &mut self.line {
            let message = match line.receive.try_recv() {
                Ok(message) => message,
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => return,
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.line = None;
                    return;
                }
            };
            self.takes(message).await;
        }
    }

    async fn key_of(&self, content: &LiveContent) -> Option<KeySecret> {
        match content {
            LiveContent::Open { .. } => None,
            LiveContent::Locked { key, .. } => self.keys.open(key).await.ok(),
        }
    }

    async fn takes(&mut self, message: LiveMessage) {
        match message {
            LiveMessage::Joined {
                you, saved, host, ..
            } => {
                self.me = you;
                self.host = host;
                if let Some(saved) = saved {
                    let key = match &saved.key {
                        Some(key) => self.keys.open(key).await.ok(),
                        None => None,
                    };
                    let Ok(stored) = self.service.read(&self.room, &saved.content).await else {
                        self.line = None;
                        return;
                    };
                    let cover = Cover::Saved {
                        room: &self.room,
                        request: &saved.request_id,
                    };
                    let plain = cover.open_bytes(key.as_ref(), &stored);
                    self.copy.merge(&plain.unwrap()).unwrap();
                }
            }
            LiveMessage::Change {
                request_id,
                part,
                content,
                ..
            } => {
                let cover = Cover::Change {
                    room: &self.room,
                    request: &request_id,
                    part,
                };
                let key = self.key_of(&content).await;
                let plain = open(|_| key.clone(), cover, &content).unwrap();
                let _broken = self.copy.merge(&plain);
                self.unplaced.retain(|(request, _)| *request != request_id);
            }
            LiveMessage::Placed { request_id, .. } => {
                self.unplaced.retain(|(request, _)| *request != request_id);
            }
            LiveMessage::Signal { from, content } => {
                let cover = Cover::Signal {
                    room: &self.room,
                    connection: &from,
                };
                let key = self.key_of(&content).await;
                let plain = open(|_| key.clone(), cover, &content).unwrap();
                self.cursors.extend(Cursor::read(&plain));
            }
            LiveMessage::RoomKey { key } => self.key = self.keys.open(&key).await.ok(),
            LiveMessage::Host { host } => self.host = host,
            LiveMessage::Refused { error, .. } => self.refused.push(error),
            LiveMessage::Ended { reason } => self.ended = Some(reason),
            _ => {}
        }
    }

    pub async fn stays(&mut self) {
        self.hears().await;
        if !self.is_here() {
            self.comes().await;
        }
    }
}

pub async fn all_the_same(world: &World, outsiders: &mut [&mut Outsider]) -> String {
    for _ in 0..20_000 {
        world.in_step().await;
        for outsider in outsiders.iter_mut() {
            outsider.stays().await;
        }
        let text = world.text().await;
        let same = |one: &&mut Outsider| one.copy.text() == text && one.unplaced.is_empty();
        if outsiders.iter().all(same) {
            return text;
        }
    }
    let seen: Vec<String> = outsiders.iter().map(|one| one.copy.text()).collect();
    panic!("here {:?}, outside {seen:?}", world.text().await);
}
