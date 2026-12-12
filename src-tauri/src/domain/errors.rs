use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("El término canónico no puede estar vacío")]
    EmptyCanonicalTerm,
    #[error("La prioridad debe estar entre 1 y 10 (recibido: {0})")]
    InvalidPriority(u8),
    #[error("La URL base de conexión LAN no es válida: {0}")]
    InvalidBaseUrl(String),
    #[error("El patrón regex del perfil no es válido: {0}")]
    InvalidProfilePattern(String),
}
