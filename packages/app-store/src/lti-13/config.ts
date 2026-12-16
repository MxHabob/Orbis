import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "lti-13",
  name: "LTI 1.3 Advantage",
  name_ar: "تكامل LTI 1.3 Advantage",
  category: "learning",
  active: true,
  icon: "AcademicCap",
  short_description:
    "Connect external LTI 1.3 Advantage tools, deep linking, and Assignment & Grade Services (AGS).",
  short_description_ar:
    "ربط أدوات LTI 1.3 Advantage الخارجية، والربط العميق، ومزامنة الدرجات (AGS).",
  description: `Integrate external 1EdTech LTI 1.3 Advantage tools directly into Orbis Learning courses.

**OIDC & Deep Linking**
Launch external interactive tools securely using OpenID Connect and OAuth 2.0 JWT assertions.

**Assignment & Grade Services (AGS)**
Automatically pass scores from external LTI tools back into Orbis gradebooks.`,
  features: [
    "OIDC 1.0 & OAuth 2.0 Launch",
    "LTI Deep Linking 2.0",
    "Assignment & Grade Services (AGS)",
    "Names & Role Provisioning (NRPS)",
  ],
  settings: [
    {
      id: "issuer",
      label: "Platform Issuer URL",
      label_ar: "رابط المُصدر (Issuer URL)",
      type: "url",
      required: true,
      value: "",
      placeholder: "https://tool.example.com",
      description: "Issuer identifier for the external LTI 1.3 tool.",
      description_ar: "معرف المُصدر للأداة الخارجية المتوافقة مع LTI 1.3.",
    },
    {
      id: "client_id",
      label: "Client ID",
      label_ar: "معرف العميل (Client ID)",
      type: "text",
      required: true,
      value: "",
      placeholder: "lti-client-123",
      description: "OAuth 2.0 Client ID assigned to the LTI tool.",
      description_ar: "معرف العميل المخصص لأداة LTI.",
    },
    {
      id: "jwks_url",
      label: "Public JWKS URL",
      label_ar: "رابط مفاتيح التحقق (JWKS URL)",
      type: "url",
      required: true,
      value: "",
      placeholder: "https://tool.example.com/.well-known/jwks.json",
      description:
        "Public JSON Web Key Set URL for JWT signature verification.",
      description_ar: "رابط مفاتيح JWKS العامة للتحقق من توقيع الرموز.",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
