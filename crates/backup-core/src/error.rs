use thiserror::Error;

pub type Result<T> = std::result::Result<T, BackupError>;

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("invalid restore path")]
    InvalidRestorePath,
    #[error("invalid contract: {0}")]
    InvalidContract(String),
    #[error("repository drive mismatch")]
    RepositoryDriveMismatch,
    #[error("missing system configuration")]
    MissingSystemConfig,
    #[error("missing record: {entity} {id}")]
    MissingRecord { entity: &'static str, id: String },
    #[error("record not found: {0}")]
    NotFound(&'static str),
    #[error("contract conversion error: {0}")]
    Contract(String),
    #[error("migration failed: {0}")]
    Migration(String),
    #[error("chunk integrity mismatch for {chunk_id}")]
    ChunkIntegrity { chunk_id: String },
    #[error("crypto error: {0}")]
    Crypto(String),
}
