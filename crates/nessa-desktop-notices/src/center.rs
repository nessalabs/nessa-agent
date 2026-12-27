use crate::domain::{Notice, NoticeAccess, NoticeId};

pub trait NoticeCenter: Send + Sync {
    fn access(&self) -> NoticeAccess;
    fn ask(&self) -> NoticeAccess;
    fn post(&self, notice: &Notice) -> Result<(), String>;
    fn withdraw(&self, id: &NoticeId) -> Result<(), String>;
    fn withdraw_all(&self) -> Result<(), String>;
}

pub trait NoticeOpened: Send + Sync {
    fn opened(&self, target: &str);
}

pub struct NoNoticeCenter;

impl NoticeCenter for NoNoticeCenter {
    fn access(&self) -> NoticeAccess {
        NoticeAccess::Unsupported
    }
    fn ask(&self) -> NoticeAccess {
        NoticeAccess::Unsupported
    }
    fn post(&self, _notice: &Notice) -> Result<(), String> {
        Err("this host shows no notices".to_owned())
    }
    fn withdraw(&self, _id: &NoticeId) -> Result<(), String> {
        Ok(())
    }
    fn withdraw_all(&self) -> Result<(), String> {
        Ok(())
    }
}
