use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::gateways::PaymentGatewayPort;
use orbis_domain::entities::integration_pipeline::CheckoutLinkResult;
use orbis_domain::errors::DomainError;
use reqwest::{Client, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const MOYASAR_URL: &str = "https://api.moyasar.com/v1/payments";
const STRIPE_URL: &str = "https://api.stripe.com/v1/payment_intents";

/// Unified payment gateway driver covering native Stripe, native Moyasar,
/// and any configurable REST gateway or digital wallet.
pub enum PaymentDriver {
    Moyasar {
        secret_key: String,
        client: Client,
    },
    Stripe {
        secret_key: String,
        client: Client,
    },
    GenericRest {
        provider_name: String,
        secret_key: String,
        api_url: String,
        status_url: Option<String>,
        auth_scheme: String,
        auth_header: Option<String>,
        use_minor_units: bool,
        client: Client,
    },
}

impl PaymentDriver {
    pub fn from_config(
        provider_name: &str,
        secret_key: String,
        settings: &Value,
    ) -> Result<Self, DomainError> {
        let client = Client::new();
        match provider_name.to_ascii_lowercase().as_str() {
            "stripe" => Ok(Self::Stripe { secret_key, client }),
            "moyasar" => Ok(Self::Moyasar { secret_key, client }),
            _ => {
                let default_url = match provider_name.to_ascii_lowercase().as_str() {
                    "tabby" => Some("https://api.tabby.ai/api/v2/checkout"),
                    "tamara" => Some("https://api.tamara.co/checkout"),
                    "hyperpay" => Some("https://eu-prod.oppwa.com/v1/payments"),
                    _ => None,
                };
                let api_url = settings
                    .get("api_url")
                    .or_else(|| settings.get("payment_endpoint"))
                    .or_else(|| settings.get("base_url"))
                    .or_else(|| settings.get("endpoint_url"))
                    .or_else(|| settings.get("gateway_host"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
                    .or(default_url)
                    .ok_or_else(|| {
                        DomainError::Validation(format!(
                            "Payment gateway '{provider_name}' requires a valid api_url in settings"
                        ))
                    })?
                    .trim_end_matches('/')
                    .to_string();
                let status_url = settings
                    .get("status_url")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
                    .map(|url| url.trim_end_matches('/').to_string());
                let auth_scheme = settings
                    .get("auth_scheme")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "bearer".to_string());
                let auth_header = settings
                    .get("auth_header")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let use_minor_units = settings
                    .get("use_minor_units")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                Ok(Self::GenericRest {
                    provider_name: provider_name.to_string(),
                    secret_key,
                    api_url,
                    status_url,
                    auth_scheme,
                    auth_header,
                    use_minor_units,
                    client,
                })
            }
        }
    }

    fn scope(&self) -> String {
        let raw = match self {
            Self::Moyasar { secret_key, .. } => secret_key.clone(),
            Self::Stripe { secret_key, .. } => format!("stripe:{secret_key}"),
            Self::GenericRest {
                provider_name,
                api_url,
                secret_key,
                ..
            } => format!("{provider_name}:{api_url}:{secret_key}"),
        };
        hex::encode(Sha256::digest(raw.as_bytes()))
    }

    fn validate_scope(&self, expected: &str) -> Result<(), DomainError> {
        if self.scope() == expected {
            Ok(())
        } else {
            Err(DomainError::Conflict(
                "Gateway credentials changed; reconcile this attempt with its original account"
                    .into(),
            ))
        }
    }

    async fn find_paid(
        &self,
        idempotency_key: Uuid,
        amount_minor: i64,
        currency: &str,
    ) -> Result<Option<String>, DomainError> {
        match self {
            Self::Moyasar { secret_key, client } => {
                let resp = client
                    .get(format!("{MOYASAR_URL}/{idempotency_key}"))
                    .basic_auth(secret_key, Some(""))
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| DomainError::Validation(format!("Moyasar lookup failed: {e}")))?;
                if resp.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !resp.status().is_success() {
                    return Err(DomainError::Validation(format!(
                        "Moyasar lookup failed with HTTP {}",
                        resp.status()
                    )));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid Moyasar response: {e}"))
                })?;
                validate_moyasar(&body, idempotency_key, amount_minor, currency).map(Some)
            }
            Self::Stripe { secret_key, client } => {
                let query = format!("metadata['orbis_payment_id']:'{idempotency_key}'");
                let resp = client
                    .get(format!("{STRIPE_URL}/search"))
                    .bearer_auth(secret_key)
                    .query(&[("query", query.as_str()), ("limit", "1")])
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| DomainError::Validation(format!("Stripe lookup failed: {e}")))?;
                if resp.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !resp.status().is_success() {
                    return Err(DomainError::Validation(format!(
                        "Stripe lookup failed with HTTP {}",
                        resp.status()
                    )));
                }
                let payload: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid Stripe response: {e}"))
                })?;
                let Some(intent) = payload["data"].as_array().and_then(|a| a.first()) else {
                    return Ok(None);
                };
                if intent["status"].as_str() != Some("succeeded") {
                    return Ok(None);
                }
                validate_stripe_intent(intent, Some(idempotency_key), amount_minor, currency)
                    .map(Some)
            }
            Self::GenericRest {
                provider_name,
                secret_key,
                api_url,
                status_url,
                auth_scheme,
                auth_header,
                client,
                ..
            } => {
                let base = status_url.as_deref().unwrap_or(api_url);
                let resp = apply_generic_auth(
                    client.get(format!("{base}/{idempotency_key}")),
                    auth_scheme,
                    auth_header.as_deref(),
                    secret_key,
                )
                .timeout(std::time::Duration::from_secs(15))
                .send()
                .await
                .map_err(|e| {
                    DomainError::Validation(format!("{provider_name} lookup failed: {e}"))
                })?;
                if resp.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !resp.status().is_success() {
                    return Err(DomainError::Validation(format!(
                        "{provider_name} lookup failed with HTTP {}",
                        resp.status()
                    )));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid {provider_name} response: {e}"))
                })?;
                validate_generic_payment(&body, provider_name).map(Some)
            }
        }
    }
}

#[async_trait]
impl PaymentGatewayPort for PaymentDriver {
    async fn account_scope(&self, _ctx: &RequestContext) -> Result<String, DomainError> {
        Ok(self.scope())
    }

    async fn lookup_paid_payment(
        &self,
        _ctx: &RequestContext,
        amount: f64,
        currency: &str,
        id: Uuid,
        account_scope: &str,
    ) -> Result<Option<String>, DomainError> {
        self.validate_scope(account_scope)?;
        let minor = amount_in_minor_units(amount, currency)?;
        self.find_paid(id, minor, currency).await
    }

    async fn process_payment(
        &self,
        _ctx: &RequestContext,
        amount: f64,
        currency: &str,
        source: &str,
        idempotency_key: Uuid,
        account_scope: &str,
    ) -> Result<String, DomainError> {
        self.validate_scope(account_scope)?;
        let amount_minor = amount_in_minor_units(amount, currency)?;
        if let Some(existing) = self
            .find_paid(idempotency_key, amount_minor, currency)
            .await?
        {
            return Ok(existing);
        }

        match self {
            Self::Moyasar { secret_key, client } => {
                let source_val: Value = serde_json::from_str(source)
                    .unwrap_or_else(|_| json!({"type": "token", "token": source}));
                let payload = json!({
                    "given_id": idempotency_key,
                    "amount": amount_minor,
                    "currency": currency,
                    "source": source_val,
                    "description": "Orbis payment"
                });
                let resp = client
                    .post(MOYASAR_URL)
                    .basic_auth(secret_key, Some(""))
                    .timeout(std::time::Duration::from_secs(15))
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| {
                        DomainError::Validation(format!(
                            "Moyasar request failed; retry with same idempotency key: {e}"
                        ))
                    })?;
                if !resp.status().is_success() {
                    if let Some(id) = self
                        .find_paid(idempotency_key, amount_minor, currency)
                        .await?
                    {
                        return Ok(id);
                    }
                    return Err(DomainError::Validation(format!(
                        "Moyasar payment failed with HTTP {}",
                        resp.status()
                    )));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid Moyasar response: {e}"))
                })?;
                validate_moyasar(&body, idempotency_key, amount_minor, currency)
            }
            Self::Stripe { secret_key, client } => {
                let trimmed = source.trim();
                if trimmed.starts_with("pi_") {
                    let resp = client
                        .get(format!("{STRIPE_URL}/{trimmed}"))
                        .bearer_auth(secret_key)
                        .timeout(std::time::Duration::from_secs(15))
                        .send()
                        .await
                        .map_err(|e| {
                            DomainError::Validation(format!("Stripe lookup failed: {e}"))
                        })?;
                    if !resp.status().is_success() {
                        return Err(DomainError::Validation(format!(
                            "Stripe PaymentIntent lookup failed with HTTP {}",
                            resp.status()
                        )));
                    }
                    let mut intent: Value = resp.json().await.map_err(|e| {
                        DomainError::Validation(format!("Invalid Stripe response: {e}"))
                    })?;
                    if intent["status"].as_str() == Some("requires_confirmation") {
                        let confirm = client
                            .post(format!("{STRIPE_URL}/{trimmed}/confirm"))
                            .bearer_auth(secret_key)
                            .header("Idempotency-Key", idempotency_key.to_string())
                            .timeout(std::time::Duration::from_secs(15))
                            .send()
                            .await
                            .map_err(|e| {
                                DomainError::Validation(format!("Stripe confirm failed: {e}"))
                            })?;
                        if !confirm.status().is_success() {
                            return Err(DomainError::Validation(format!(
                                "Stripe confirm failed with HTTP {}",
                                confirm.status()
                            )));
                        }
                        intent = confirm.json().await.map_err(|e| {
                            DomainError::Validation(format!("Invalid Stripe confirm response: {e}"))
                        })?;
                    }
                    return validate_stripe_intent(&intent, None, amount_minor, currency);
                }

                let pm = serde_json::from_str::<Value>(trimmed)
                    .ok()
                    .and_then(|v| {
                        v["payment_method"]
                            .as_str()
                            .or_else(|| v["id"].as_str())
                            .or_else(|| v["token"].as_str())
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| trimmed.to_string());
                let amount_str = amount_minor.to_string();
                let currency_lower = currency.to_ascii_lowercase();
                let idem_str = idempotency_key.to_string();
                let mut form: Vec<(&str, &str)> = vec![
                    ("amount", &amount_str),
                    ("currency", &currency_lower),
                    ("confirm", "true"),
                    ("automatic_payment_methods[enabled]", "true"),
                    ("automatic_payment_methods[allow_redirects]", "never"),
                    ("description", "Orbis payment"),
                    ("metadata[orbis_payment_id]", &idem_str),
                ];
                if pm.starts_with("tok_") || pm.starts_with("src_") {
                    form.push(("payment_method_data[type]", "card"));
                    form.push(("payment_method_data[card][token]", &pm));
                } else {
                    form.push(("payment_method", &pm));
                }
                let resp = client
                    .post(STRIPE_URL)
                    .bearer_auth(secret_key)
                    .header("Idempotency-Key", &idem_str)
                    .form(&form)
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| {
                        DomainError::Validation(format!(
                            "Stripe request failed; retry with same idempotency key: {e}"
                        ))
                    })?;
                if !resp.status().is_success() {
                    if let Some(id) = self
                        .find_paid(idempotency_key, amount_minor, currency)
                        .await?
                    {
                        return Ok(id);
                    }
                    return Err(DomainError::Validation(format!(
                        "Stripe payment failed with HTTP {}",
                        resp.status()
                    )));
                }
                let intent: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid Stripe response: {e}"))
                })?;
                validate_stripe_intent(&intent, Some(idempotency_key), amount_minor, currency)
            }
            Self::GenericRest {
                provider_name,
                secret_key,
                api_url,
                auth_scheme,
                auth_header,
                use_minor_units,
                client,
                ..
            } => {
                let amount_val = if *use_minor_units {
                    json!(amount_minor)
                } else {
                    json!(amount)
                };
                let payload = json!({
                    "idempotency_key": idempotency_key,
                    "amount": amount_val,
                    "currency": currency,
                    "source": source,
                    "description": "Orbis payment"
                });
                let resp = apply_generic_auth(
                    client.post(api_url),
                    auth_scheme,
                    auth_header.as_deref(),
                    secret_key,
                )
                .header("Idempotency-Key", idempotency_key.to_string())
                .timeout(std::time::Duration::from_secs(15))
                .json(&payload)
                .send()
                .await
                .map_err(|e| {
                    DomainError::Validation(format!("{provider_name} request failed: {e}"))
                })?;
                if !resp.status().is_success() {
                    return Err(DomainError::Validation(format!(
                        "{provider_name} payment failed with HTTP {}",
                        resp.status()
                    )));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid {provider_name} response: {e}"))
                })?;
                validate_generic_payment(&body, provider_name)
            }
        }
    }

    async fn create_checkout_session(
        &self,
        _ctx: &RequestContext,
        amount: f64,
        currency: &str,
        description: &str,
        success_url: &str,
        cancel_url: &str,
        payment_id: Uuid,
    ) -> Result<CheckoutLinkResult, DomainError> {
        let amount_minor = amount_in_minor_units(amount, currency)?;
        match self {
            Self::Stripe { secret_key, client } => {
                let amount_str = amount_minor.to_string();
                let currency_lower = currency.to_ascii_lowercase();
                let payment_id_str = payment_id.to_string();
                let form = [
                    ("mode", "payment"),
                    ("success_url", success_url),
                    ("cancel_url", cancel_url),
                    ("client_reference_id", &payment_id_str),
                    ("metadata[orbis_payment_id]", &payment_id_str),
                    (
                        "payment_intent_data[metadata][orbis_payment_id]",
                        &payment_id_str,
                    ),
                    ("line_items[0][price_data][currency]", &currency_lower),
                    ("line_items[0][price_data][unit_amount]", &amount_str),
                    ("line_items[0][price_data][product_data][name]", description),
                    ("line_items[0][quantity]", "1"),
                ];
                let resp = client
                    .post("https://api.stripe.com/v1/checkout/sessions")
                    .bearer_auth(secret_key)
                    .header("Idempotency-Key", payment_id_str.clone())
                    .timeout(std::time::Duration::from_secs(15))
                    .form(&form)
                    .send()
                    .await
                    .map_err(|e| DomainError::Validation(format!("Stripe checkout failed: {e}")))?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let err_body = resp.json::<Value>().await.ok();
                    let detail = err_body
                        .as_ref()
                        .and_then(|v| {
                            v["error"]["message"]
                                .as_str()
                                .or_else(|| v["message"].as_str())
                        })
                        .unwrap_or("");
                    return Err(DomainError::Validation(if detail.is_empty() {
                        format!("Stripe checkout session failed with HTTP {status}")
                    } else {
                        format!("Stripe: {detail}")
                    }));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid Stripe checkout response: {e}"))
                })?;
                let checkout_url = body["url"]
                    .as_str()
                    .filter(|u| !u.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation("Stripe checkout response missing URL".into())
                    })?
                    .to_string();
                let external_reference = body["id"].as_str().unwrap_or_default().to_string();
                Ok(CheckoutLinkResult {
                    payment_id,
                    provider_id: "stripe".into(),
                    checkout_url,
                    external_reference,
                })
            }
            Self::Moyasar { secret_key, client } => {
                let payload = json!({
                    "amount": amount_minor,
                    "currency": currency.to_ascii_uppercase(),
                    "description": description,
                    "callback_url": success_url,
                    "metadata": { "orbis_payment_id": payment_id.to_string() }
                });
                let resp = client
                    .post("https://api.moyasar.com/v1/invoices")
                    .basic_auth(secret_key, Some(""))
                    .timeout(std::time::Duration::from_secs(15))
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| DomainError::Validation(format!("Moyasar invoice failed: {e}")))?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let err_body = resp.json::<Value>().await.ok();
                    let detail = err_body
                        .as_ref()
                        .and_then(|v| {
                            v["message"]
                                .as_str()
                                .or_else(|| v["error"]["message"].as_str())
                        })
                        .unwrap_or("");
                    return Err(DomainError::Validation(if detail.is_empty() {
                        format!("Moyasar invoice failed with HTTP {status}")
                    } else {
                        format!("Moyasar: {detail}")
                    }));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Invalid Moyasar invoice response: {e}"))
                })?;
                let checkout_url = body["url"]
                    .as_str()
                    .filter(|u| !u.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation("Moyasar invoice response missing URL".into())
                    })?
                    .to_string();
                let external_reference = body["id"].as_str().unwrap_or_default().to_string();
                Ok(CheckoutLinkResult {
                    payment_id,
                    provider_id: "moyasar".into(),
                    checkout_url,
                    external_reference,
                })
            }
            Self::GenericRest {
                provider_name,
                secret_key,
                api_url,
                auth_scheme,
                auth_header,
                use_minor_units,
                client,
                ..
            } => {
                let amount_json = if *use_minor_units {
                    json!(amount_minor)
                } else {
                    json!(amount)
                };
                let payload = json!({
                    "amount": amount_json,
                    "currency": currency.to_ascii_uppercase(),
                    "description": description,
                    "success_url": success_url,
                    "cancel_url": cancel_url,
                    "reference": payment_id.to_string()
                });
                let req = apply_generic_auth(
                    client
                        .post(api_url)
                        .timeout(std::time::Duration::from_secs(15)),
                    auth_scheme,
                    auth_header.as_deref(),
                    secret_key,
                )
                .json(&payload);
                let resp = req.send().await.map_err(|e| {
                    DomainError::Validation(format!("{provider_name} checkout failed: {e}"))
                })?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let err_body = resp.json::<Value>().await.ok();
                    let detail = err_body
                        .as_ref()
                        .and_then(|v| {
                            v["message"]
                                .as_str()
                                .or_else(|| v["error"]["message"].as_str())
                        })
                        .unwrap_or("");
                    return Err(DomainError::Validation(if detail.is_empty() {
                        format!("{provider_name} checkout failed with HTTP {status}")
                    } else {
                        format!("{provider_name}: {detail}")
                    }));
                }
                let body: Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!(
                        "Invalid {provider_name} checkout response: {e}"
                    ))
                })?;
                let checkout_url = body["checkout_url"]
                    .as_str()
                    .or_else(|| body["url"].as_str())
                    .or_else(|| body["payment_url"].as_str())
                    .or_else(|| body["redirect_url"].as_str())
                    .filter(|u| !u.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation(format!(
                            "{provider_name} checkout response missing checkout URL"
                        ))
                    })?
                    .to_string();
                let external_reference = body["id"]
                    .as_str()
                    .or_else(|| body["reference"].as_str())
                    .unwrap_or_default()
                    .to_string();
                Ok(CheckoutLinkResult {
                    payment_id,
                    provider_id: provider_name.clone(),
                    checkout_url,
                    external_reference,
                })
            }
        }
    }
}

fn apply_generic_auth(
    builder: RequestBuilder,
    scheme: &str,
    auth_header: Option<&str>,
    secret_key: &str,
) -> RequestBuilder {
    match scheme {
        "basic" => builder.basic_auth(secret_key, Some("")),
        "header" => builder.header(auth_header.unwrap_or("X-Api-Key"), secret_key),
        _ => builder.bearer_auth(secret_key),
    }
}

pub(crate) fn amount_in_minor_units(amount: f64, currency: &str) -> Result<i64, DomainError> {
    let scale = match currency.to_ascii_uppercase().as_str() {
        "BHD" | "KWD" | "OMR" | "JOD" => 1000.0,
        "JPY" | "KRW" | "VND" => 1.0,
        "USD" | "EUR" | "GBP" | "SAR" | "AED" | "QAR" | "EGP" | "YER" | "CAD" | "AUD" => 100.0,
        _ => {
            return Err(DomainError::Validation(
                "Currency is not configured for payment gateway minor units".into(),
            ));
        }
    };
    let minor = amount * scale;
    let rounded = minor.round();
    if !minor.is_finite()
        || rounded <= 0.0
        || rounded >= i64::MAX as f64
        || (minor - rounded).abs() > 0.000_001
    {
        return Err(DomainError::Validation(
            "Payment does not fit the gateway currency's minor unit".into(),
        ));
    }
    Ok(rounded as i64)
}

fn validate_moyasar(
    payment: &Value,
    idempotency_key: Uuid,
    amount_minor: i64,
    currency: &str,
) -> Result<String, DomainError> {
    let payment_id = payment["id"]
        .as_str()
        .ok_or_else(|| DomainError::Validation("Moyasar response missing payment ID".into()))?;
    if payment_id != idempotency_key.to_string() {
        return Err(DomainError::Validation(
            "Moyasar payment ID does not match idempotency key".into(),
        ));
    }
    if payment["amount"].as_i64() != Some(amount_minor)
        || !payment["currency"]
            .as_str()
            .is_some_and(|v| v.eq_ignore_ascii_case(currency))
    {
        return Err(DomainError::Validation(
            "Moyasar payment does not match requested amount and currency".into(),
        ));
    }
    if payment["status"].as_str() != Some("paid") {
        return Err(DomainError::Validation(
            "Moyasar payment is not in paid state".into(),
        ));
    }
    Ok(payment_id.to_string())
}

fn validate_stripe_intent(
    intent: &Value,
    expected_idempotency_key: Option<Uuid>,
    amount_minor: i64,
    currency: &str,
) -> Result<String, DomainError> {
    let intent_id = intent["id"].as_str().ok_or_else(|| {
        DomainError::Validation("Stripe response missing PaymentIntent ID".into())
    })?;
    if let Some(expected_key) = expected_idempotency_key
        && let Some(meta_id) = intent["metadata"]["orbis_payment_id"].as_str()
        && meta_id != expected_key.to_string()
    {
        return Err(DomainError::Validation(
            "Stripe PaymentIntent does not match idempotency key".into(),
        ));
    }
    let settled = intent["amount_received"]
        .as_i64()
        .filter(|v| *v > 0)
        .or_else(|| intent["amount"].as_i64());
    if settled != Some(amount_minor)
        || !intent["currency"]
            .as_str()
            .is_some_and(|v| v.eq_ignore_ascii_case(currency))
    {
        return Err(DomainError::Validation(
            "Stripe payment does not match requested amount and currency".into(),
        ));
    }
    if intent["status"].as_str() != Some("succeeded") {
        return Err(DomainError::Validation(
            "Stripe payment is not in succeeded state".into(),
        ));
    }
    Ok(intent_id.to_string())
}

fn validate_generic_payment(body: &Value, provider_name: &str) -> Result<String, DomainError> {
    let status = body["status"]
        .as_str()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !matches!(
        status.as_str(),
        "paid" | "succeeded" | "captured" | "completed" | "authorized"
    ) {
        return Err(DomainError::Validation(format!(
            "{provider_name} payment is not in a paid state (status: '{status}')"
        )));
    }
    let payment_id = body["id"]
        .as_str()
        .or_else(|| body["transaction_id"].as_str())
        .or_else(|| body["reference"].as_str())
        .ok_or_else(|| {
            DomainError::Validation(format!("{provider_name} response missing payment ID"))
        })?;
    Ok(payment_id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_currency_minor_units() {
        assert_eq!(amount_in_minor_units(1.25, "SAR").unwrap(), 125);
        assert_eq!(amount_in_minor_units(1.25, "KWD").unwrap(), 1250);
        assert_eq!(amount_in_minor_units(125.0, "JPY").unwrap(), 125);
        assert!(amount_in_minor_units(1.25, "JPY").is_err());
    }

    #[test]
    fn validates_moyasar_stripe_and_generic_responses() {
        let id = Uuid::new_v4();
        let moyasar =
            json!({ "id": id.to_string(), "amount": 1250, "currency": "SAR", "status": "paid" });
        assert_eq!(
            validate_moyasar(&moyasar, id, 1250, "SAR").unwrap(),
            id.to_string()
        );

        let stripe = json!({
            "id": "pi_1", "amount": 1250, "amount_received": 1250,
            "currency": "usd", "status": "succeeded",
            "metadata": { "orbis_payment_id": id.to_string() }
        });
        assert_eq!(
            validate_stripe_intent(&stripe, Some(id), 1250, "USD").unwrap(),
            "pi_1"
        );
        assert!(validate_stripe_intent(&stripe, Some(id), 999, "USD").is_err());

        let generic = json!({ "id": "tx_123", "status": "completed" });
        assert_eq!(
            validate_generic_payment(&generic, "jaib").unwrap(),
            "tx_123"
        );
    }
}
