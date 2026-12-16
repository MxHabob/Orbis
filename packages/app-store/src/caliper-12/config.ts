import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "caliper-12",
  name: "IMS Caliper 1.2 Sensor",
  name_ar: "مستشعر Caliper 1.2",
  category: "learning",
  active: true,
  icon: "ChartBar",
  short_description:
    "Stream standardized 1EdTech Caliper 1.2 analytics envelopes to external institutional data warehouses.",
  short_description_ar:
    "تصدير وبث أحداث التحليلات القياسية Caliper 1.2 إلى مستودعات البيانات التعليمية.",
  description: `Emit standardized IMS Caliper Analytics 1.2 JSON-LD envelopes from Orbis Learning courses and assessments.`,
  features: [
    "Caliper 1.2 JSON-LD Envelopes",
    "Sensor ID & Bearer Token Auth",
    "Course & Assessment Event Telemetry",
  ],
  settings: [
    {
      id: "endpoint_url",
      label: "Caliper Endpoint URL",
      label_ar: "رابط مستقبل Caliper",
      type: "url",
      required: true,
      value: "",
      placeholder: "https://analytics.example.com/caliper",
      description: "Target HTTPS endpoint receiving Caliper 1.2 envelopes.",
      description_ar: "رابط HTTPS المستقبل لحزم أحداث Caliper 1.2.",
    },
    {
      id: "api_key",
      label: "Sensor Bearer Token",
      label_ar: "رمز المستشعر (Bearer Token)",
      type: "password",
      required: true,
      value: "",
      placeholder: "••••••••",
      description: "Bearer token sent in Authorization header.",
      description_ar: "رمز المصادقة المرسل مع طلبات Caliper.",
    },
  ],
  provider_trait: "IntegrationProvider",
};

export default config;
