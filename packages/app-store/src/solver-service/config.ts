import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "solver-service",
  name: "Orbis Scheduler",
  name_ar: "مُجدول أوربس",
  category: "automation",
  active: true,
  icon: "CalendarRange",
  short_description:
    "Automated timetable and exam schedule generation powered by Orbis Scheduler (Timefold).",
  short_description_ar:
    "توليد الجداول الدراسية وجداول الاختبارات تلقائياً باستخدام مُجدول أوربس.",
  description: `Orbis Scheduler provides automated scheduling optimization for school timetables and examination sessions.

**Timefold Constraint Optimization & Zero-Resource Sidecar**
- In Desktop mode, runs as an automated **Tauri Native Sidecar** requiring zero setup, zero Docker, and zero background resource consumption (launches on-demand and auto-sleeps when idle).
- In Web/Cloud mode, connects seamlessly to any dedicated Solver Service cluster.

**Key Constraint Optimization**
- Complete teacher, classroom, and student class conflict prevention.
- Teacher unavailability and preferred working day constraints.
- Distribution of subject weekly hours and break slot avoidance.
- Exam conflict group separation and daily exam limits.`,
  description_ar: `يقوم مُجدول أوربس بتوليد الجداول الدراسية وجداول الاختبارات تلقائياً عبر خدمة Timefold Solver المتخصصة.

**محرك Timefold مع إدارة الموارد الذكية (Zero-Resource Sidecar)**
- في تطبيق الديسكتوب: يعمل تلقائياً كـ **Tauri Sidecar مدمج** بدون أي إعداد أو Docker، وبدون استهلاك موارد في الخلفية (يبدأ عند الطلب ويتوقف تلقائياً عند الخمول).
- في وضع السحابة / الويب: يتصل مباشرة بأي خادم جدولة خارجي بكل مرونة.

**القيود وقواعد الجدولة المعتمدة**
- منع تعارض حصص المعلمين، القاعات، والفصول الدراسية بالكامل.
- مراعاة فترات عدم توفر المعلمين والأيام المفضلة.
- توزيع الحصص الأسبوعية بالتساوي وتجنب حصص الراحة والفسح.
- منع تعارض مجموعات الاختبارات وتحديد الحد الأقصى لاختبارات اليوم الواحد.`,
  features: [
    "Native Tauri Embedded Sidecar (Zero Docker & Zero Setup)",
    "On-Demand Lifecycle (0% Idle CPU & Auto-Sleep)",
    "Dedicated Timefold Constraint Optimization",
    "Teacher, Room, and Class conflict prevention",
    "Teacher availability & preferred slots",
    "Exam scheduling & conflict groups",
  ],
  features_ar: [
    "تشغيل مدمج تلقائياً كـ Tauri Sidecar بدون Docker",
    "إدارة استهلاك الموارد (إيقاف تلقائي عند الخمول وتوفير الذاكرة)",
    "محرك Timefold لحل القيود وجدولة الحصص بكفاءة عالية",
    "منع تعارض المعلمين، القاعات، والفصول الدراسية",
    "مراعاة أوقات توفر المعلمين وساعات العمل",
    "جدولة الاختبارات وتوزيع مجموعات التعارض",
  ],
  settings: [
    {
      id: "mode",
      label: "Deployment Mode",
      label_ar: "نمط التشغيل والربط",
      description:
        "Choose between embedded desktop sidecar or external server cluster.",
      description_ar:
        "اختر بين التشغيل المدمج في الديسكتوب (Sidecar) أو خادم خارجي.",
      type: "select",
      required: true,
      value: "embedded",
      options: [
        {
          label: "Embedded Desktop Sidecar (Auto On-Demand)",
          value: "embedded",
        },
        { label: "Remote Solver Cluster (Custom URL)", value: "remote" },
      ],
    },
    {
      id: "endpoint_url",
      label: "Solver Service URL",
      label_ar: "رابط خدمة الجدولة (Solver URL)",
      description: "Endpoint URL (Default: http://127.0.0.1:8081).",
      description_ar: "عنوان الخدمة (الافتراضي: http://127.0.0.1:8081).",
      type: "url",
      required: true,
      value: "",
      placeholder: "https://solver.example.com",
      visibleWhen: { settingId: "mode", value: "remote" },
    },
    {
      id: "auto_download",
      label: "Download and prepare scheduler automatically",
      label_ar: "تنزيل وتجهيز المُجدول تلقائياً",
      description:
        "Downloads the embedded scheduler in the background if not installed yet.",
      description_ar:
        "تنزيل مُجدول أوربس المدمج في الخلفية إذا لم يكن مثبّتاً بعد.",
      type: "switch",
      required: false,
      value: true,
      visibleWhen: { settingId: "mode", value: "embedded" },
    },
  ],
  submit_label: "Install & Save",
  submit_label_ar: "تثبيت وحفظ",
  adapter_name: "solver_service",
  provider_trait: "SchedulingSolverPort",
};

export default config;
