import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "jitsi-meet",
  name: "Jitsi Meet",
  name_ar: "جيتسي ميت",
  category: "communication",
  active: true,
  icon: "VideoCamera",
  short_description:
    "Connect self-hosted or cloud Jitsi Meet servers as an external Orbis Live provider.",
  short_description_ar:
    "ربط خوادم Jitsi Meet السحابية أو المحلية كمزود خارجي لحصص أوربيس لايف.",
  description: `Use Jitsi Meet rooms seamlessly within Orbis Live schedules and LMS lessons.`,
  features: [
    "Self-Hosted or Cloud Jitsi",
    "Zero-Config Room Links",
    "LMS & Attendance Sync",
  ],
  settings: [
    {
      id: "api_url",
      label: "Jitsi Server URL",
      label_ar: "رابط خادم Jitsi",
      type: "url",
      required: false,
      value: "https://meet.jit.si",
      placeholder: "https://meet.jit.si",
      description: "Base URL of your Jitsi Meet instance.",
      description_ar: "الرابط الأساسي لخادم Jitsi Meet.",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
