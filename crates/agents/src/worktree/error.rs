use rpc::{RpcError, code};

/// The G10 refusal name for a listed Worktree whose directory is gone.
pub(crate) const MISSING_REFUSAL: &str = "worktree_missing";

/// RB3798c: every way a Worktree call fails. The wire code and the message prefix are one value
/// here, built once in `From<WorktreeError> for RpcError`.
#[derive(Debug, thiserror::Error)]
pub(crate) enum WorktreeError {
    /// The Worktree directory (or the saved cwd that stood in for it) is gone.
    #[error("worktree_missing: {0}")]
    Missing(String),
    /// AF8717k: an adopted folder a resume cannot start in, since it is gone; only Remove helps.
    #[error("worktree_gone: {0}")]
    Gone(String),
    #[error("worktree_dirty: the Worktree has changes")]
    Dirty,
    #[error("worktree_failed: {0}")]
    Failed(String),
    /// U7693: the remote did not answer, or git refused; the text is git's cause in full.
    #[error("remote_unreachable: {0}")]
    RemoteUnreachable(String),
}

impl From<WorktreeError> for RpcError {
    fn from(err: WorktreeError) -> Self {
        let message = err.to_string();
        match err {
            WorktreeError::Missing(_) | WorktreeError::Gone(_) => {
                RpcError::new(code::NOT_FOUND, message)
            }
            WorktreeError::Failed(_) | WorktreeError::RemoteUnreachable(_) => {
                RpcError::internal(message)
            }
            WorktreeError::Dirty => RpcError::conflict(message),
        }
    }
}
