//! Quebec Law 25 confidentiality incidents (ss. 3.5 to 3.8, Regulation respecting confidentiality
//! incidents) for Laravel for Rust: enter every incident in the register, assess the risk of
//! serious injury, notify the Commission d'accès à l'information and the persons concerned (or
//! give a public notice, or defer it during an investigation), list what is past your own notice
//! target (`quebec:incidents-overdue`) and keep each entry for 5 years.

use laravel::config::{Config, Env};
use laravel::console::clap;
use laravel::container::Registrar;
use laravel::db::{self, Json, col};
use laravel::foundation::ServiceProvider;
use laravel::model::{create, model, update};
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

/// Whether the incident presents a risk of serious injury (s. 3.7): weigh the sensitivity of the
/// information, the anticipated consequences of its use and the likelihood that it will be used
/// for injurious purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    /// No risk of serious injury: record it in the register, no notice owed.
    NotSerious,
    /// Risk of serious injury: promptly notify the CAI and the persons concerned (s. 3.5).
    Serious,
}

impl Risk {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSerious => "not_serious",
            Self::Serious => "serious",
        }
    }
}

/// A confidentiality incident: access, use or communication not authorized by law, loss, or any
/// other breach of the protection of personal information (s. 3.6). Every incident goes in the
/// register, whether it presents a risk of serious injury or not (s. 3.8).
#[model(table = "quebec_incidents")]
pub struct Incident {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub circumstances: Option<String>,
    pub occurred_at: Option<Timestamp>,
    /// When the enterprise became aware of the incident.
    pub discovered_at: Timestamp,
    pub data_categories: Option<Json<Value>>,
    pub affected_persons: Option<i64>,
    /// `not_serious`, `serious`, or `None` while under assessment.
    pub risk: Option<String>,
    pub sensitivity: Option<String>,
    pub consequences: Option<String>,
    pub likelihood: Option<String>,
    pub measures: Option<String>,
    /// Your own notice target (the act says "promptly"); `None` when disabled.
    pub notice_due_at: Option<Timestamp>,
    pub cai_notified_at: Option<Timestamp>,
    pub cai_reference: Option<String>,
    pub persons_notified_at: Option<Timestamp>,
    pub persons_notice_delay_reason: Option<String>,
    pub public_notice_at: Option<Timestamp>,
    pub public_notice_reason: Option<String>,
    pub closed_at: Option<Timestamp>,
    /// 5 years after `discovered_at` (s. 11 of the regulation).
    pub keep_until: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Incident {
    fn is_serious(&self) -> bool {
        self.risk.as_deref() == Some(Risk::Serious.as_str())
    }

    /// Not assessed yet, or a risk of serious injury and the CAI not notified.
    #[must_use]
    pub fn owes_cai_notice(&self) -> bool {
        self.closed_at.is_none()
            && self.cai_notified_at.is_none()
            && (self.risk.is_none() || self.is_serious())
    }

    /// A risk of serious injury and the persons concerned neither notified, publicly told, nor
    /// deferred.
    #[must_use]
    pub fn owes_persons_notice(&self) -> bool {
        self.closed_at.is_none()
            && self.is_serious()
            && self.persons_notified_at.is_none()
            && self.public_notice_at.is_none()
            && self.persons_notice_delay_reason.is_none()
    }

    #[must_use]
    pub fn is_overdue(&self) -> bool {
        self.owes_cai_notice() && self.notice_due_at.is_some_and(|due| due < Timestamp::now())
    }
}

/// Optional details of a new incident (the register, s. 6 of the regulation).
#[derive(Debug, Clone, Default)]
pub struct Details {
    pub description: Option<String>,
    pub circumstances: Option<String>,
    pub occurred_at: Option<Timestamp>,
    pub data_categories: Option<Vec<String>>,
    pub affected_persons: Option<i64>,
    pub measures: Option<String>,
}

/// The factors of the risk assessment (s. 3.7).
#[derive(Debug, Clone, Default)]
pub struct Assessment {
    pub sensitivity: Option<String>,
    pub consequences: Option<String>,
    pub likelihood: Option<String>,
}

/// Package config, from `QUEBEC_INCIDENTS_*`.
#[derive(Debug, Clone)]
pub struct IncidentsConfig {
    /// `QUEBEC_INCIDENTS_NOTICE_TARGET_HOURS`, default 72; `0` disables it. The act asks to
    /// notify "promptly" (s. 3.5) and sets no hours: this is your own target.
    pub notice_target_hours: Option<i64>,
    /// `QUEBEC_INCIDENTS_KEEP_YEARS`, default 5 (s. 11 of the regulation).
    pub keep_years: i64,
}

fn config() -> IncidentsConfig {
    laravel::config::config()
        .section::<IncidentsConfig>()
        .clone()
}

fn not_found(incident: &Incident) -> laravel::Error {
    laravel::Error::msg(format!(
        "Incident [{}] is not assessed as a risk of serious injury: no notice is owed.",
        incident.id
    ))
}

/// Enter an incident in the register (s. 3.8), `discovered_at` defaulting to now. Take
/// reasonable measures to reduce the risk of injury and prevent new incidents (s. 3.5).
///
/// # Errors
///
/// On a date out of range, or when the insert fails.
pub async fn open(
    title: &str,
    discovered_at: Option<Timestamp>,
    details: Details,
) -> laravel::Result<Incident> {
    let config = config();
    let discovered_at = discovered_at.unwrap_or_else(Timestamp::now);
    let notice_due_at = match config.notice_target_hours {
        Some(hours) => Some(discovered_at.checked_add(hours.hours())?),
        None => None,
    };
    let keep_until = discovered_at
        .to_zoned_datetime(TimeZone::UTC)
        .checked_add(config.keep_years.years())?
        .timestamp();
    create!(Incident {
        title: title,
        description: details.description,
        circumstances: details.circumstances,
        occurred_at: details.occurred_at,
        discovered_at,
        data_categories: details.data_categories.map(|c| Json(Value::from(c))),
        affected_persons: details.affected_persons,
        risk: None::<String>,
        sensitivity: None::<String>,
        consequences: None::<String>,
        likelihood: None::<String>,
        measures: details.measures,
        notice_due_at,
        cai_notified_at: None::<Timestamp>,
        cai_reference: None::<String>,
        persons_notified_at: None::<Timestamp>,
        persons_notice_delay_reason: None::<String>,
        public_notice_at: None::<Timestamp>,
        public_notice_reason: None::<String>,
        closed_at: None::<Timestamp>,
        keep_until,
    })
    .await
}

/// Record the risk of serious injury (s. 3.7). Consult the person in charge of the protection of
/// personal information. Factors left `None` keep their value.
///
/// # Errors
///
/// When the update fails.
pub async fn assess(
    incident: &mut Incident,
    risk: Risk,
    assessment: Assessment,
) -> laravel::Result<()> {
    let sensitivity = assessment
        .sensitivity
        .or_else(|| incident.sensitivity.clone());
    let consequences = assessment
        .consequences
        .or_else(|| incident.consequences.clone());
    let likelihood = assessment
        .likelihood
        .or_else(|| incident.likelihood.clone());
    update!(incident {
        risk: Some(risk.as_str().to_owned()),
        sensitivity,
        consequences,
        likelihood,
    })
    .await
}

/// The Commission d'accès à l'information was notified (s. 3.5; content: s. 3 of the regulation).
///
/// # Errors
///
/// When the incident is not a risk of serious injury, or the update fails.
pub async fn notify_cai(
    incident: &mut Incident,
    reference: Option<&str>,
    at: Option<Timestamp>,
) -> laravel::Result<()> {
    if !incident.is_serious() {
        return Err(not_found(incident));
    }
    update!(incident {
        cai_notified_at: Some(at.unwrap_or_else(Timestamp::now)),
        cai_reference: reference.map(str::to_owned),
    })
    .await
}

/// Each person whose information is concerned was notified (s. 3.5; content: s. 4 of the
/// regulation).
///
/// # Errors
///
/// When the incident is not a risk of serious injury, or the update fails.
pub async fn notify_persons(incident: &mut Incident, at: Option<Timestamp>) -> laravel::Result<()> {
    if !incident.is_serious() {
        return Err(not_found(incident));
    }
    update!(incident {
        persons_notified_at: Some(at.unwrap_or_else(Timestamp::now)),
        persons_notice_delay_reason: None::<String>,
    })
    .await
}

/// A public notice instead of individual ones: notifying each person would cause excessive
/// hardship, contact details are missing, or time is short (s. 5 of the regulation).
///
/// # Errors
///
/// When the incident is not a risk of serious injury, or the update fails.
pub async fn notify_publicly(
    incident: &mut Incident,
    reason: &str,
    at: Option<Timestamp>,
) -> laravel::Result<()> {
    if !incident.is_serious() {
        return Err(not_found(incident));
    }
    update!(incident {
        public_notice_at: Some(at.unwrap_or_else(Timestamp::now)),
        public_notice_reason: Some(reason.to_owned()),
    })
    .await
}

/// Defer the persons' notice while it could hamper an investigation (s. 3.5, third paragraph).
///
/// # Errors
///
/// When the update fails.
pub async fn defer_persons_notice(incident: &mut Incident, reason: &str) -> laravel::Result<()> {
    update!(incident {
        persons_notice_delay_reason: Some(reason.to_owned())
    })
    .await
}

/// Close the incident.
///
/// # Errors
///
/// When the risk wasn't assessed, or the update fails.
pub async fn close(incident: &mut Incident, measures: Option<&str>) -> laravel::Result<()> {
    if incident.risk.is_none() {
        return Err(laravel::Error::msg(format!(
            "Assess the risk of incident [{}] before closing it.",
            incident.id
        )));
    }
    let measures = measures
        .map(str::to_owned)
        .or_else(|| incident.measures.clone());
    update!(incident {
        closed_at: Some(Timestamp::now()),
        measures
    })
    .await
}

fn owes_cai() -> db::Condition {
    col("cai_notified_at").is_null()
        & db::any([
            col("risk").is_null(),
            col("risk").eq(Risk::Serious.as_str()),
        ])
}

/// Open incidents that still owe a notice to the CAI or to the persons concerned, oldest first.
///
/// # Errors
///
/// When the query fails.
pub async fn pending() -> laravel::Result<Vec<Incident>> {
    let owes_persons = col("risk").eq(Risk::Serious.as_str())
        & col("persons_notified_at").is_null()
        & col("public_notice_at").is_null()
        & col("persons_notice_delay_reason").is_null();
    Incident::query()
        .filter(col("closed_at").is_null() & db::any([owes_cai(), owes_persons]))
        .order_by(Incident::discovered_at.asc())
        .get()
        .await
}

/// Incidents not assessed, or not notified to the CAI, by your notice target.
///
/// # Errors
///
/// When the query fails.
pub async fn overdue() -> laravel::Result<Vec<Incident>> {
    Incident::query()
        .filter(
            col("closed_at").is_null()
                & owes_cai()
                & col("notice_due_at").is_not_null()
                & Incident::notice_due_at.lt(Timestamp::now()),
        )
        .order_by(Incident::id.asc())
        .get()
        .await
}

/// Register entries past their keeping period (s. 11 of the regulation): you may delete them.
///
/// # Errors
///
/// When the query fails.
pub async fn expired() -> laravel::Result<Vec<Incident>> {
    Incident::query()
        .filter(Incident::keep_until.lt(Timestamp::now()))
        .order_by(Incident::id.asc())
        .get()
        .await
}

/// `quebec:incidents-overdue`.
#[derive(clap::Parser)]
#[command(
    name = "quebec:incidents-overdue",
    about = "List incidents not assessed, or not notified to the CAI, by your notice target"
)]
pub struct OverdueCommand;

#[laravel::console::command]
impl OverdueCommand {
    async fn handle(self) -> laravel::Result<()> {
        let incidents = overdue().await?;
        if incidents.is_empty() {
            println!("No overdue incidents.");
            return Ok(());
        }
        for incident in &incidents {
            let due = incident
                .notice_due_at
                .map(|at| at.to_string())
                .unwrap_or_default();
            println!("#{} {}: target {due}", incident.id, incident.title);
        }
        println!(
            "{} incident(s) past your notice target: the act asks to notify promptly (s. 3.5).",
            incidents.len()
        );
        Ok(())
    }
}

/// Registers the `quebec_incidents` migration and `quebec:incidents-overdue`.
pub struct QuebecIncidentsServiceProvider;

impl ServiceProvider for QuebecIncidentsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let hours: i64 = env
            .get("QUEBEC_INCIDENTS_NOTICE_TARGET_HOURS")
            .unwrap_or(72);
        config.set(IncidentsConfig {
            notice_target_hours: (hours > 0).then_some(hours),
            keep_years: env.get("QUEBEC_INCIDENTS_KEEP_YEARS").unwrap_or(5),
        });
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.commands().add::<OverdueCommand>();
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");
