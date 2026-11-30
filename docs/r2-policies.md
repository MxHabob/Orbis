# Cloudflare R2 Storage, Caching, CORS & Retention Policies

هذا المستند يوثق السياسات المعمارية والأمنية المعتمدة في مستودع **Orbis** لاستضافة ملفات التثبيت والتحديثات التلقائية على **Cloudflare R2** (`https://updates.mulverse.com`).

---

## 1. عزل المسارات (Prefix Isolation)
يُشارك الباكيت (`CLOUDFLARE_R2_BUCKET`) مع منتجات Mulverse الأخرى (مثل `aqardesk/`). لذلك يلتزم Orbis بالمسار المعزول `/orbis/` فقط:

```text
s3://<bucket>/
├── orbis/
│   ├── latest.json                  # بيان التحديث التلقائي لـ Tauri v2 (بدون كاش)
│   ├── downloads.json               # بيان التحميل للموقع orbis.mulverse.com (بدون كاش)
│   ├── releases/
│   │   └── vX.Y.Z/
│   │       ├── Orbis-X.Y.Z-windows-x86_64-setup.exe
│   │       ├── Orbis-X.Y.Z-macos-aarch64.app.tar.gz
│   │       ├── Orbis-X.Y.Z-macos-aarch64.dmg
│   │       ├── Orbis-X.Y.Z-linux-x86_64.AppImage
│   │       ├── Orbis-X.Y.Z-linux-x86_64.deb
│   │       └── SHA256SUMS.txt
│   ├── api/
│   │   ├── latest.json
│   │   └── releases/vX.Y.Z/...
│   ├── cli/
│   │   ├── latest.json
│   │   └── releases/vX.Y.Z/...
│   └── solver/
│       ├── orbis-solver.json        # بيان المجدول الموقّع (بدون كاش — ORBIS_SOLVER_MANIFEST_URL)
│       ├── latest.json
│       └── releases/solver-vX.Y.Z/...
└── aqardesk/                        # محمي تماماً — لا يلمسه Orbis أبداً
```

تتحقق دالة `assertIsolatedDestination` ودالة `planR2ReleasePrune` في [`upload-tauri-updater-r2.mjs`](file:///run/media/mohamed/data/projects/Orbis/apps/desktop/scripts/upload-tauri-updater-r2.mjs) برمجياً من عدم كتابة أو حذف أي كائن خارج `s3://<bucket>/orbis/`.

---

## 2. سياسة التخزين المؤقت (Cache-Control & Cloudflare Edge Cache Rules)

| نوع الملف | ترويسة `Cache-Control` | ترويسة `Content-Type` | القاعدة على Cloudflare Edge |
| :--- | :--- | :--- | :--- |
| `latest.json` و`downloads.json` و`orbis-solver.json` | `no-cache, no-store, must-revalidate` | `application/json` | **Bypass Cache** (قواعد Cache Rules على المسار `*/latest.json` و`*/downloads.json` و`*/orbis-solver.json`) |
| ملفات التثبيت والتحديث تحت `/releases/vX.Y.Z/` | `public, max-age=31536000, immutable` | حسب الصيغة (`.exe`, `.dmg`, `.deb`, `.AppImage`) | **Cache Everything** (Edge TTL = 1 year) |
| `SHA256SUMS.txt` | `public, max-age=31536000, immutable` | `text/plain; charset=utf-8` | **Cache Everything** |

> [!IMPORTANT]
> يُرفع `latest.json` و`downloads.json` **في الخطوة الأخيرة فقط** بعد اكتمال رفع جميع الملفات الثنائية وملفات التثبيت بنجاح، مما يمنع حصول المستخدم أو الـ Updater على رابط يشير إلى ملف غير مكتمل الرفع (Atomic Pointer Swap).

---

## 3. سياسة الاحتفاظ والحذف (Retention & Rollback Policy)
- يحتفظ السكربت بآخر **3 إصدارات مستقرة** (`R2_RETAINED_RELEASES=3` افتراضياً، مع حد أدنى إجباري `2` وحد أقصى `20`) لتوفير إمكانية التراجع (Rollback) وحماية المستخدمين الذين يبدؤون التحميل أثناء نشر إصدار جديد.
- يرفض السكربت حذف أي إصدار قديم إذا لم يثبت وجود الإصدار الجديد في R2 وأنه الأحدث وفق SemVer.

---

## 4. سياسة دورة الحياة (Lifecycle Policy — Incomplete Multipart Uploads)
لأن رفع الملفات الكبيرة عبر S3 API قد ينقطع، تُطبق قاعدة [`r2-lifecycle-policy.json`](file:///run/media/mohamed/data/projects/Orbis/apps/desktop/scripts/r2-lifecycle-policy.json) لإجهاض أي رفع متعدد الأجزاء غير مكتمل (`AbortIncompleteMultipartUpload`) بعد **يوم واحد (1 day)** لتفادي تراكم تكاليف تخزين مخفية.

---

## 5. سياسة CORS
ملف [`r2-cors-policy.json`](file:///run/media/mohamed/data/projects/Orbis/apps/desktop/scripts/r2-cors-policy.json) يسمح بطلبات `GET` و`HEAD` فقط من نطاقات `https://orbis.mulverse.com` و`https://*.mulverse.com` وأصول Tauri (`tauri://localhost`, `https://tauri.localhost`)، مع إتاحة ترويسات `Range` و`ETag` لدعم استئناف التحميل.

لتطبيق سياسات CORS وLifecycle على الباكيت:
```bash
bun run apps/desktop/scripts/r2-apply-policies.mjs --dry-run
bun run apps/desktop/scripts/r2-apply-policies.mjs
```

---

## 6. سياسة صلاحيات مفاتيح R2 (IAM Least Privilege)
- يجب إنشاء **R2 API Token** بصلاحية **Object Read & Write** مقيدة بباكيت التحديثات فقط (`CLOUDFLARE_R2_BUCKET`).
- يمنع استخدام مفاتيح Admin على مستوى الحساب الكامل داخل GitHub Actions.
- تُحفظ المفاتيح في GitHub Secrets (`CLOUDFLARE_R2_ACCESS_KEY_ID`, `CLOUDFLARE_R2_SECRET_ACCESS_KEY`) ولا تُطبع في السجلات مطلقاً.
