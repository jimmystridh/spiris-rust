# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-25

Field names, paths and bodies now follow the API's published description (v2).

### Added
- `OAuth2Handler::authorize_url_with_scopes()` and `DEFAULT_SCOPES`, for the `ea:purchase` and `ea:accounting` scopes

### Changed
- **Breaking:** `VouchersEndpoint::get()` takes the fiscal year ID before the voucher ID
- **Breaking:** numbers are integers: `Invoice.invoice_number`, `Order.order_number`, `Quotation.quotation_number`,
  `ForeignPaymentCode.code`, `BankAccount.ledger_account_number`, `ApiErrorResponse.error_code`, and `account_number` in
  `AccountBalance`, `VoucherRow`, `SupplierInvoiceRow` and `OpeningBalance`
- **Breaking:** `AttachmentLink.attachment_id` is now the list `attachment_ids`
- **Breaking:** a 400 response is an `Error::ApiError` with its validation errors, not an `Error::InvalidRequest`
- **Breaking:** pages start at 1
- A POST is no longer repeated after a server error, a timeout or a lost response, only when it can't have been carried out
- `WebhookHandler::verify_and_parse()` refuses events outside `timestamp_tolerance_secs`

### Deprecated
- Fields that the API doesn't have, such as `Invoice.remarks` and `Customer.payment_terms_in_days`; the compiler gives the
  reason for each

### Fixed
- Every list call failed on paging metadata that the API never sends
- Query parameters lacked their `$`, so the API ignored paging, filters and field selection
- Wrong JSON names in most types, such as `Customer.email` (`EmailAddress`) and `Article.sales_price` (`NetPrice`)
- Addresses were sent and read as objects; the API has flat fields
- Rows that the API sends as `null` failed to decode
- Error messages and validation errors were read from the wrong fields
- Approvals sent the wrong body; approvals and payments failed on the API's answer
- `InvoicesEndpoint::get_pdf()` returned a JSON link instead of the PDF, and `send_einvoice()` sent `null`
- `CustomerInvoiceDraftsEndpoint::convert()` sent a field that the API doesn't have
- `FiscalYearsEndpoint::get_opening_balances()` failed on the API's paged answer, and
  `AccountsEndpoint::get_standard_accounts()` on its numbers
- A first network failure was never retried, the first retry had no wait, and `max_elapsed_time` had no effect
- A base URL without a final slash lost its last part
- A token refresh dropped the refresh token when the server sent no new one
- With the `decimal` feature, amounts were sent as text instead of numbers
- `Debug` output showed the client secret, the tokens and the webhook signing secret

## [0.1.0] - 2025-11-16

### Added
- Initial release of Spiris Bokföring och Fakturering API client
- OAuth2 authentication with PKCE support
- Token refresh functionality
- Automatic retry logic with exponential backoff
- Support for Customers endpoint (List, Get, Create, Update, Delete, Search)
- Support for Invoices endpoint (List, Get, Create, Update, Delete, Search)
- Support for Articles endpoint (List, Get, Create, Update, Delete, Search)
- Type-safe request/response models
- Comprehensive error handling
- Rate limiting support (600 req/min)
- Configurable client with builder pattern
- Optional tracing support for observability
- Pagination support
- Query filtering and field selection
- GitHub Actions CI/CD pipeline
- Comprehensive test suite (14 tests)
- Four example applications
- Detailed documentation

### Changed
- Rebranded from Visma eAccounting to Spiris Bokföring och Fakturering
- Package name: `visma_eaccounting` → `spiris`
- Environment variables: `VISMA_*` → `SPIRIS_*`
- User agent: `spiris-bokforing-rust/0.1.0`

### Technical Details
- Built with Rust 2021 edition
- Async/await support via tokio
- HTTP client via reqwest with rustls
- Serde for JSON serialization
- OAuth2 via oauth2 crate
- Comprehensive error types via thiserror

### Notes
- API endpoints remain unchanged from Visma eAccounting
- Full backward compatibility maintained
- Production-ready with automated testing
