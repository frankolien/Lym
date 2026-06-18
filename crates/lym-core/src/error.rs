use thiserror::Error;

pub type Result<T> = std::result::Result<T, LymError>;

#[derive(Debug, Error)]
pub enum LymError {
    #[error("data error: {0}")]
    Data(String),

    #[error("execution error: {0}")]
    Execution(String),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("insufficient funds: needed {needed:.2}, have {available:.2}")]
    InsufficientFunds { needed: f64, available: f64 },

    #[error("risk limit breached: {0}")]
    RiskBreach(String),

    #[error("{provider} adapter is not implemented yet: {detail}")]
    NotImplemented {
        provider: &'static str,
        detail: String,
    },

    #[error("{0}")]
    Other(String),
}
