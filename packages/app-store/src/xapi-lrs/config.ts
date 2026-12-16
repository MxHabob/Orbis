import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "xapi-lrs",
  name: "External xAPI LRS",
  name_ar: "مستودع تعلم xAPI LRS",
  category: "learning",
  active: true,
  icon: "ChartBar",
  short_description:
    "Stream Experience API (xAPI / Tin Can) learning statements from H5P and SCORM content to an external LRS.",
  short_description_ar:
    "إرسال بيانات التفاعل xAPI من محتوى H5P وSCORM إلى مستودع تعلم خارجي (LRS).",
  description: `Connect Orbis Learning to an external Learning Record Store (LRS) using the Experience API (xAPI) standard.

**Real-time Statement Forwarding**
Forward student interactions, completions, and quiz results from H5P and SCORM packages.`,
  features: [
    "xAPI 1.0.3 Statements",
    "Basic / Bearer LRS Auth",
    "H5P & SCORM event forwarding",
  ],
  settings: [
    {
      id: "endpoint_url",
      label: "LRS Endpoint URL",
      label_ar: "رابط نقطة نهاية LRS",
      type: "url",
      required: true,
      value: "",
      placeholder: "https://lrs.example.com/xapi",
      description: "Base URL of the external xAPI Learning Record Store.",
      description_ar: "الرابط الأساسي لمستودع بيانات التعلم الخارجي.",
    },
    {
      id: "api_key",
      label: "LRS Key / Token",
      label_ar: "مفتاح المصادقة",
      type: "password",
      required: true,
      value: "",
      placeholder: "••••••••",
      description: "API key or bearer token for authenticating xAPI requests.",
      description_ar: "مفتاح API أو رمز المصادقة لإرسال البيانات.",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
