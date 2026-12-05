import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "ocr-service",
  name: "OCR Service",
  name_ar: "خدمة التعرف الضوئي",
  category: "ai-service",
  active: true,
  icon: "ScanText",
  short_description:
    "Extract text from scanned documents, certificates, and grade sheets using OCR.",
  short_description_ar:
    "استخراج النص من المستندات الممسوحة وكشوف الدرجات باستخدام OCR.",
  description: `Optical Character Recognition for digitizing paper-based school documents and grade sheets.

**Document Digitization**
Scan and extract text from student records, certificates, grade sheets, and official documents.

**Arabic & English OCR**
Full support for Arabic text recognition alongside English, wired directly into Ask Orbis AI.`,
  description_ar: `التعرف الضوئي على الحروف لرقمنة المستندات المدرسية وكشوف الدرجات الورقية.

**رقمنة المستندات**
مسح واستخراج النصوص والدرجات من سجلات الطلاب والشهادات وكشوف الدرجات وربطها مباشرة بمساعد الذكاء الاصطناعي.

**دعم العربية والإنجليزية**
دعم كامل للتعرف على النصوص العربية والإنجليزية.`,
  features: [
    "Arabic & English OCR",
    "Document & grade sheet digitization",
    "Batch processing",
    "PDF text extraction",
    "Handwriting recognition",
  ],
  settings: [
    {
      id: "provider",
      label: "OCR Provider",
      label_ar: "مزود التعرف الضوئي",
      type: "select",
      required: true,
      value: "tesseract",
      description: "OCR engine to use.",
      description_ar: "محرك التعرف الضوئي المستخدم.",
      options: [
        { label: "Tesseract (Local)", value: "tesseract" },
        { label: "Google Vision API", value: "google-vision" },
        { label: "Azure Computer Vision", value: "azure-vision" },
      ],
    },
    {
      id: "endpoint",
      label: "Service Endpoint URL",
      label_ar: "رابط الخدمة (Endpoint)",
      type: "text",
      required: false,
      value: "",
      placeholder: "https://your-resource.cognitiveservices.azure.com",
      description:
        "Required for Azure Computer Vision (leave empty for Google Vision or Tesseract).",
      description_ar:
        "مطلوب لخدمة Azure Computer Vision (اتركه فارغاً لـ Google Vision أو Tesseract).",
    },
    {
      id: "api_key",
      label: "API Key",
      label_ar: "مفتاح API",
      type: "password",
      required: false,
      value: "",
      description:
        "API key for cloud OCR providers (not needed for Tesseract).",
      description_ar:
        "مفتاح API لمزودي الخدمة السحابيين (غير مطلوب لـ Tesseract).",
    },
    {
      id: "language",
      label: "OCR Languages",
      label_ar: "لغات التعرف الضوئي",
      type: "select",
      required: false,
      value: "ara+eng",
      description: "Primary language hint for local Tesseract OCR.",
      description_ar: "اللغات الأساسية لمحرك Tesseract المحلي.",
      options: [
        { label: "Arabic + English", value: "ara+eng" },
        { label: "Arabic Only", value: "ara" },
        { label: "English Only", value: "eng" },
      ],
    },
  ],
  adapter_name: "ocr_service",
  provider_trait: "OcrGatewayPort",
};

export default config;
