![Laravel Rust Quebec Incidents](banners/laravel-rust-quebec-incidents.png)

# Laravel Rust Quebec Incidents

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-quebec-incidents?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-quebec-incidents/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-quebec-incidents/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-quebec-incidents/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-quebec-incidents?style=flat-square)](LICENSE.md)

Quebec Law 25 confidentiality incidents (ss. 3.5 to 3.8, Regulation respecting confidentiality incidents) for [Laravel for Rust](https://laravel.com/rust): enter every incident in the register, assess the risk of serious injury, notify the Commission d'accès à l'information (CAI) and the persons concerned, or give a public notice, or defer the persons' notice during an investigation, list what is past your own notice target and keep each entry for 5 years.

Rust port of [jeffersongoncalves/laravel-quebec-incidents](https://github.com/jeffersongoncalves/laravel-quebec-incidents).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.
>
> This crate gives you tooling. It does not make you compliant on its own.

## Installation

```toml
[dependencies]
laravel-rust-quebec-incidents = { git = "https://github.com/jeffersongoncalves/laravel-rust-quebec-incidents" }
```

```rust
providers.add(laravel_rust_quebec_incidents::QuebecIncidentsServiceProvider); // migration + quebec:incidents-overdue
```

| Env | Default | |
|---|---|---|
| `QUEBEC_INCIDENTS_NOTICE_TARGET_HOURS` | `72` | The act asks to notify "promptly" (s. 3.5) and sets no hours: this is your own target. `0` disables it |
| `QUEBEC_INCIDENTS_KEEP_YEARS` | `5` | How long each register entry is kept (s. 11 of the regulation) |

## Usage

```rust
use laravel_rust_quebec_incidents::{self as incidents, Assessment, Details, Risk};

let mut leak = incidents::open("Leaked backup", None, Details {
    data_categories: Some(vec!["email".into(), "health".into()]),
    affected_persons: Some(1200),
    ..Details::default()
}).await?;

incidents::assess(&mut leak, Risk::Serious, Assessment {   // s. 3.7
    sensitivity: Some("Health information".into()),
    consequences: Some("Identity theft".into()),
    likelihood: Some("High".into()),
}).await?;

incidents::notify_cai(&mut leak, Some("CAI-123"), None).await?;   // s. 3.5
incidents::notify_persons(&mut leak, None).await?;
// or: incidents::notify_publicly(&mut leak, "No contact details", None).await?;
// or: incidents::defer_persons_notice(&mut leak, "Police investigation").await?;
incidents::close(&mut leak, Some("Rotated credentials")).await?;

incidents::pending().await?;   // still owing a CAI or persons notice
incidents::overdue().await?;   // not assessed, or the CAI not notified, by your target
incidents::expired().await?;   // past keep_until: you may delete them
```

`Risk::NotSerious` goes in the register and owes no notice. `leak.owes_cai_notice()`, `leak.owes_persons_notice()` and `leak.is_overdue()` read the state of one incident.

```bash
your-app quebec:incidents-overdue
```

## Errors

Every function returns `laravel::Result`: notices for an incident not assessed as `Risk::Serious`, and closing an incident before assessing it, are errors. Differences from the PHP package: no events (call `overdue()` or `pending()`), and the notice target is in hours.

## Testing

```bash
cargo test
```

On Windows, run the database tests in Docker (`rust:1`); SQLite paths on `D:\` trip the test database.

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
