use hmac::{Hmac, Mac};
use orbis_domain::entities::integration::{IntegrationConfig, IntegrationSecret};
use orbis_domain::entities::integration_pipeline::{
    CapabilityInputMode, DiscoveredCapability, DriverKind, IntegrationCapability, ManifestField,
    NormalizedWebhookEvent, ProviderManifest,
};
use orbis_domain::errors::DomainError;
use serde_json::Value;
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

fn field_spec(
    key: &str,
    label: &str,
    label_ar: &str,
    required: bool,
    is_secret: bool,
) -> ManifestField {
    ManifestField {
        key: key.into(),
        label: label.into(),
        label_ar: label_ar.into(),
        required,
        is_secret,
        placeholder: None,
    }
}

struct ManifestRow {
    id: &'static str,
    name: &'static str,
    name_ar: &'static str,
    category: &'static str,
    driver: DriverKind,
    caps: &'static [IntegrationCapability],
}

const APP_STORE_MANIFESTS: &[ManifestRow] = &[
    // Payment Gateways & Digital Wallets
    ManifestRow {
        id: "stripe",
        name: "Stripe",
        name_ar: "سترايب",
        category: "payment-gateway",
        driver: DriverKind::NativeStripe,
        caps: &[
            IntegrationCapability::PaymentCard,
            IntegrationCapability::PaymentApplePay,
            IntegrationCapability::PaymentWebhook,
        ],
    },
    ManifestRow {
        id: "moyasar",
        name: "Moyasar",
        name_ar: "ميسر",
        category: "payment-gateway",
        driver: DriverKind::NativeMoyasar,
        caps: &[
            IntegrationCapability::PaymentMada,
            IntegrationCapability::PaymentCard,
            IntegrationCapability::PaymentApplePay,
            IntegrationCapability::PaymentWebhook,
        ],
    },
    ManifestRow {
        id: "mada",
        name: "Mada",
        name_ar: "مدى",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentMada],
    },
    ManifestRow {
        id: "hyperpay",
        name: "HyperPay",
        name_ar: "هايبر باي",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[
            IntegrationCapability::PaymentCard,
            IntegrationCapability::PaymentMada,
            IntegrationCapability::PaymentApplePay,
        ],
    },
    ManifestRow {
        id: "tabby",
        name: "Tabby",
        name_ar: "تابي",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentWallet],
    },
    ManifestRow {
        id: "tamara",
        name: "Tamara",
        name_ar: "تمارا",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentWallet],
    },
    ManifestRow {
        id: "jaib",
        name: "Jaib",
        name_ar: "جيب",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentWallet],
    },
    ManifestRow {
        id: "sadad",
        name: "Sadad",
        name_ar: "سداد",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentWallet],
    },
    ManifestRow {
        id: "alkuraimi",
        name: "Al-Kuraimi",
        name_ar: "الكريمي",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentWallet],
    },
    ManifestRow {
        id: "yemen-wallet",
        name: "Yemen Wallet",
        name_ar: "محفظة يمن",
        category: "payment-gateway",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::PaymentWallet],
    },
    // AI Providers
    ManifestRow {
        id: "openai",
        name: "OpenAI",
        name_ar: "أوبن إيه آي",
        category: "ai-provider",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "anthropic",
        name: "Anthropic Claude",
        name_ar: "أنثروبيك كلود",
        category: "ai-provider",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "gemini-ai",
        name: "Google Gemini",
        name_ar: "جوجل جيميني",
        category: "ai-provider",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "deepseek",
        name: "DeepSeek",
        name_ar: "ديب سيك",
        category: "ai-provider",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "groq",
        name: "Groq",
        name_ar: "جروك",
        category: "ai-provider",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "mistral",
        name: "Mistral AI",
        name_ar: "ميسترال",
        category: "ai-provider",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "openrouter",
        name: "OpenRouter",
        name_ar: "أوبن راوتر",
        category: "ai-provider",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::AiChat],
    },
    ManifestRow {
        id: "orbis-ai",
        name: "Orbis AI",
        name_ar: "ذكاء أوربيس",
        category: "ai-provider",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::AiChat],
    },
    // Communication
    ManifestRow {
        id: "smtp-email",
        name: "SMTP / Email",
        name_ar: "البريد الإلكتروني",
        category: "communication",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::NotificationEmail],
    },
    ManifestRow {
        id: "sms-provider",
        name: "SMS Provider",
        name_ar: "مزود الرسائل النصية",
        category: "communication",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::NotificationSms],
    },
    ManifestRow {
        id: "yemen-mobile-sms",
        name: "Yemen Mobile SMS",
        name_ar: "يمن موبايل SMS",
        category: "communication",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::NotificationSms],
    },
    ManifestRow {
        id: "whatsapp-business",
        name: "WhatsApp Business",
        name_ar: "واتساب للأعمال",
        category: "communication",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::NotificationWhatsapp],
    },
    ManifestRow {
        id: "push-notifications",
        name: "Push Notifications",
        name_ar: "إشعارات الدفع الفوري",
        category: "communication",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::NotificationPush],
    },
    // Identity & SSO
    ManifestRow {
        id: "oidc-sso",
        name: "OIDC SSO",
        name_ar: "تسجيل موحد OIDC",
        category: "identity",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::IdentitySso],
    },
    ManifestRow {
        id: "active-directory",
        name: "Active Directory",
        name_ar: "الدليل النشط AD/LDAP",
        category: "identity",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::IdentitySso],
    },
    ManifestRow {
        id: "google-workspace",
        name: "Google Workspace",
        name_ar: "جوجل وورك سبيس",
        category: "identity",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::IdentitySso],
    },
    ManifestRow {
        id: "microsoft-365",
        name: "Microsoft 365",
        name_ar: "مايكروسوفت 365",
        category: "identity",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::IdentitySso],
    },
    // Surveillance & AI Vision
    ManifestRow {
        id: "hikvision-camera",
        name: "Hikvision Camera",
        name_ar: "كاميرا هيك فيجن",
        category: "surveillance",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::SurveillanceFace],
    },
    ManifestRow {
        id: "dahua-camera",
        name: "Dahua Camera",
        name_ar: "كاميرا داهوا",
        category: "surveillance",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::SurveillanceFace],
    },
    ManifestRow {
        id: "onvif-camera",
        name: "ONVIF Camera",
        name_ar: "كاميرا ONVIF",
        category: "surveillance",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::SurveillanceFace],
    },
    ManifestRow {
        id: "rtsp-camera",
        name: "RTSP Camera",
        name_ar: "بث RTSP",
        category: "surveillance",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::SurveillanceFace],
    },
    ManifestRow {
        id: "authen",
        name: "Authen Vision",
        name_ar: "أوثين للرؤية",
        category: "ai-vision",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::SurveillanceFace],
    },
    // Storage, OCR & Automation
    ManifestRow {
        id: "cloud-storage",
        name: "Cloud Storage (S3)",
        name_ar: "التخزين السحابي S3",
        category: "storage",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::StorageObject],
    },
    ManifestRow {
        id: "mulverse-cloud",
        name: "Mulverse Cloud",
        name_ar: "سحابة ملفيرس",
        category: "storage",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::StorageObject],
    },
    ManifestRow {
        id: "ocr-service",
        name: "OCR Service",
        name_ar: "خدمة استخراج النصوص",
        category: "ai-service",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::OcrExtract],
    },
    // Hardware & Mobile (Edge / Client Devices)
    ManifestRow {
        id: "fingerprint",
        name: "Fingerprint Biometric",
        name_ar: "أجهزة البصمة",
        category: "hardware",
        driver: DriverKind::NativeProtocol,
        caps: &[],
    },
    ManifestRow {
        id: "rfid",
        name: "RFID Reader",
        name_ar: "قارئ بطاقات RFID",
        category: "hardware",
        driver: DriverKind::NativeProtocol,
        caps: &[],
    },
    // Learning Standards & External LRS
    ManifestRow {
        id: "lti-13",
        name: "LTI 1.3 Advantage",
        name_ar: "تكامل LTI 1.3 Advantage",
        category: "learning-lti",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::LearningLti13],
    },
    ManifestRow {
        id: "xapi-lrs",
        name: "External xAPI LRS",
        name_ar: "مستودع تعلم xAPI LRS",
        category: "learning-lrs",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::LearningXapiLrs],
    },
    ManifestRow {
        id: "caliper-12",
        name: "IMS Caliper 1.2 Sensor",
        name_ar: "مستشعر Caliper 1.2",
        category: "learning-lrs",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::LearningCaliperSensor],
    },
    ManifestRow {
        id: "barcode-scanner",
        name: "Barcode Scanner",
        name_ar: "ماسح الباركود",
        category: "hardware",
        driver: DriverKind::NativeProtocol,
        caps: &[],
    },
    ManifestRow {
        id: "printer",
        name: "Thermal / Document Printer",
        name_ar: "الطابعات الحرارية والمكتبية",
        category: "hardware",
        driver: DriverKind::NativeProtocol,
        caps: &[],
    },
    ManifestRow {
        id: "orbis-mobile",
        name: "Orbis Mobile App",
        name_ar: "تطبيق أوربيس للجوال",
        category: "mobile",
        driver: DriverKind::NativeProtocol,
        caps: &[],
    },
    // External Live Classrooms / Video Conferencing
    ManifestRow {
        id: "zoom",
        name: "Zoom Meetings",
        name_ar: "اجتماعات Zoom",
        category: "communication",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::VideoCall],
    },
    ManifestRow {
        id: "google-meet",
        name: "Google Meet",
        name_ar: "جوجل ميت",
        category: "communication",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::VideoCall],
    },
    ManifestRow {
        id: "jitsi-meet",
        name: "Jitsi Meet",
        name_ar: "جيتسي ميت",
        category: "communication",
        driver: DriverKind::NativeProtocol,
        caps: &[IntegrationCapability::VideoCall],
    },
    ManifestRow {
        id: "livekit-cloud",
        name: "LiveKit Cloud",
        name_ar: "لايف كيت السحابي",
        category: "communication",
        driver: DriverKind::GenericRest,
        caps: &[IntegrationCapability::VideoCall],
    },
];

fn default_fields_for_category(category: &str, driver: &DriverKind) -> Vec<ManifestField> {
    match category {
        "payment-gateway" => {
            let mut fields = vec![field_spec(
                "secret_key",
                "Secret Key",
                "المفتاح السري",
                true,
                true,
            )];
            if *driver == DriverKind::GenericRest {
                fields.push(field_spec(
                    "api_url",
                    "API Endpoint",
                    "رابط الـ API",
                    true,
                    false,
                ));
            }
            fields
        }
        "ai-provider" => vec![field_spec(
            "api_key",
            "API Key",
            "مفتاح الـ API",
            true,
            true,
        )],
        "learning-lti" => vec![
            field_spec("client_id", "Client ID", "معرف العميل", true, false),
            field_spec("deployment_id", "Deployment ID", "معرف النشر", true, false),
            field_spec(
                "oidc_login_url",
                "OIDC Login URL",
                "رابط تسجيل الدخول OIDC",
                true,
                false,
            ),
            field_spec("jwks_url", "JWKS URL", "رابط المفاتيح JWKS", true, false),
            field_spec(
                "private_key",
                "Signing Private Key",
                "المفتاح الخاص للتوقيع",
                false,
                true,
            ),
        ],
        "learning-lrs" => vec![
            field_spec(
                "endpoint_url",
                "LRS / Sensor Endpoint URL",
                "رابط نقطة النهاية",
                true,
                false,
            ),
            field_spec("api_key", "API Key / Secret", "مفتاح المصادقة", true, true),
        ],
        "storage" => vec![
            field_spec("bucket", "Bucket", "اسم الحاوية", true, false),
            field_spec(
                "secret_access_key",
                "Secret Access Key",
                "المفتاح السري",
                true,
                true,
            ),
        ],
        _ => vec![field_spec(
            "api_url",
            "Endpoint URL",
            "رابط الخدمة",
            false,
            false,
        )],
    }
}

fn default_payment_input_mode(
    provider_id: &str,
    driver: &DriverKind,
    caps: &[IntegrationCapability],
) -> CapabilityInputMode {
    if matches!(driver, DriverKind::NativeStripe | DriverKind::NativeMoyasar)
        || matches!(provider_id, "tabby" | "tamara" | "hyperpay")
        || caps.iter().any(|c| {
            matches!(
                c,
                IntegrationCapability::PaymentCard | IntegrationCapability::PaymentApplePay
            )
        })
    {
        CapabilityInputMode::CheckoutRedirect
    } else {
        CapabilityInputMode::Reference
    }
}

pub fn builtin_manifests() -> Vec<ProviderManifest> {
    APP_STORE_MANIFESTS
        .iter()
        .map(|row| ProviderManifest {
            provider_id: row.id.into(),
            display_name: row.name.into(),
            display_name_ar: row.name_ar.into(),
            category: row.category.into(),
            driver_kind: row.driver.clone(),
            capabilities: row.caps.to_vec(),
            input_mode: if row.category == "payment-gateway" {
                default_payment_input_mode(row.id, &row.driver, row.caps)
            } else {
                CapabilityInputMode::None
            },
            fields: default_fields_for_category(row.category, &row.driver),
        })
        .collect()
}

pub fn manifest_for_config(config: &IntegrationConfig) -> ProviderManifest {
    let provider = config.provider_name.to_ascii_lowercase();
    if let Some(mut manifest) = builtin_manifests()
        .into_iter()
        .find(|m| m.provider_id == provider)
    {
        apply_settings_overrides(&mut manifest, config);
        return manifest;
    }

    let default_caps = match config.category.to_ascii_lowercase().as_str() {
        "payment-gateway" => vec![
            IntegrationCapability::PaymentCard,
            IntegrationCapability::PaymentApplePay,
        ],
        "ai-provider" => vec![IntegrationCapability::AiChat],
        "communication" => vec![
            IntegrationCapability::NotificationEmail,
            IntegrationCapability::NotificationSms,
            IntegrationCapability::NotificationWhatsapp,
        ],
        "email" => vec![IntegrationCapability::NotificationEmail],
        "sms" => vec![IntegrationCapability::NotificationSms],
        "whatsapp" => vec![IntegrationCapability::NotificationWhatsapp],
        "video" | "video-conferencing" => vec![IntegrationCapability::VideoCall],
        "storage" => vec![IntegrationCapability::StorageObject],
        "surveillance" => vec![IntegrationCapability::SurveillanceFace],
        "ai-service" => vec![IntegrationCapability::OcrExtract],
        "automation" => vec![IntegrationCapability::SolverSchedule],
        "identity" => vec![IntegrationCapability::IdentitySso],
        "learning-lti" => vec![IntegrationCapability::LearningLti13],
        "learning-lrs" => vec![IntegrationCapability::LearningXapiLrs],
        _ => Vec::new(),
    };
    let input_mode = if config.category.eq_ignore_ascii_case("payment-gateway") {
        default_payment_input_mode(&provider, &DriverKind::GenericRest, &default_caps)
    } else {
        CapabilityInputMode::None
    };

    let mut manifest = ProviderManifest {
        provider_id: provider.clone(),
        display_name: config.provider_name.clone(),
        display_name_ar: config.provider_name.clone(),
        category: config.category.clone(),
        driver_kind: DriverKind::GenericRest,
        capabilities: default_caps,
        input_mode,
        fields: default_fields_for_category(&config.category, &DriverKind::GenericRest),
    };
    apply_settings_overrides(&mut manifest, config);
    manifest
}

fn apply_settings_overrides(manifest: &mut ProviderManifest, config: &IntegrationConfig) {
    let Some(settings) = config.settings.as_ref() else {
        return;
    };
    if let Some(arr) = settings.get("supported_methods").and_then(Value::as_array) {
        let parsed: Vec<IntegrationCapability> = arr
            .iter()
            .filter_map(Value::as_str)
            .filter_map(capability_from_method_id)
            .collect();
        if !parsed.is_empty() {
            manifest.capabilities = parsed;
        }
    } else if let Some(arr) = settings
        .get("__notification_channels")
        .and_then(Value::as_array)
    {
        let parsed: Vec<IntegrationCapability> = arr
            .iter()
            .filter_map(Value::as_str)
            .filter_map(capability_from_method_id)
            .collect();
        if !parsed.is_empty() {
            manifest.capabilities = parsed;
        }
    } else if settings.get("supported_methods").and_then(Value::as_str) == Some("mada_apple_pay") {
        manifest.capabilities = vec![
            IntegrationCapability::PaymentMada,
            IntegrationCapability::PaymentApplePay,
        ];
    } else if settings.get("gateway_kind").and_then(Value::as_str) == Some("wallet") {
        manifest.capabilities = vec![IntegrationCapability::PaymentWallet];
    }
    if let Some(mode) = settings.get("input_mode").and_then(Value::as_str) {
        manifest.input_mode = match mode.to_ascii_lowercase().as_str() {
            "token" => CapabilityInputMode::Token,
            "checkout_redirect" | "checkout" => CapabilityInputMode::CheckoutRedirect,
            "reference" => CapabilityInputMode::Reference,
            "none" => CapabilityInputMode::None,
            _ => manifest.input_mode.clone(),
        };
    } else if manifest.category == "payment-gateway"
        && settings
            .get("checkout_url")
            .and_then(Value::as_str)
            .is_some()
    {
        manifest.input_mode = CapabilityInputMode::CheckoutRedirect;
    }
}

fn capability_from_method_id(id: &str) -> Option<IntegrationCapability> {
    match id.to_ascii_lowercase().as_str() {
        "mada" | "payment_mada" => Some(IntegrationCapability::PaymentMada),
        "credit_card" | "card" | "payment_card" => Some(IntegrationCapability::PaymentCard),
        "apple_pay" | "payment_apple_pay" => Some(IntegrationCapability::PaymentApplePay),
        "other" | "wallet" | "payment_wallet" => Some(IntegrationCapability::PaymentWallet),
        "email" | "notification_email" => Some(IntegrationCapability::NotificationEmail),
        "sms" | "notification_sms" => Some(IntegrationCapability::NotificationSms),
        "whatsapp" | "notification_whatsapp" => Some(IntegrationCapability::NotificationWhatsapp),
        "push" | "notification_push" => Some(IntegrationCapability::NotificationPush),
        "video" | "video_call" => Some(IntegrationCapability::VideoCall),
        _ => None,
    }
}

pub fn method_id_for_capability(cap: &IntegrationCapability) -> Option<&'static str> {
    match cap {
        IntegrationCapability::PaymentMada => Some("mada"),
        IntegrationCapability::PaymentCard => Some("credit_card"),
        IntegrationCapability::PaymentApplePay => Some("apple_pay"),
        IntegrationCapability::PaymentWallet => Some("other"),
        IntegrationCapability::NotificationEmail => Some("email"),
        IntegrationCapability::NotificationSms => Some("sms"),
        IntegrationCapability::NotificationWhatsapp => Some("whatsapp"),
        IntegrationCapability::NotificationPush => Some("push"),
        IntegrationCapability::VideoCall => Some("video"),
        IntegrationCapability::AiChat => Some("ai_chat"),
        IntegrationCapability::OcrExtract => Some("ocr"),
        IntegrationCapability::StorageObject => Some("storage"),
        IntegrationCapability::IdentitySso => Some("sso"),
        IntegrationCapability::SurveillanceFace => Some("surveillance"),
        IntegrationCapability::SolverSchedule => Some("solver"),
        _ => None,
    }
}

pub fn discover_config_capabilities(config: &IntegrationConfig) -> Vec<DiscoveredCapability> {
    if !config.is_enabled {
        return Vec::new();
    }
    let manifest = manifest_for_config(config);
    manifest
        .capabilities
        .iter()
        .filter_map(|cap| {
            let method_id = method_id_for_capability(cap)?;
            Some(DiscoveredCapability {
                integration_id: config.id,
                provider_id: manifest.provider_id.clone(),
                display_name: manifest.display_name.clone(),
                display_name_ar: manifest.display_name_ar.clone(),
                category: config.category.clone(),
                capability: cap.clone(),
                method_id: method_id.to_string(),
                input_mode: manifest.input_mode.clone(),
                requires_source_token: manifest.input_mode == CapabilityInputMode::Token,
            })
        })
        .collect()
}

pub fn normalize_webhook_payload(
    config: &IntegrationConfig,
    secrets: &[IntegrationSecret],
    signature_header: Option<&str>,
    raw_body: &[u8],
) -> Result<NormalizedWebhookEvent, DomainError> {
    let provider = config.provider_name.to_ascii_lowercase();
    if provider == "stripe"
        && let Some(wh_secret) = secrets
            .iter()
            .find(|s| s.key_name == "webhook_secret")
            .map(|s| s.secret_key.as_str())
            .filter(|s| !s.trim().is_empty())
    {
        verify_stripe_signature(wh_secret, signature_header, raw_body)?;
    }

    let body: Value = serde_json::from_slice(raw_body).map_err(|error| {
        DomainError::Validation(format!("Invalid webhook JSON payload: {error}"))
    })?;

    if provider == "stripe" {
        let event_type = body["type"].as_str().unwrap_or("unknown").to_string();
        let obj = &body["data"]["object"];
        let external_reference = obj["payment_intent"]
            .as_str()
            .or_else(|| obj["id"].as_str())
            .unwrap_or_default()
            .to_string();
        let orbis_payment_id = obj["metadata"]["orbis_payment_id"]
            .as_str()
            .or_else(|| obj["client_reference_id"].as_str())
            .and_then(|s| Uuid::parse_str(s).ok());
        let status = obj["payment_status"]
            .as_str()
            .or_else(|| obj["status"].as_str())
            .unwrap_or(&event_type)
            .to_string();
        let amount_minor = obj["amount_received"]
            .as_i64()
            .or_else(|| obj["amount_total"].as_i64())
            .or_else(|| obj["amount"].as_i64());
        let currency = obj["currency"].as_str().map(str::to_uppercase);
        return Ok(NormalizedWebhookEvent {
            provider_id: provider,
            integration_id: config.id,
            org_id: config.org_id,
            event_type,
            external_reference,
            orbis_payment_id,
            status,
            amount_minor,
            currency,
        });
    }

    let event_type = body["type"]
        .as_str()
        .or_else(|| body["event"].as_str())
        .unwrap_or("payment.update")
        .to_string();
    let data = if body.get("data").is_some() {
        &body["data"]
    } else {
        &body
    };
    let external_reference = data["id"]
        .as_str()
        .or_else(|| data["transaction_id"].as_str())
        .unwrap_or_default()
        .to_string();
    let orbis_payment_id = data["given_id"]
        .as_str()
        .or_else(|| data["idempotency_key"].as_str())
        .and_then(|s| Uuid::parse_str(s).ok());
    let status = data["status"].as_str().unwrap_or("unknown").to_string();
    let amount_minor = data["amount"].as_i64();
    let currency = data["currency"].as_str().map(str::to_uppercase);

    Ok(NormalizedWebhookEvent {
        provider_id: provider,
        integration_id: config.id,
        org_id: config.org_id,
        event_type,
        external_reference,
        orbis_payment_id,
        status,
        amount_minor,
        currency,
    })
}

fn verify_stripe_signature(
    webhook_secret: &str,
    signature_header: Option<&str>,
    raw_body: &[u8],
) -> Result<(), DomainError> {
    let header = signature_header
        .ok_or_else(|| DomainError::Unauthorized("Missing Stripe-Signature header".into()))?;
    let mut timestamp = None;
    let mut v1_sig = None;
    for part in header.split(',') {
        let mut kv = part.trim().splitn(2, '=');
        match (kv.next(), kv.next()) {
            (Some("t"), Some(val)) => timestamp = Some(val),
            (Some("v1"), Some(val)) => v1_sig = Some(val),
            _ => {}
        }
    }
    let (ts, sig_hex) = match (timestamp, v1_sig) {
        (Some(t), Some(s)) => (t, s),
        _ => {
            return Err(DomainError::Unauthorized(
                "Malformed Stripe-Signature header".into(),
            ));
        }
    };
    let expected_bytes = hex::decode(sig_hex)
        .map_err(|_| DomainError::Unauthorized("Invalid Stripe signature encoding".into()))?;
    let mut mac = HmacSha256::new_from_slice(webhook_secret.as_bytes())
        .map_err(|_| DomainError::Internal("Invalid webhook secret".into()))?;
    mac.update(ts.as_bytes());
    mac.update(b".");
    mac.update(raw_body);
    mac.verify_slice(&expected_bytes)
        .map_err(|_| DomainError::Unauthorized("Invalid Stripe webhook signature".into()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn discovers_capabilities_from_settings_or_defaults() {
        let now = Utc::now();
        let cfg = IntegrationConfig {
            id: Uuid::new_v4(),
            org_id: Uuid::new_v4(),
            provider_name: "jaib".into(),
            category: "payment-gateway".into(),
            is_enabled: true,
            env: "production".into(),
            settings: None,
            created_at: now,
            updated_at: now,
        };
        let caps = discover_config_capabilities(&cfg);
        assert_eq!(caps.len(), 1);
        assert_eq!(caps[0].method_id, "other");
        assert_eq!(caps[0].capability, IntegrationCapability::PaymentWallet);
    }

    #[test]
    fn verifies_stripe_webhook_hmac_signature() {
        let secret = "whsec_test_secret";
        let payload = br#"{"type":"payment_intent.succeeded","data":{"object":{"id":"pi_1","status":"succeeded","amount":1500,"currency":"usd"}}}"#;
        let ts = "1700000000";
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(ts.as_bytes());
        mac.update(b".");
        mac.update(payload);
        let sig = hex::encode(mac.finalize().into_bytes());
        let header = format!("t={ts},v1={sig}");

        let now = Utc::now();
        let cfg = IntegrationConfig {
            id: Uuid::new_v4(),
            org_id: Uuid::new_v4(),
            provider_name: "stripe".into(),
            category: "payment-gateway".into(),
            is_enabled: true,
            env: "production".into(),
            settings: None,
            created_at: now,
            updated_at: now,
        };
        let secrets = vec![IntegrationSecret {
            id: Uuid::new_v4(),
            config_id: cfg.id,
            secret_key: secret.into(),
            key_name: "webhook_secret".into(),
            created_at: now,
            updated_at: now,
        }];
        let event = normalize_webhook_payload(&cfg, &secrets, Some(&header), payload).unwrap();
        assert_eq!(event.external_reference, "pi_1");
        assert_eq!(event.status, "succeeded");
        assert!(normalize_webhook_payload(&cfg, &secrets, Some("t=1,v1=00"), payload).is_err());
    }
}
