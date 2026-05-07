use thiserror::Error;

// Re-exported so all domain modules can call `.extend()` on AppError
// by importing `use crate::error::ErrorExtensions`.
pub use async_graphql::ErrorExtensions;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("JWT error: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),

    #[error("Password hashing error: {0}")]
    Argon2(String),

    #[error("Internal error: {0}")]
    #[allow(dead_code)]
    Internal(String),
}

/// Convert AppError into an async-graphql Error with a `code` extension
/// so the frontend can pattern-match on error codes.
impl ErrorExtensions for AppError {
    fn extend(&self) -> async_graphql::Error {
        let code = match self {
            AppError::NotFound(_)     => "NOT_FOUND",
            AppError::Unauthorized(_) => "UNAUTHORIZED",
            AppError::Forbidden(_)    => "FORBIDDEN",
            AppError::BadRequest(_)   => "BAD_REQUEST",
            AppError::Conflict(_)     => "CONFLICT",
            AppError::Database(_)     => "DATABASE_ERROR",
            AppError::Jwt(_)          => "UNAUTHORIZED",
            AppError::Argon2(_)       => "INTERNAL_ERROR",
            AppError::Internal(_)     => "INTERNAL_ERROR",
        };

        async_graphql::Error::new(self.to_string())
            .extend_with(|_, e| e.set("code", code))
    }
}

/// Convenience alias used throughout domain resolvers.
pub type AppResult<T> = Result<T, async_graphql::Error>;

/// Trait to convert any AppError into an async-graphql Error inline.
pub trait IntoGqlError<T> {
    fn gql(self) -> AppResult<T>;
}

impl<T> IntoGqlError<T> for Result<T, AppError> {
    fn gql(self) -> AppResult<T> {
        self.map_err(|e| e.extend())
    }
}
