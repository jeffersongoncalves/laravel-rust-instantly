use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_instantly::{Instantly, InstantlyConfig, InstantlyError, Page};
use serde_json::{Value, json};

fn instantly() -> Instantly {
    Instantly::new(InstantlyConfig {
        api_key: "key".into(),
        ..InstantlyConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "status": "success" }));
            let instantly = instantly();
            instantly.campaigns().list(Page { limit: Some(10), ..Page::default() }).await?;
            instantly.leads().add("c1", json!({ "email": "ann@acme.com", "first_name": "Ann" })).await?;
            instantly.campaign_summary("c1", Some("2026-11-01"), None).await?;

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://api.instantly.ai/api/v1/campaign/list?limit=10&api_key=key");
            assert_eq!(
                sent[1].json::<Value>().unwrap(),
                json!({ "campaign_id": "c1", "leads": [{ "email": "ann@acme.com", "first_name": "Ann" }], "api_key": "key" })
            );
            assert_eq!(
                sent[2].json::<Value>().unwrap(),
                json!({ "campaign_id": "c1", "start_date": "2026-11-01", "api_key": "key" })
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(401)
                    .json(json!({ "error": "Invalid API key" })),
            );
            let instantly = instantly();
            assert!(matches!(
                instantly.block(&[]).await,
                Err(InstantlyError::InvalidArgument(_))
            ));
            assert!(matches!(
                instantly
                    .leads()
                    .add("c1", json!({ "first_name": "Ann" }))
                    .await,
                Err(InstantlyError::InvalidArgument(_))
            ));
            match instantly.blocklist().await {
                Err(InstantlyError::Api {
                    status, message, ..
                }) => {
                    assert_eq!((status, message.as_str()), (401, "Invalid API key"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
