# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Field names, paths and bodies now follow the API's published description (v2).

### Added
- `OAuth2Handler::authorize_url_with_scopes()` and `DEFAULT_SCOPES`, for the `ea:purchase` and `ea:accounting` scopes

### Changed
- A POST is no longer repeated after a server error, a timeout or a lost response, only when it can't have been carried out
- `WebhookHandler::verify_and_parse()` refuses events outside `timestamp_tolerance_secs`

### Fixed
- A first network failure was never retried, the first retry had no wait, and `max_elapsed_time` had no effect
- A token refresh dropped the refresh token when the server sent no new one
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
