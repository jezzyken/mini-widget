//! The MiniMax quota API client and the parser for its response.
//!
//! Two endpoints serve the same token-plan usage data; the primary one is
//! undocumented and may move, so the fallback exists. Only the
//! `*_remaining_percent` fields carry information on this plan — every
//! `*_count` is always zero.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The undocumented primary endpoint for the token plan's remaining usage.
pub const PRIMARY_URL: &str = "https://api.minimax.io/v1/token_plan/remains";

/// The documented coding-plan endpoint, serving the same data as
/// [`PRIMARY_URL`].
pub const FALLBACK_URL: &str = "https://api.minimax.io/v1/api/openplatform/coding_plan/remains";

/// How long a single quota request may take before it is given up on.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// The model bucket the widget reports on.
const BUCKET_MODEL_NAME: &str = "general";

/// One usage window: either the rolling 5-hour window or the rolling 7-day one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QuotaWindow {
    /// Percentage of the window still available, 0–100.
    pub remaining_percent: u8,
    /// The window's status code as the API reports it.
    pub status: i32,
    /// Milliseconds until the window resets.
    pub resets_in_ms: i64,
    /// The window's end, as epoch milliseconds.
    pub end_time_ms: i64,
}

impl QuotaWindow {
    /// Whether this window should be shown: the plan is either running or
    /// exhausted. Status 3 (not applicable) and 0 (no data) are not shown.
    pub fn is_applicable(&self) -> bool {
        self.status == 1 || self.status == 2
    }

    /// Whether the window is used up.
    pub fn is_exhausted(&self) -> bool {
        self.status == 2
    }
}

/// The token plan's usage across both windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quota {
    /// The model bucket the numbers describe.
    pub model_name: String,
    /// The rolling 5-hour window.
    pub interval: QuotaWindow,
    /// The rolling 7-day window.
    pub weekly: QuotaWindow,
}

/// The API's response envelope.
///
/// `model_remains` defaults to empty so that an error body — which may carry
/// only `base_resp` — still reports the API's status message rather than a
/// JSON deserialization failure.
#[derive(Debug, Deserialize)]
struct ApiEnvelope {
    #[serde(default)]
    model_remains: Vec<ApiWindow>,
    base_resp: ApiBase,
}

/// The API's status block.
#[derive(Debug, Deserialize)]
struct ApiBase {
    status_code: i64,
    status_msg: String,
}

/// One usage window as the API reports it.
#[derive(Debug, Deserialize)]
struct ApiWindow {
    model_name: String,
    current_interval_remaining_percent: u8,
    current_interval_status: i32,
    remains_time: i64,
    end_time: i64,
    current_weekly_remaining_percent: u8,
    current_weekly_status: i32,
    weekly_remains_time: i64,
    weekly_end_time: i64,
}

/// Parses a quota response body.
///
/// Fails when the API reports a non-zero status code, when the body is
/// malformed, or when it carries no entry for the `general` bucket.
pub fn parse(body: &str) -> Result<Quota, String> {
    let envelope: ApiEnvelope =
        serde_json::from_str(body).map_err(|e| format!("failed to parse quota response: {e}"))?;

    if envelope.base_resp.status_code != 0 {
        let message = envelope.base_resp.status_msg.trim();
        return Err(if message.is_empty() {
            format!("quota api returned status {}", envelope.base_resp.status_code)
        } else {
            message.to_string()
        });
    }

    let window = envelope
        .model_remains
        .iter()
        .find(|w| w.model_name == BUCKET_MODEL_NAME)
        .ok_or_else(|| format!("quota response has no {BUCKET_MODEL_NAME} bucket"))?;

    Ok(Quota {
        model_name: window.model_name.clone(),
        interval: QuotaWindow {
            remaining_percent: window.current_interval_remaining_percent,
            status: window.current_interval_status,
            resets_in_ms: window.remains_time,
            end_time_ms: window.end_time,
        },
        weekly: QuotaWindow {
            remaining_percent: window.current_weekly_remaining_percent,
            status: window.current_weekly_status,
            resets_in_ms: window.weekly_remains_time,
            end_time_ms: window.weekly_end_time,
        },
    })
}

/// Fetches the quota from the primary endpoint, falling back to the
/// secondary one.
pub async fn fetch(key: &str) -> Result<Quota, String> {
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|e| format!("failed to build http client: {e}"))?;

    fetch_with(&client, key, &[PRIMARY_URL, FALLBACK_URL]).await
}

/// The message a failed HTTP response is reported with.
///
/// A rejected key and a rate limit are the two failures the user can act on,
/// so they are named rather than numbered.
fn message_for_status(url: &str, status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 => "key rejected".to_string(),
        429 => "rate limited, backing off".to_string(),
        _ => format!("{url} returned HTTP {status}"),
    }
}

/// Fetches the quota, trying each URL in turn.
///
/// A request that fails, answers with a non-2xx status, or returns a body
/// that does not parse moves on to the next URL. When every URL fails, the
/// error names the last failure.
pub async fn fetch_with(
    client: &reqwest::Client,
    key: &str,
    urls: &[&str],
) -> Result<Quota, String> {
    let mut last_error = format!("no quota url was tried ({} urls)", urls.len());

    for url in urls {
        let attempt = match client.get(*url).bearer_auth(key).send().await {
            Ok(response) if response.status().is_success() => match response.text().await {
                Ok(body) => parse(&body),
                Err(e) => Err(format!("failed to read response body from {url}: {e}")),
            },
            Ok(response) => Err(message_for_status(url, response.status())),
            Err(e) => Err(format!("{url} request failed: {e}")),
        };

        match attempt {
            Ok(quota) => return Ok(quota),
            Err(e) => last_error = e,
        }
    }

    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The response body captured from the live API on 2026-12-02.
    const LIVE_BODY: &str = r#"{"model_remains":[{"start_time":1796168282136,"end_time":1796186282136,"remains_time":13807397,"current_interval_total_count":0,"current_interval_usage_count":0,"model_name":"general","current_weekly_total_count":0,"current_weekly_usage_count":0,"weekly_start_time":1796131125661,"weekly_end_time":1796735925661,"weekly_remains_time":563450922,"current_interval_status":1,"current_weekly_remaining_percent":97,"current_interval_remaining_percent":95,"current_weekly_status":1}],"base_resp":{"status_code":0,"status_msg":"success"}}"#;

    /// A minimal valid body whose interval status is `status`.
    fn body_with_interval_status(status: i32) -> String {
        format!(
            r#"{{"model_remains":[{{"model_name":"general","end_time":1796186282136,"remains_time":13807397,"current_interval_status":{status},"current_weekly_remaining_percent":97,"current_interval_remaining_percent":95,"weekly_end_time":1796735925661,"weekly_remains_time":563450922,"current_weekly_status":1}}],"base_resp":{{"status_code":0,"status_msg":"success"}}}}"#
        )
    }

    #[test]
    fn parses_the_live_response() {
        let quota = parse(LIVE_BODY).expect("live body should parse");

        assert_eq!(quota.model_name, "general");
        assert_eq!(quota.interval.remaining_percent, 95);
        assert_eq!(quota.interval.status, 1);
        assert_eq!(quota.interval.resets_in_ms, 13807397);
        assert_eq!(quota.interval.end_time_ms, 1796186282136);
        assert_eq!(quota.weekly.remaining_percent, 97);
        assert_eq!(quota.weekly.status, 1);
        assert_eq!(quota.weekly.resets_in_ms, 563450922);
        assert_eq!(quota.weekly.end_time_ms, 1796735925661);
    }

    #[test]
    fn non_zero_status_code_is_an_error() {
        let body = r#"{"model_remains":[],"base_resp":{"status_code":1004,"status_msg":"bad key"}}"#;

        let err = parse(body).expect_err("non-zero status_code should fail");

        assert!(err.contains("bad key"), "error was: {err}");

        // An error body may carry no buckets at all; the status message must
        // still be what the caller sees.
        let body = r#"{"base_resp":{"status_code":1004,"status_msg":"bad key"}}"#;

        let err = parse(body).expect_err("non-zero status_code should fail");

        assert!(err.contains("bad key"), "error was: {err}");
    }

    #[test]
    fn missing_percent_field_is_an_error() {
        let body = LIVE_BODY.replace("\"current_interval_remaining_percent\":95,", "");

        assert!(parse(&body).is_err());
    }

    #[test]
    fn unknown_extra_fields_are_ignored() {
        let body = LIVE_BODY.replace(
            "\"base_resp\"",
            "\"extra_field\":123,\"base_resp\"",
        );

        assert!(parse(&body).is_ok());
    }

    #[test]
    fn empty_model_remains_is_an_error() {
        let body = r#"{"model_remains":[],"base_resp":{"status_code":0,"status_msg":"success"}}"#;

        assert!(parse(body).is_err());
    }

    #[test]
    fn missing_general_bucket_is_an_error() {
        let body = r#"{"model_remains":[{"model_name":"video","current_interval_remaining_percent":95,"current_interval_status":1,"remains_time":13807397,"end_time":1796186282136,"current_weekly_remaining_percent":97,"current_weekly_status":1,"weekly_remains_time":563450922,"weekly_end_time":1796735925661}],"base_resp":{"status_code":0,"status_msg":"success"}}"#;

        assert!(parse(body).is_err());
    }

    #[test]
    fn status_one_is_normal() {
        let quota = parse(&body_with_interval_status(1)).expect("body should parse");

        assert!(quota.interval.is_applicable());
        assert!(!quota.interval.is_exhausted());
    }

    #[test]
    fn status_two_is_exhausted() {
        let quota = parse(&body_with_interval_status(2)).expect("body should parse");

        assert!(quota.interval.is_applicable());
        assert!(quota.interval.is_exhausted());
    }

    #[test]
    fn status_three_is_not_applicable() {
        let quota = parse(&body_with_interval_status(3)).expect("body should parse");

        assert!(!quota.interval.is_applicable());
        assert!(!quota.interval.is_exhausted());
    }

    #[test]
    fn status_zero_is_not_applicable() {
        let quota = parse(&body_with_interval_status(0)).expect("body should parse");

        assert!(!quota.interval.is_applicable());
        assert!(!quota.interval.is_exhausted());
    }

    #[test]
    fn malformed_json_is_an_error() {
        assert!(parse("not json").is_err());
    }

    #[test]
    fn an_unauthorized_response_is_reported_as_a_rejected_key() {
        let message = message_for_status(PRIMARY_URL, reqwest::StatusCode::UNAUTHORIZED);

        assert_eq!(message, "key rejected");
    }

    #[test]
    fn a_rate_limited_response_is_reported_as_rate_limited() {
        let message = message_for_status(PRIMARY_URL, reqwest::StatusCode::TOO_MANY_REQUESTS);

        assert_eq!(message, "rate limited, backing off");
    }

    #[test]
    fn another_status_is_reported_with_its_number() {
        let message = message_for_status(PRIMARY_URL, reqwest::StatusCode::BAD_GATEWAY);

        assert_eq!(message, format!("{PRIMARY_URL} returned HTTP 502 Bad Gateway"));
    }

    #[test]
    fn a_status_message_is_reported_on_its_own() {
        let body = r#"{"model_remains":[],"base_resp":{"status_code":1004,"status_msg":"bad key"}}"#;

        let err = parse(body).expect_err("non-zero status_code should fail");

        assert_eq!(err, "bad key");
    }

    #[test]
    fn a_status_message_without_text_still_names_the_status_code() {
        let body = r#"{"model_remains":[],"base_resp":{"status_code":1004,"status_msg":""}}"#;

        let err = parse(body).expect_err("non-zero status_code should fail");

        assert_eq!(err, "quota api returned status 1004");
    }
}
