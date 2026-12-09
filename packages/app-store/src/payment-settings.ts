import type { AppSetting } from "./types";

export function genericPaymentGatewaySettings(options?: {
  defaultApiUrl?: string;
  includeSupportedMethods?: boolean;
}): AppSetting[] {
  const settings: AppSetting[] = [
    {
      id: "secret_key",
      label: "Secret Key / API Token",
      label_ar: "المفتاح السري / رمز الـ API",
      type: "password",
      required: true,
      value: "",
      description:
        "Private API key or merchant secret provided by the gateway.",
      description_ar: "المفتاح السري الخاص بالتاجر المعتمد لدى البوابة.",
    },
    {
      id: "api_url",
      label: "API Endpoint URL",
      label_ar: "رابط واجهة الربط (API URL)",
      type: "url",
      required: true,
      value: options?.defaultApiUrl ?? "",
      placeholder: "https://api.provider.com/v1/payments",
      description: "REST payment endpoint used by the unified gateway driver.",
      description_ar: "رابط نقطة نهاية الدفع المعتمدة لتنفيذ العمليات.",
    },
    {
      id: "test_mode",
      label: "Sandbox Mode",
      label_ar: "الوضع التجريبي",
      type: "switch",
      required: false,
      value: true,
      description: "Use sandbox/testing environment before going live.",
      description_ar: "تفعيل بيئة الاختبار قبل التشغيل الفعلي.",
    },
  ];

  if (options?.includeSupportedMethods) {
    settings.push({
      id: "supported_methods",
      label: "Supported Methods",
      label_ar: "طرق الدفع المدعومة",
      type: "select",
      required: false,
      value: "all",
      description: "Choose which payment methods this gateway provides.",
      description_ar: "اختر طرق الدفع التي توفرها هذه البوابة.",
      options: [
        { label: "All (Card + Apple Pay)", value: "all" },
        { label: "Mada + Apple Pay", value: "mada_apple_pay" },
      ],
    });
  }

  return settings;
}
