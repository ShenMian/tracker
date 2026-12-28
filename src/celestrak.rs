use std::{sync::LazyLock, time::Duration};

use anyhow::{Context, Result};
use tokio::fs;

use crate::config::GroupIdentifier;

/// The timeout duration for HTTP requests.
const HTTP_TIMEOUT_SECS: u64 = 10;

/// The shared HTTP client used for making requests.
static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build()
        .expect("failed to create HTTP client")
});

/// Returns SGP4 elements for the given satellite group identifier.
///
/// If cache is missing or expired, fetches elements from <https://celestrak.org>.
/// Otherwise, reads elements from the local cache.
pub async fn get_elements(
    identifier: &GroupIdentifier,
    cache_lifetime: Duration,
) -> Result<Vec<sgp4::Elements>> {
    let cache_path = std::env::temp_dir().join(format!(
        "tracker/{}.json",
        identifier.to_string().to_lowercase()
    ));
    fs::create_dir_all(cache_path.parent().unwrap()).await?;

    // Check if cache needs refresh (doesn't exist or expired)
    let needs_refresh = !fs::try_exists(&cache_path).await?
        || fs::metadata(&cache_path).await?.modified()?.elapsed()? > cache_lifetime;

    if needs_refresh {
        let elements = fetch_elements(identifier).await?;
        let json = serde_json::to_string(&elements)?;
        fs::write(&cache_path, json).await?;
        return Ok(elements);
    }

    let json = fs::read_to_string(&cache_path).await?;
    serde_json::from_str(&json).context("failed to parse cache")
}

/// Fetches SGP4 elements from <https://celestrak.org>.
async fn fetch_elements(identifier: &GroupIdentifier) -> Result<Vec<sgp4::Elements>> {
    const URL: &str = "https://celestrak.org/NORAD/elements/gp.php";

    let mut request = HTTP_CLIENT.get(URL).query(&[("FORMAT", "json")]);
    request = match identifier {
        GroupIdentifier::CosparId(id) => request.query(&[("INTDES", id)]),
        GroupIdentifier::Group(group) => request.query(&[("GROUP", group)]),
    };

    let response = request
        .send()
        .await
        .context("failed to fetch from celestrak.org")?;

    response
        .json()
        .await
        .context("failed to parse JSON from celestrak.org")
}
