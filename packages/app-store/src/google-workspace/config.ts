import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "google-workspace",
  name: "Google Workspace",
  name_ar: "جوجل وورك سبيس",
  category: "identity",
  active: true,
  icon: "Chrome",
  short_description:
    "Sync users, classes, and enable Google SSO for your organization.",
  short_description_ar:
    "مزامنة المستخدمين والفصول وتفعيل تسجيل الدخول الموحد عبر حساب Google للمؤسسة.",
  description: `Integrate with Google Workspace for Education to manage enterprise authentication and directory synchronization through Orbis Unified Identity Gateway.

**SSO & Google Login**
Allow staff, teachers, and students to log in to Orbis with their official school Google accounts using OpenID Connect & PKCE.

**Domain Protection**
Restrict sign-in and account linking strictly to your organization's verified Google Workspace domain.`,
  description_ar: `تكامل كامل مع Google Workspace للتعليم لإدارة الهوية الرقمية وتسجيل الدخول عبر بوابة الهوية الموحدة في Orbis.

**تسجيل الدخول الموحد (Google SSO)**
تمكين المعلمين والطلاب والموظفين من تسجيل الدخول إلى النظام باستخدام بريدهم المدرسي/المؤسسي المعتمد عبر OpenID Connect و PKCE.

**حماية النطاق المؤسسي**
تقييد تسجيل الدخول وربط الحسابات على نطاق Google Workspace الخاص بالمؤسسة فقط.`,
  features: [
    "Unified Gateway Google OIDC + PKCE authentication",
    "Cryptographic JWKS token signature & audience verification",
    "Allowed domain restriction & automatic account linking",
    "Google Classroom & Calendar readiness",
  ],
  features_ar: [
    "مصادقة Google OIDC + PKCE عبر بوابة الهوية الموحدة",
    "تحقق تشفيري من توقيع JWKS والجهة المصدرة والعميل",
    "تقييد الدخول بنطاق المؤسسة والربط الآلي الموثوق",
    "جاهزية المزامنة مع Google Classroom والتقويم",
  ],
  settings: [
    {
      id: "domain",
      label: "Organization Domain",
      label_ar: "نطاق المؤسسة المعتمد",
      type: "text",
      required: true,
      value: "",
      description: "Primary Google Workspace domain (e.g., school.edu.sa).",
      description_ar:
        "نطاق البريد الإلكتروني المعتمد للمؤسسة (مثال: school.edu.sa).",
      placeholder: "school.edu.sa",
    },
    {
      id: "client_id",
      label: "OAuth Client ID",
      label_ar: "معرّف العميل (Client ID)",
      type: "text",
      required: false,
      value: "",
      description: "Google Cloud OAuth 2.0 Web Client ID for organization SSO.",
      description_ar:
        "معرّف عميل OAuth 2.0 من Google Cloud لتفعيل الدخول الموحد.",
      placeholder: "xxxxxx.apps.googleusercontent.com",
    },
    {
      id: "client_secret",
      label: "OAuth Client Secret",
      label_ar: "المفتاح السري للعميل (Client Secret)",
      type: "password",
      required: false,
      value: "",
      description:
        "Google Cloud OAuth client secret stored encrypted in Orbis.",
      description_ar: "المفتاح السري لعميل OAuth ويُحفظ مشفراً داخل النظام.",
    },
    {
      id: "enable_sso",
      label: "Enable Google SSO for Organization",
      label_ar: "تفعيل تسجيل الدخول بحساب Google لمنسوبي المؤسسة",
      type: "switch",
      required: false,
      value: true,
      description:
        "Allow users to log in and link their account using the organization Google domain.",
      description_ar:
        "السماح للمستخدمين بتسجيل الدخول وربط حساباتهم باستخدام بريد المؤسسة الرسمي.",
    },
    {
      id: "auto_link_by_email",
      label: "Auto-link Verified Email Accounts",
      label_ar: "ربط الحساب تلقائياً بالبريد الموثق",
      type: "switch",
      required: false,
      value: true,
      description:
        "Automatically match verified Google emails to existing Orbis user accounts.",
      description_ar:
        "ربط حساب Google الذي تم توثيق بريده تلقائياً بالحساب المطابق في Orbis عند أول دخول.",
    },
    {
      id: "sync_classroom",
      label: "Sync Google Classroom",
      label_ar: "مزامنة Google Classroom",
      type: "switch",
      required: false,
      value: false,
      description:
        "Automatically synchronize classes and courses with Google Classroom.",
      description_ar:
        "مزامنة الفصول الدراسية والمقررات تلقائياً مع Google Classroom.",
    },
    {
      id: "admin_email",
      label: "Super Admin Email",
      label_ar: "بريد المدير العام (Super Admin)",
      type: "text",
      required: false,
      value: "",
      description:
        "Google Workspace super admin email for API directory access.",
      description_ar:
        "البريد الإلكتروني لمدير النظام بصلاحيات Super Admin لإدارة المزامنة.",
      placeholder: "admin@school.edu.sa",
    },
  ],
  adapter_name: "google-workspace",
  provider_trait: "IdentityProvider",
  protocol: "google_oidc",
  requires_oauth: true,
  supports_sso: true,
  setup_guide: {
    docs_url: "https://console.cloud.google.com/apis/credentials",
    callback_path: "/login/google",
    steps: [
      {
        title: "Create OAuth 2.0 Web Client",
        title_ar: "إنشاء عميل OAuth 2.0 في Google Cloud",
        detail:
          "Open Google Cloud Console → APIs & Services → Credentials → Create OAuth client ID (Web application).",
        detail_ar:
          "افتح Google Cloud Console ثم APIs & Services ← Credentials ← أنشئ OAuth client ID من نوع Web application.",
      },
      {
        title: "Add Authorized Redirect URI",
        title_ar: "إضافة رابط العودة (Redirect URI)",
        detail:
          "Copy the Orbis Redirect URI shown below and add it under Authorized redirect URIs.",
        detail_ar:
          "انسخ رابط العودة الموضح أدناه وأضفه ضمن Authorized redirect URIs.",
      },
      {
        title: "Save & Verify Connection",
        title_ar: "إدخال النطاق والبيانات والتحقق",
        detail:
          "Enter your school domain, Client ID, and Client Secret below. Orbis verifies Google OpenID discovery automatically.",
        detail_ar:
          "أدخل نطاق المؤسسة ومعرّف العميل والمفتاح السري أدناه، وسيتحقق النظام من بوابة OpenID تلقائياً.",
      },
    ],
  },
};

export default config;
