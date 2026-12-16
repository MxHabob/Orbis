import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "google-meet",
  name: "Google Meet",
  name_ar: "جوجل ميت",
  category: "communication",
  active: true,
  icon: "VideoCamera",
  short_description:
    "Launch Google Meet sessions from Orbis Live with automatic student enrollment checks.",
  short_description_ar:
    "إطلاق حصص Google Meet من أوربيس لايف مع التحقق التلقائي من تسجيل الطلاب.",
  description: `Connect Google Meet links directly to Orbis Live virtual classroom sessions.`,
  features: [
    "External Google Meet Links",
    "Enrollment-Verified Join Access",
    "Automatic Join Attendance",
  ],
  settings: [
    {
      id: "api_url",
      label: "Workspace Domain",
      label_ar: "نطاق Google Workspace",
      type: "text",
      required: false,
      value: "",
      placeholder: "school.edu",
      description: "Optional Google Workspace domain for Meet sessions.",
      description_ar: "نطاق المؤسسة على Google Workspace (اختياري).",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
