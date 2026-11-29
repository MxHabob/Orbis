import { Logo } from "./assets/logo";
import type { OrbisApp } from "../types";

const config: OrbisApp = {
  logo: Logo,
  id: "active-directory",
  name: "Active Directory / LDAP",
  name_ar: "الدليل النشط (Active Directory)",
  category: "identity",
  active: true,
  icon: "ServerCog",
  short_description:
    "Connect on-premises Active Directory or LDAP servers via the unified identity gateway.",
  short_description_ar:
    "ربط خادم Active Directory أو LDAP المحلي للمؤسسة عبر بوابة الهوية الموحدة.",
  description: `Connect your on-premises Windows Active Directory or OpenLDAP directory server to Orbis through the unified identity gateway.

**Local Network & Campus Ready**
Supports both LAN servers (\`ldap://\`) and TLS-encrypted directory servers (\`ldaps://\`), verifying network reachability and directory bind settings before activation.`,
  description_ar: `اربط خادم الدليل النشط (Active Directory) أو OpenLDAP المحلي في المدرسة أو الجامعة بنظام Orbis عبر بوابة الهوية الموحدة.

**جاهز للشبكات المحلية (LAN / Desktop)**
يدعم الاتصال عبر الشبكة المحلية (\`ldap://\`) أو المشفر (\`ldaps://\`)، مع فحص الوصول الشبكي وإعدادات الربط قبل الحفظ.`,
  features: [
    "Unified Gateway LDAP/LDAPS directory support",
    "Live host and port reachability verification",
    "Encrypted bind credentials stored in Orbis vault",
    "Ready for campus local servers & Desktop LAN",
  ],
  features_ar: [
    "دعم موحّد لبروتوكول LDAP وLDAPS عبر البوابة",
    "اختبار حي للاتصال بعنوان الخادم والمنفذ",
    "تخزين مشفر لبيانات الربط داخل خزينة Orbis",
    "مناسب لخوادم الشبكة المحلية وتطبيق سطح المكتب",
  ],
  settings: [
    {
      id: "server_url",
      label: "LDAP Server URL",
      label_ar: "عنوان خادم LDAP / LDAPS",
      type: "url",
      required: true,
      value: "",
      description:
        "Active Directory or LDAP server address (ldap:// or ldaps://).",
      description_ar: "عنوان خادم الدليل بصيغة ldap:// أو ldaps://.",
      placeholder: "ldaps://ad.school.local:636",
    },
    {
      id: "bind_dn",
      label: "Bind DN",
      label_ar: "معرّف الربط (Bind DN)",
      type: "text",
      required: true,
      value: "",
      description: "Service account Distinguished Name for directory lookup.",
      description_ar: "الاسم المميز (DN) لحساب الخدمة المسؤول عن قراءة الدليل.",
      placeholder: "CN=orbis-sync,CN=Users,DC=school,DC=local",
    },
    {
      id: "bind_password",
      label: "Bind Password",
      label_ar: "كلمة مرور الربط",
      type: "password",
      required: true,
      value: "",
      description:
        "Password for the Bind DN service account (stored encrypted).",
      description_ar: "كلمة مرور حساب الخدمة وتُحفظ مشفرة داخل النظام.",
    },
    {
      id: "base_dn",
      label: "Base DN",
      label_ar: "نطاق البحث الأساسي (Base DN)",
      type: "text",
      required: true,
      value: "",
      description: "Root Distinguished Name where organization users reside.",
      description_ar:
        "المسار الجذري في الدليل الذي يحتوي على حسابات المستخدمين.",
      placeholder: "OU=Staff,DC=school,DC=local",
    },
  ],
  adapter_name: "active-directory",
  provider_trait: "IdentityProvider",
  protocol: "ldap_bind",
  setup_guide: {
    docs_url:
      "https://learn.microsoft.com/windows-server/identity/ad-ds/get-started/virtual-dc/active-directory-domain-services-overview",
    steps: [
      {
        title: "Create Read-Only Service Account",
        title_ar: "إنشاء حساب خدمة للقراءة في Active Directory",
        detail:
          "Create a dedicated AD service account with read permission on your target Organizational Unit (OU).",
        detail_ar:
          "أنشئ حساب خدمة مخصص في AD بصلاحية قراءة على الوحدة التنظيمية (OU) المطلوبة.",
      },
      {
        title: "Ensure Port 389 / 636 Reachability",
        title_ar: "التأكد من فتح المنفذ الشبكي",
        detail:
          "Confirm the Orbis server can reach port 636 (LDAPS) or 389 (LDAP) on your domain controller.",
        detail_ar:
          "تأكد من وصول خادم Orbis إلى المنفذ 636 (LDAPS) أو 389 (LDAP) على خادم النطاق.",
      },
    ],
  },
};

export default config;
