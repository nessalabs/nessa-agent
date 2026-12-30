use std::fmt;

pub trait RecordText: Clone + PartialEq + Eq + Default {
    fn from_static(text: &'static str) -> Self;
}

impl RecordText for String {
    fn from_static(text: &'static str) -> Self {
        text.to_owned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeCause {
    Person,
    Reconnect,
    Helper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeFact {
    Settings,
    Close,
    Retention,
    Title,
    Forget,
    Saved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResumePending<S = String> {
    Save {
        generation: u64,
    },
    Forget {
        generation: u64,
        cause: ResumeCause,
        initiator: S,
    },
    Title {
        generation: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordStateError {
    TitlePendingMismatch,
    SavePendingStale,
}

impl fmt::Display for RecordStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TitlePendingMismatch => {
                f.write_str("pending title generation does not match saved file")
            }
            Self::SavePendingStale => {
                f.write_str("pending save generation is not newer than saved file")
            }
        }
    }
}

impl std::error::Error for RecordStateError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordState<S = String> {
    pub(crate) row: Option<RowState<S>>,
    pub(crate) file: Option<FileState<S>>,
    pub(crate) pending: Option<ResumePending<S>>,
    pub(crate) retention: Retention,
}

impl<S> RecordState<S> {
    pub fn try_new(
        row: Option<RowState<S>>,
        file: Option<FileState<S>>,
        pending: Option<ResumePending<S>>,
        retention: Retention,
    ) -> Result<Self, RecordStateError> {
        if let Some(ResumePending::Title { generation }) = &pending {
            if !file
                .as_ref()
                .is_some_and(|saved| saved.generation == *generation)
            {
                return Err(RecordStateError::TitlePendingMismatch);
            }
        }
        if let Some(ResumePending::Save { generation }) = &pending {
            if file
                .as_ref()
                .is_some_and(|saved| !save_still_applies(saved.generation, *generation))
            {
                return Err(RecordStateError::SavePendingStale);
            }
        }
        Ok(Self {
            row,
            file,
            pending,
            retention,
        })
    }

    pub fn empty(retention: Retention) -> Self {
        Self {
            row: None,
            file: None,
            pending: None,
            retention,
        }
    }

    pub fn row(&self) -> Option<&RowState<S>> {
        self.row.as_ref()
    }

    pub fn file(&self) -> Option<&FileState<S>> {
        self.file.as_ref()
    }

    pub fn pending(&self) -> Option<&ResumePending<S>> {
        self.pending.as_ref()
    }

    pub fn retention(&self) -> Retention {
        self.retention
    }

    pub fn into_parts(self) -> RecordStateParts<S> {
        (self.row, self.file, self.pending, self.retention)
    }
}

pub type RecordStateParts<S = String> = (
    Option<RowState<S>>,
    Option<FileState<S>>,
    Option<ResumePending<S>>,
    Retention,
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowState<S = String> {
    pub title: S,
    pub ended: bool,
    pub saved_memory: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileState<S = String> {
    pub generation: u64,
    pub title: S,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retention {
    pub stores_saves: bool,
    pub retained: bool,
    pub frozen: bool,
}

impl Retention {
    pub fn off() -> Self {
        Self {
            stores_saves: false,
            retained: false,
            frozen: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ack {
    Ok,
    Refused,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordEvent<S = String> {
    Open { title: S },
    Adopt { helper_title: S },
    InventoryRunning { helper_title: S },
    InventoryExited,
    InventoryDropped,
    RenameRequest { title: S, initiator: S },
    RenameAccepted { title: S, initiator: S },
    TitleReconciled { title: S },
    CloseRequest { initiator: S },
    CloseAck { outcome: Ack, initiator: S },
    Exited,
    ThreadEnded,
    DeferTermination,
    ResumeClear,
    SaveReport,
    ResumeOff { initiator: S, cause: ResumeCause },
    ResumeOn,
    Reconnect { bring_back: bool },
    RestoreFailed,
    ForgetSaved { initiator: S },
    Reconcile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask<S = String> {
    Rename { title: S },
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<S = String> {
    Pending(Option<ResumePending<S>>),
    RemoveFile,
    WriteTitle(S),
    SaveFile {
        title: S,
        generation: u64,
        resumed: bool,
    },
    Audit {
        fact: ResumeFact,
        cause: ResumeCause,
        initiator: S,
        before: S,
        after: S,
    },
    ShowTitle(S),
    DropSavedMemory,
    Ask(Ask<S>),
    RetryClose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step<S = String> {
    Next {
        state: RecordState<S>,
        effects: Vec<Effect<S>>,
    },
    Closing,
}

pub fn agrees<S>(state: &RecordState<S>) -> bool {
    if let Some(ResumePending::Title { generation }) = &state.pending {
        if !state
            .file
            .as_ref()
            .is_some_and(|file| file.generation == *generation)
        {
            return false;
        }
    }
    if let Some(ResumePending::Save { generation }) = &state.pending {
        if state
            .file
            .as_ref()
            .is_some_and(|file| !save_still_applies(file.generation, *generation))
        {
            return false;
        }
    }
    if state.row.is_none() {
        return state.row.as_ref().is_none_or(|row| !row.saved_memory);
    }
    true
}

pub fn forget_still_applies(file: u64, gap: u64) -> bool {
    file <= gap
}

pub fn save_still_applies(file: u64, gap: u64) -> bool {
    file < gap
}
