![Laravel Rust Instantly](banners/laravel-rust-instantly.png)

# Laravel Rust Instantly

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-instantly?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-instantly/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-instantly/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-instantly/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-instantly?style=flat-square)](LICENSE.md)

[Instantly.ai](https://instantly.ai/) API v1 client for [Laravel for Rust](https://laravel.com/rust): campaigns, leads, sending accounts and warmup, campaign analytics and the blocklist.

Rust port of [jeffersongoncalves/laravel-instantly](https://github.com/jeffersongoncalves/laravel-instantly). Analytics and blocklist calls sit on the client itself (`campaign_summary`, `block`).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-instantly = { git = "https://github.com/jeffersongoncalves/laravel-rust-instantly" }
```

```rust
providers.add(laravel_rust_instantly::InstantlyServiceProvider);
```

| Env | Default | |
|---|---|---|
| `INSTANTLY_API_KEY` | empty | Sent as `api_key` (query on GET, body on POST) |
| `INSTANTLY_BASE_URL` | `https://api.instantly.ai/api/v1` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_instantly::{Instantly, Page};
use serde_json::json;

async fn outreach(instantly: Inject<Instantly>) -> laravel::Result<()> {
    let campaigns = instantly.campaigns().list(Page { limit: Some(20), ..Page::default() }).await?;
    instantly
        .leads()
        .add("CAMPAIGN_ID", json!({ "email": "ann@acme.com", "first_name": "Ann", "company_name": "Acme" }))
        .await?;
    instantly.campaigns().launch("CAMPAIGN_ID").await?;
    let stats = instantly.campaign_summary("CAMPAIGN_ID", Some("2026-11-01"), None).await?;
    instantly.block(&["competitor.com"]).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `campaigns()` | `list(page)`, `get(id)`, `status(id)`, `launch(id)`, `pause(id)` |
| `leads()` | `list(campaign, page)`, `add(campaign, lead)`, `delete(campaign, email)`, `status(campaign, email)` |
| `accounts()` | `list(page)`, `status(email)`, `warmup_status(email)` |
| `campaign_summary`, `campaign_steps`, `account_count` | analytics |
| `blocklist()`, `block(entries)` | |

Every call returns the API's JSON as `serde_json::Value`; `get`/`post` reach any other endpoint.

## Errors

`Result<Value, InstantlyError>`: `InvalidArgument` (lead without `email`, empty blocklist; nothing was sent), `Api { status, message, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
