import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "oidc-sso",
  name: "OpenID Connect (SSO)",
  name_ar: "تسجيل الدخول الموحد (OIDC)",
  category: "identity",
  active: true,
  icon: "KeyRound",
  short_description:
    "Universal OpenID Connect & OAuth 2.0 gateway for Keycloak, Okta, Auth0, Authentik, and custom identity providers.",
  short_description_ar:
    "بوابة هوية قياسية موحدة لربط Keycloak و Okta و Auth0 و Authentik وأي مزود OpenID Connect مخصص.",
  description: `Connect any OpenID Connect (OIDC) or OAuth 2.0 compliant identity provider to Orbis using one unified protocol gateway — just like OpenAI-compatible AI providers.

**Supported Identity Providers**
- **Keycloak** (Self-hosted campus or ministry IAM)
- **Okta & Auth0** (Enterprise cloud SSO)
- **Authentik / Zitadel / OneLogin**
- **Any custom OIDC-compliant IdP** publishing \`/.well-known/openid-configuration\`

**Security Standards**
- OAuth 2.0 Authorization Code + PKCE (S256)
- Live OpenID Discovery & automatic JWKS RSA/EC signature verification
- Domain enforcement & encrypted Client Secret vault storage`,
  description_ar: `اربط أي مزود هوية متوافق مع معيار OpenID Connect (OIDC / OAuth 2.0) بنظام Orbis عبر بوابة مصادقة موحدة واحدة — تماماً مثل بوابة نماذج الذكاء الاصطناعي الموحدة.

**المزودون المدعومون**
- **Keycloak** (أنظمة الهوية المحلية أو الوزارية)
- **Okta و Auth0** (هويات السحابة المؤسسية)
- **Authentik و Zitadel و OneLogin**
- أي مزود هوية قياسي يدعم \`/.well-known/openid-configuration\`

**معايير الأمان**
- مصادقة Authorization Code + PKCE (S256)
- اكتشاف OpenID التلقائي والتحقق التشفيري من تواقيع JWKS
- تقييد النطاق وحفظ Client Secret مشفراً داخل خزينة Orbis`,
  features: [
    "Single universal OpenID Connect (OIDC + PKCE) gateway",
    "Works with Keycloak, Okta, Auth0, Authentik, and custom IdPs",
    "Automatic OpenID Discovery & JWKS cryptographic verification",
    "Encrypted secret storage & domain allowlist enforcement",
  ],
  features_ar: [
    "بوابة OpenID Connect + PKCE قياسية وموحدة",
    "متوافق مع Keycloak وOkta وAuth0 وAuthentik",
    "اكتشاف تلقائي لنقاط OIDC والتحقق من تواقيع JWKS",
    "تخزين مشفر للأسرار وتقييد النطاق المؤسسي",
  ],
  settings: [
    {
      id: "display_name",
      label: "Provider Display Name",
      label_ar: "اسم المزود الظاهر في شاشة الدخول",
      type: "text",
      required: false,
      value: "School SSO",
      description:
        "Label shown on the Sign-In button (e.g., Keycloak, Okta, Portal SSO).",
      description_ar:
        "الاسم الذي يظهر على زر تسجيل الدخول للمستخدمين (مثال: Keycloak أو الدخول الموحد).",
      placeholder: "School SSO (Keycloak)",
    },
    {
      id: "issuer_url",
      label: "OIDC Issuer URL",
      label_ar: "رابط المُصدر (Issuer URL)",
      type: "url",
      required: true,
      value: "",
      description: "Base issuer URL serving /.well-known/openid-configuration.",
      description_ar:
        "الرابط الأساسي الذي يخدم /.well-known/openid-configuration (مثل رابط Realm في Keycloak).",
      placeholder: "https://sso.school.edu/realms/orbis",
    },
    {
      id: "client_id",
      label: "OAuth Client ID",
      label_ar: "معرّف العميل (Client ID)",
      type: "text",
      required: true,
      value: "",
      description: "Client identifier created in your identity provider.",
      description_ar: "معرّف العميل المسجل لدى مزود الهوية.",
      placeholder: "orbis-web-desktop",
    },
    {
      id: "client_secret",
      label: "OAuth Client Secret",
      label_ar: "المفتاح السري للعميل (Client Secret)",
      type: "password",
      required: false,
      value: "",
      description:
        "Client secret (required for confidential OAuth clients; stored encrypted).",
      description_ar:
        "المفتاح السري للعميل (مطلوب للعملاء السريين ويُحفظ مشفراً).",
    },
    {
      id: "scopes",
      label: "OIDC Scopes",
      label_ar: "نطاقات الصلاحيات (Scopes)",
      type: "text",
      required: false,
      value: "openid email profile",
      description: "Space-separated OpenID Connect scopes.",
      description_ar:
        "نطاقات OIDC مفصولة بمسافة (الافتراضي: openid email profile).",
      placeholder: "openid email profile",
    },
    {
      id: "domain",
      label: "Allowed Email Domain (Optional)",
      label_ar: "نطاق البريد المسموح (اختياري)",
      type: "text",
      required: false,
      value: "",
      description: "Restrict SSO logins to emails ending with this domain.",
      description_ar:
        "تقييد تسجيل الدخول بالبريد الإلكتروني التابع لهذا النطاق فقط.",
      placeholder: "school.edu.sa",
    },
    {
      id: "enable_sso",
      label: "Enable SSO Login",
      label_ar: "تفعيل زر الدخول الموحد في شاشة الدخول",
      type: "switch",
      required: false,
      value: true,
      description:
        "Display this provider on Web, Desktop, and Mobile login screens.",
      description_ar: "إظهار هذا المزود على شاشات تسجيل الدخول للمستخدمين.",
    },
    {
      id: "auto_link_by_email",
      label: "Auto-link Verified Email Accounts",
      label_ar: "ربط الحساب تلقائياً بالبريد الموثق",
      type: "switch",
      required: false,
      value: true,
      description:
        "Automatically link matching verified email users on first SSO sign-in.",
      description_ar:
        "ربط المستخدم تلقائياً بحسابه المطابق عند أول دخول ببريد موثق.",
    },
  ],
  adapter_name: "oidc-sso",
  provider_trait: "IdentityProvider",
  protocol: "oidc_generic",
  requires_oauth: true,
  supports_sso: true,
  setup_guide: {
    docs_url: "https://openid.net/specs/openid-connect-core-1_0.html",
    callback_path: "/login/oidc",
    steps: [
      {
        title: "Create an OIDC Client in Your IdP",
        title_ar: "إنشاء تطبيق OpenID Connect لدى المزود",
        detail:
          "In Keycloak, Okta, Auth0, or Authentik, register a new OpenID Connect client using Authorization Code + PKCE flow.",
        detail_ar:
          "أنشئ عميل OpenID Connect جديد في Keycloak أو Okta أو Auth0 بآلية Authorization Code + PKCE.",
      },
      {
        title: "Register the Redirect URI",
        title_ar: "تسجيل رابط العودة (Redirect URI)",
        detail:
          "Copy the Redirect URI displayed below and add it to Valid Redirect URIs in your provider console.",
        detail_ar:
          "انسخ رابط العودة الظاهر أدناه وأضفه إلى Valid Redirect URIs في لوحة المزود.",
      },
      {
        title: "Verify Discovery & Connect",
        title_ar: "التحقق الحي والربط",
        detail:
          "Enter Issuer URL and Client ID below. Orbis fetches /.well-known/openid-configuration and checks JWKS keys before saving.",
        detail_ar:
          "أدخل رابط المُصدر ومعرّف العميل أدناه؛ سيجلب النظام ملف OpenID Discovery ويتحقق من المفاتيح تلقائياً.",
      },
    ],
  },
};

export default config;
