use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Standard capabilities exposed by integrations across all categories.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationCapability {
    // Payment capabilities
    PaymentCard,
    PaymentMada,
    PaymentApplePay,
    PaymentWallet,
    PaymentCheckoutRedirect,
    PaymentRefund,
    PaymentWebhook,
    // Notification capabilities
    NotificationEmail,
    NotificationSms,
    NotificationWhatsapp,
    NotificationPush,
    // Communication / Video capabilities
    VideoCall,
    // AI / OCR / Solver / Storage / Identity / Surveillance
    AiChat,
    OcrExtract,
    StorageObject,
    IdentitySso,
    SurveillanceFace,
    SolverSchedule,
    // Learning Standards & External LRS
    LearningLti13,
    LearningXapiLrs,
    LearningCaliperSensor,
}

/// How an integration executes requests under the hood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverKind {
    NativeStripe,
    NativeMoyasar,
    GenericRest,
    NativeProtocol,
}

/// Input mode required by the UI for a given capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityInputMode {
    Token,
    CheckoutRedirect,
    Reference,
    None,
}

/// Hosted checkout link returned by a payment gateway for online/QR collection.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CheckoutLinkResult {
    pub payment_id: Uuid,
    pub provider_id: String,
    pub checkout_url: String,
    pub external_reference: String,
}

/// Declarative field descriptor for dynamic settings/secret forms.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestField {
    pub key: String,
    pub label: String,
    pub label_ar: String,
    pub required: bool,
    pub is_secret: bool,
    pub placeholder: Option<String>,
}

/// Single source of truth describing a provider's category, driver, fields, and capabilities.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderManifest {
    pub provider_id: String,
    pub display_name: String,
    pub display_name_ar: String,
    pub category: String,
    pub driver_kind: DriverKind,
    pub capabilities: Vec<IntegrationCapability>,
    pub input_mode: CapabilityInputMode,
    pub fields: Vec<ManifestField>,
}

/// Discovered capability available to an organization's UI (provider-agnostic).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredCapability {
    pub integration_id: Uuid,
    pub provider_id: String,
    pub display_name: String,
    pub display_name_ar: String,
    pub category: String,
    pub capability: IntegrationCapability,
    pub method_id: String,
    pub input_mode: CapabilityInputMode,
    pub requires_source_token: bool,
}

/// Normalized result returned from any webhook after signature verification & parsing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedWebhookEvent {
    pub provider_id: String,
    pub integration_id: Uuid,
    pub org_id: Uuid,
    pub event_type: String,
    pub external_reference: String,
    pub orbis_payment_id: Option<Uuid>,
    pub status: String,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
}
