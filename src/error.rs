//! Errors sent to the UI: a stable code the UI translates, plus optional details
//! (file path, OS message) shown as is.
//!
//! Every code needs an `err_<code>` entry in both languages in ui/app.js.

#[derive(Debug)]
pub struct AppError {
    pub code: &'static str,
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn new(code: &'static str, detail: impl ToString) -> Self {
        Self {
            code,
            detail: detail.to_string(),
        }
    }

    pub fn code(code: &'static str) -> Self {
        Self::new(code, "")
    }
}
