//! Ask decision models questions about shared context.
//!
//! <div class="warning">
//!
//! **Experimental.** These APIs are part of an experimental wire-protocol surface
//! and may change or be removed in future SDK or CLI releases.
//!
//! </div>

use crate::rpc::{DecisionsAskRequest, DecisionsAskResult};
use crate::{Client, Error, Result};

/// Asks decision models questions about shared context. Obtain one with
/// [`Client::decisions`].
///
/// <div class="warning">
///
/// **Experimental.** This type is part of an experimental wire-protocol surface
/// and may change or be removed in future SDK or CLI releases.
///
/// </div>
#[derive(Clone, Copy)]
pub struct ClientDecisions<'a> {
    pub(crate) client: &'a Client,
}

impl ClientDecisions<'_> {
    /// Ask a decision model yes/no, pick-one, or rating questions about
    /// shared context. Sessionless, so a host can classify or route a request
    /// before any session exists. Use [`Client::list_decision_models`] to
    /// discover the `model` ids.
    ///
    /// # Errors
    ///
    /// When the runtime rejects the request, returns an
    /// [`ErrorKind::Decision`](crate::ErrorKind::Decision) error; branch on its
    /// kind, or read the full data with [`Error::decision_error`]. Other errors
    /// are returned unchanged.
    ///
    /// <div class="warning">
    ///
    /// **Experimental.** This API is part of an experimental wire-protocol surface
    /// and may change or be removed in future SDK or CLI releases.
    ///
    /// </div>
    pub async fn ask(self, request: DecisionsAskRequest) -> Result<DecisionsAskResult> {
        self.client
            .rpc()
            .decisions()
            .ask(request)
            .await
            .map_err(Error::into_decision_error)
    }
}
