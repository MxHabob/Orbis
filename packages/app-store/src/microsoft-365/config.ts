import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "microsoft-365",
  name: "Microsoft 365",
  name_ar: "مايكروسوفت 365",
  category: "identity",
  active: true,
  icon: "AppWindow",
  short_description:
    "Sync users, Teams, and enable Microsoft SSO (Entra ID) for your organization.",
  short_description_ar:
    "مزامنة المستخدمين وفصول Teams وتفعيل تسجيل الدخول الموحد عبر Microsoft Entra ID.",
  description: `Integrate with Microsoft 365 for Education and Microsoft Entra ID (Azure AD) through Orbis Unified Identity Gateway.

**Microsoft SSO**
Allow staff and students to authenticate securely using their organization Microsoft accounts with full JWKS and tenant validation.

**Azure AD / Entra ID Verification**
Orbis validates your Tenant ID, Client ID, and Client Secret directly against Microsoft's token endpoint.`,
  description_ar: `تكامل كامل مع Microsoft 365 للتعليم و Microsoft Entra ID (Azure AD) عبر بوابة الهوية الموحدة في Orbis.

**تسجيل الدخول الموحد (Microsoft SSO)**
تمكين الطلاب والمعلمين والموظفين من تسجيل الدخول الآمن بحسابات مايكروسوفت المؤسسية مع تحقق كامل من توقيع JWKS والمستأجر.

**تحقق مباشر من Entra ID**
يتحقق أوربيس من Tenant ID ومعرّف التطبيق والمفتاح السري مباشرة مع خادم مصادقة مايكروسوفت قبل الحفظ.`,
  features: [
    "Unified Gateway Microsoft Entra OIDC + PKCE login",
    "Strict Tenant ID & JWKS cryptographic verification",
    "Live OAuth2 client credential validation on connect",
    "Microsoft Teams & Outlook readiness",
  ],
  features_ar: [
    "تسجيل دخول موحد عبر Microsoft Entra ID + PKCE",
    "تحقق صارم من معرّف المستأجر وتوقيع JWKS",
    "اختبار حي ومباشر لبيانات الاعتماد عند الربط",
    "جاهزية المزامنة مع Microsoft Teams وOutlook",
  ],
  settings: [
    {
      id: "tenant_id",
      label: "Azure Tenant ID",
      label_ar: "معرّف المستأجر (Tenant ID)",
      type: "text",
      required: true,
      value: "",
      description:
        "Azure Active Directory / Microsoft Entra Directory (Tenant) UUID.",
      description_ar:
        "معرّف دليل المستأجر (Directory Tenant ID) في Microsoft Entra.",
      placeholder: "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
    },
    {
      id: "client_id",
      label: "Application (Client) ID",
      label_ar: "معرّف التطبيق (Client ID)",
      type: "text",
      required: true,
      value: "",
      description: "Azure App Registration Application (Client) ID.",
      description_ar: "معرّف تطبيق Microsoft Entra App Registration.",
      placeholder: "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
    },
    {
      id: "client_secret",
      label: "Client Secret",
      label_ar: "المفتاح السري للعميل (Client Secret)",
      type: "password",
      required: true,
      value: "",
      description:
        "Azure App Registration client secret (Value, not Secret ID).",
      description_ar:
        "قيمة المفتاح السري للعميل (Value) من بوابة Microsoft Entra.",
    },
    {
      id: "domain",
      label: "Organization Domain",
      label_ar: "نطاق المؤسسة المعتمد",
      type: "text",
      required: false,
      value: "",
      description:
        "Optional primary Microsoft 365 email domain restriction (e.g., school.edu).",
      description_ar:
        "اختياري: تقييد الدخول بنطاق بريد المؤسسة (مثال: school.edu أو school.onmicrosoft.com).",
      placeholder: "school.edu.sa",
    },
    {
      id: "enable_sso",
      label: "Enable Microsoft SSO for Organization",
      label_ar: "تفعيل تسجيل الدخول بحساب Microsoft لمنسوبي المؤسسة",
      type: "switch",
      required: false,
      value: true,
      description:
        "Allow users to authenticate and link accounts using Microsoft 365.",
      description_ar:
        "تمكين المستخدمين من تسجيل الدخول وربط الحسابات ببريد مايكروسوفت المؤسسي.",
    },
    {
      id: "auto_link_by_email",
      label: "Auto-link Verified Email Accounts",
      label_ar: "ربط الحساب تلقائياً بالبريد الموثق",
      type: "switch",
      required: false,
      value: true,
      description:
        "Automatically match verified Microsoft emails to existing Orbis user accounts.",
      description_ar:
        "ربط بريد مايكروسوفت الموثق تلقائياً بالحساب المطابق في Orbis عند أول دخول.",
    },
    {
      id: "sync_teams",
      label: "Sync Microsoft Teams Classes",
      label_ar: "مزامنة فصول Microsoft Teams",
      type: "switch",
      required: false,
      value: false,
      description:
        "Automatically provision classes and students into Microsoft Teams.",
      description_ar:
        "إنشاء الفصول والمجموعات الدراسية تلقائياً في Microsoft Teams.",
    },
  ],
  adapter_name: "microsoft-365",
  provider_trait: "IdentityProvider",
  protocol: "microsoft_entra",
  requires_oauth: true,
  supports_sso: true,
  setup_guide: {
    docs_url:
      "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade",
    callback_path: "/login/microsoft",
    steps: [
      {
        title: "Register an App in Microsoft Entra ID",
        title_ar: "تسجيل تطبيق في بوابة Microsoft Entra ID",
        detail:
          "Go to Microsoft Entra Admin Center → App registrations → New registration.",
        detail_ar:
          "ادخل إلى Microsoft Entra Admin Center ثم App registrations ← New registration.",
      },
      {
        title: "Configure Web Redirect URI",
        title_ar: "إضافة رابط العودة (Web Redirect URI)",
        detail:
          "Select Web platform and paste the Orbis Redirect URI shown below, then create a Client Secret under Certificates & secrets.",
        detail_ar:
          "اختر منصة Web وألصق رابط العودة الموضح أدناه، ثم أنشئ Client Secret وانسخ حقل Value.",
      },
      {
        title: "Enter Tenant, Client ID & Secret",
        title_ar: "إدخال البيانات والتحقق الفوري",
        detail:
          "Fill in Tenant ID, Client ID, and Client Secret below. Orbis acquires a test token from Microsoft immediately before saving.",
        detail_ar:
          "أدخل المعرفات أدناه، وسيختبر أوربيس جلب رمز مصادقة من مايكروسوفت مباشرةً قبل حفظ التكامل.",
      },
    ],
  },
};

export default config;
