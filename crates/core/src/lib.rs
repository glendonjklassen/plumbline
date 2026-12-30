pub mod akjv;
pub mod alignment;
pub mod backup;
pub mod canon;
pub mod church;
pub mod civil;
pub mod config;
pub mod corpus;
pub mod devotional;
pub mod export;
pub mod font;
pub mod greek;
pub mod hebrew;
pub mod home;
pub mod hymnal;
pub mod i18n;
pub mod memory;
pub mod merge;
pub mod notes;
pub mod original;
pub mod panel;
pub mod plan;
pub mod prayer;
pub mod reading;
pub mod reference;
pub mod renderings;
pub mod rows;
pub mod search;
pub mod session_slot;
pub mod standing;
pub mod store;
pub mod strongs;
pub mod sword;
pub mod tag;
pub mod theme;
pub mod thread;
pub mod tombstone;
pub mod usernote;
pub mod versification;
pub mod weave;

pub use corpus::{Corpus, Token, Verse};
pub use reference::VRef;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("i/o error reading {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("parse error: {0}")]
    Parse(String),
    #[error("corpus error: {0}")]
    Corpus(String),
}
