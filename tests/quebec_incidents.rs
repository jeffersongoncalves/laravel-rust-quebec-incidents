use laravel::config::Env;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel_rust_quebec_incidents::{
    Assessment, Details, QuebecIncidentsServiceProvider, Risk, assess, close, defer_persons_notice,
    expired, notify_cai, notify_persons, notify_publicly, open, overdue, pending,
};

fn app(target: &'static str) -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("QUEBEC_INCIDENTS_NOTICE_TARGET_HOURS", target),
        ]))
        .with_providers(|providers| {
            providers.add(QuebecIncidentsServiceProvider);
        })
        .refresh_database()
        .create()
}

fn at(value: &str) -> Timestamp {
    value.parse().unwrap()
}

#[tokio::test]
async fn serious_incident_lifecycle() {
    app("72")
        .scope(async || {
            let details = Details {
                data_categories: Some(vec!["email".into(), "health".into()]),
                affected_persons: Some(1200),
                ..Details::default()
            };
            let mut leak = open("Leaked backup", Some(at("2026-01-05T10:00:00Z")), details).await?;
            assert_eq!(leak.notice_due_at, Some(at("2026-01-08T10:00:00Z")));
            assert_eq!(leak.keep_until, at("2031-01-05T10:00:00Z"));
            assert!(leak.is_overdue(), "not assessed past the target");
            assert_eq!(overdue().await?.len(), 1);

            assert!(close(&mut leak, None).await.is_err(), "assess first");
            assert!(
                notify_cai(&mut leak, None, None).await.is_err(),
                "not assessed as serious"
            );
            assess(
                &mut leak,
                Risk::Serious,
                Assessment {
                    sensitivity: Some("Health information".into()),
                    ..Assessment::default()
                },
            )
            .await?;
            assert!(leak.owes_cai_notice() && leak.owes_persons_notice());
            notify_cai(&mut leak, Some("CAI-123"), None).await?;
            assert!(overdue().await?.is_empty());

            defer_persons_notice(&mut leak, "Police investigation").await?;
            assert!(!leak.owes_persons_notice(), "deferred");
            assert!(pending().await?.is_empty());
            notify_persons(&mut leak, None).await?;
            assert!(leak.persons_notice_delay_reason.is_none());
            close(&mut leak, Some("Rotated credentials")).await?;
            assert_eq!(leak.sensitivity.as_deref(), Some("Health information"));
            assert!(expired().await?.is_empty(), "kept for 5 years");
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn not_serious_owes_no_notice_and_public_notice_counts() {
    app("0")
        .scope(async || {
            let mut minor = open(
                "Misdirected email",
                Some(at("2020-01-05T10:00:00Z")),
                Details::default(),
            )
            .await?;
            assert!(minor.notice_due_at.is_none(), "target disabled");
            assert!(!minor.is_overdue());
            assert_eq!(pending().await?.len(), 1, "not assessed yet");
            assess(&mut minor, Risk::NotSerious, Assessment::default()).await?;
            assert!(!minor.owes_cai_notice());
            assert!(
                notify_publicly(&mut minor, "Too many", None).await.is_err(),
                "no notice owed"
            );
            assert!(pending().await?.is_empty());

            let mut big = open("Exposed bucket", None, Details::default()).await?;
            assess(&mut big, Risk::Serious, Assessment::default()).await?;
            notify_cai(&mut big, None, None).await?;
            notify_publicly(&mut big, "No contact details", None).await?;
            assert!(!big.owes_persons_notice());
            assert!(pending().await?.is_empty());
            assert_eq!(expired().await?.len(), 1, "2020 + 5 years ended in 2025");
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
