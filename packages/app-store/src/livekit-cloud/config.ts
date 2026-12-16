import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "livekit-cloud",
  name: "LiveKit Cloud",
  name_ar: "لايف كيت السحابي (LiveKit Cloud)",
  category: "communication",
  active: true,
  icon: "VideoCamera",
  short_description:
    "Connect LiveKit Cloud SFU instead of self-hosted Docker LiveKit for global low-latency classrooms.",
  short_description_ar:
    "ربط خدمة LiveKit Cloud السحابية كبديل عن الخادم المحلي لبث الفصول الافتراضية بزمن استجابة منخفض.",
  description: `Use LiveKit Cloud as your managed WebRTC SFU for Orbis Live virtual classrooms.`,
  features: [
    "Managed Global WebRTC SFU",
    "Automatic JWT Token Issuance",
    "Auto-Attendance & LMS Sync",
  ],
  settings: [
    {
      id: "api_url",
      label: "LiveKit WebSocket URL",
      label_ar: "رابط LiveKit (WSS)",
      type: "url",
      required: true,
      value: "",
      placeholder: "wss://your-project.livekit.cloud",
      description: "Your LiveKit Cloud project WebSocket URL.",
      description_ar: "رابط مشروع LiveKit Cloud بصيغة wss://.",
    },
    {
      id: "api_key",
      label: "API Key",
      label_ar: "مفتاح الـ API",
      type: "text",
      required: true,
      value: "",
      placeholder: "API...",
      description: "LiveKit Cloud API Key.",
      description_ar: "مفتاح API الخاص بمشروع LiveKit.",
    },
    {
      id: "api_secret",
      label: "API Secret",
      label_ar: "المفتاح السري (API Secret)",
      type: "password",
      required: true,
      value: "",
      placeholder: "••••••••",
      description: "LiveKit Cloud API Secret (encrypted at rest).",
      description_ar: "المفتاح السري لـ LiveKit (يُحفظ مشفراً).",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
