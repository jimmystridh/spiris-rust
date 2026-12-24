//! Approval endpoints API.

use crate::client::Client;
use crate::error::Result;
use crate::types::flag_as_number;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ApprovalAction {
    /// Approves (`true`) or rejects (`false`). The API requires it.
    #[serde(
        rename = "DocumentApprovalStatus",
        default,
        with = "approval_status",
        skip_serializing_if = "Option::is_none"
    )]
    pub is_approved: Option<bool>,
    /// Why the document is rejected.
    #[serde(rename = "RejectionMessage", skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

flag_as_number!(approval_status { true => 1, false => 2 });

pub struct ApprovalsEndpoint<'a> {
    client: &'a Client,
}

impl<'a> ApprovalsEndpoint<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        Self { client }
    }

    pub async fn approve_vat_report(&self, id: &str, action: &ApprovalAction) -> Result<()> {
        self.client
            .put_ignoring_response(&format!("/approval/vatreport/{}", id), action)
            .await
    }

    pub async fn approve_supplier_invoice(&self, id: &str, action: &ApprovalAction) -> Result<()> {
        self.client
            .put_ignoring_response(&format!("/approval/supplierinvoice/{}", id), action)
            .await
    }
}
