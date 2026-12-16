import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "zoom",
  name: "Zoom Meetings",
  name_ar: "اجتماعات Zoom",
  category: "communication",
  active: true,
  icon: "VideoCamera",
  short_description:
    "Host external Zoom live classes linked to Orbis timetables and automatic attendance.",
  short_description_ar:
    "استضافة حصص Zoom المباشرة وربطها بجدول أوربيس وتسجيل الحضور تلقائياً.",
  description: `Connect Zoom Meetings as an external live classroom provider in Orbis Live.`,
  features: [
    "External Zoom Meeting Links",
    "Timetable & LMS Lesson Linking",
    "Automatic Join Attendance",
  ],
  settings: [
    {
      id: "account_id",
      label: "Zoom Account ID",
      label_ar: "معرف حساب Zoom",
      type: "text",
      required: false,
      value: "",
      placeholder: "zoom-account-id",
      description: "Optional Zoom Server-to-Server OAuth Account ID.",
      description_ar: "معرف حساب Zoom اختياري للربط التلقائي.",
    },
    {
      id: "api_url",
      label: "API Endpoint",
      label_ar: "رابط الـ API",
      type: "url",
      required: false,
      value: "https://api.zoom.us/v2",
      placeholder: "https://api.zoom.us/v2",
      description: "Zoom REST API base URL.",
      description_ar: "رابط واجهة Zoom البرمجية.",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
