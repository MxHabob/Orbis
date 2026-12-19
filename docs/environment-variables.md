# دليل متغيرات البيئة والإعدادات (Mulverse & Orbis)

يوضح هذا المستند جميع متغيرات البيئة المعتمدة حالياً في منصتي **Mulverse** و**Orbis**، مع حالة الإلزام، والقيم الافتراضية، وطريقة التوليد الآمن للمفاتيح والأسرار، إضافةً إلى المتغيرات القديمة التي تم الاستغناء عنها.

---

## 1. منصة التراخيص والإطلاقات — Mulverse (`/data/projects/Mulverse`)

### أ. قاعدة البيانات والخادم

| المتغير | الحالة | الافتراضي | الوصف وطريقة التوليد / الإعداد |
| --- | --- | --- | --- |
| `MULVERSE_DATABASE_URL` | **إلزامي** | — | سلسلة اتصال PostgreSQL، مثل: `postgresql://mulverse:STRONG_PASS@localhost:5432/mulverse_db` |
| `MULVERSE_HOST` | اختياري | `0.0.0.0` | عنوان الاستماع للخادم. |
| `MULVERSE_PORT` | اختياري | `8080` | منفذ الاستماع للخادم. |
| `MULVERSE_PUBLIC_BASE_URL` | **إلزامي في الإنتاج** | `https://api.mulverse.com` | الرابط العام للمنصة عبر HTTPS (بدون `/` في النهاية). |
| `CORS_ALLOWED_ORIGINS` | اختياري | — | قائمة نطاقات CORS المسموح بها مفصولة بفاصلة، مثل: `https://mulverse.com,https://admin.mulverse.com` |

### ب. التشفير والأمان وإدارة الإطلاقات

| المتغير | الحالة | الافتراضي | الوصف وطريقة التوليد / الإعداد |
| --- | --- | --- | --- |
| `MULVERSE_SIGNING_MASTER_KEY` | **إلزامي في الإنتاج** | — | مفتاح رئيسي (`AES-256-GCM`) لتشفير مفاتيح توقيع `Ed25519` داخل قاعدة البيانات. يُولَّد بـ: `openssl rand -base64 32` (32 بايت Base64 أو عبارة مرور ≥ 32 محرفاً). **حافظ على ثباته ونسخه الاحتياطي الآمن.** |
| `MULVERSE_SIGNING_KEY_DIR` | اختياري | `./keys` | مجلد تخزين مواد مفاتيح التوقيع. |
| `MULVERSE_AUTH_CHALLENGE_SECRET` | **موصى به في الإنتاج** | UUID عشوائي عند الإقلاع | سر توقيع تحديات المصادقة (أمر التوليد: `openssl rand -hex 32`). يُفضّل تثبيته في الإنتاج ليبقى صالحاً عبر إعادة التشغيل أو تعدد النسخ. |
| `MULVERSE_RELEASE_API_TOKEN` | **إلزامي لأتمتة CI** | — | رمز Bearer يُستخدم في CI لتسجيل ونشر الإصدارات (أمر التوليد: `openssl rand -hex 32`). |
| `MULVERSE_ARTIFACT_STORAGE_DIR` | اختياري | `./artifact-storage` | مسار التخزين المحلي لأصول الإصدارات عند الحاجة. |

### ج. Cloudflare DNS وخدمة LAN DNS / ACME لعملاء Orbis

| المتغير | الحالة | الافتراضي | الوصف وطريقة التوليد / الإعداد |
| --- | --- | --- | --- |
| `CLOUDFLARE_API_TOKEN` | **إلزامي لـ LAN DNS** | — | API Token من لوحة Cloudflare بصلاحية `Zone:DNS:Edit` على النطاق المستهدف فقط. |
| `CLOUDFLARE_ZONE_ID` | **إلزامي لـ LAN DNS** | — | معرّف المنطقة (Zone ID) من صفحة Overview في Cloudflare. |
| `ORBIS_LAN_BASE_DOMAIN` | اختياري | `lan.mulverse.com` | النطاق الأساسي الذي تُنشأ تحته سجلات الشبكة المحلية وشهادات ACME. |
| `MULVERSE_REQUIRE_LAN_DNS_POP` | اختياري | `false` | اضبطه على `true` لفرض توقيع إثبات ملكية الجهاز (`Ed25519` + نافذة `±300s`) على جميع طلبات LAN DNS وACME بعد تحديث عملاء Orbis إلى `v1.2.44+`. |

### د. تسجيل الدخول عبر Google والاختبارات

| المتغير | الحالة | الافتراضي | الوصف |
| --- | --- | --- | --- |
| `GOOGLE_CLIENT_ID` | اختياري | — | معرّف عميل OAuth من Google Cloud Console. |
| `GOOGLE_CLIENT_SECRET` | اختياري | — | سر عميل OAuth من Google Cloud Console. |
| `GOOGLE_REDIRECT_URI` | اختياري | — | رابط إعادة التوجيه المسجل في Google Cloud Console. |
| `MULVERSE_TEST_DATABASE_URL` | للاختبارات فقط | — | قاعدة بيانات PostgreSQL معزولة لتشغيل اختبارات التكامل. |

---

## 2. منصة Orbis (`/data/projects/Orbis`)

### أ. الخادم الخلفي وCLI وWorker (`apps/api-rust`)

#### 1) التشغيل والشبكة
| المتغير | الحالة | الافتراضي | الوصف |
| --- | --- | --- | --- |
| `APP_ENV` (أو `ORBIS_ENV` / `RUST_ENV`) | اختياري | `production` في release / `development` في debug | بيئة التشغيل (`development` أو `production`). |
| `PORT` | اختياري | `3000` | منفذ الاستماع للـ API. |
| `BIND_HOST` | اختياري | `0.0.0.0` | عنوان الربط للـ API. |
| `ORBIS_PUBLIC_HOST` | اختياري | — | اسم المضيف العام للخادم عند استخدامه خلف Reverse Proxy أو نطاق مخصص. |
| `ORBIS_WEB_ORIGINS` | اختياري | — | نطاقات الويب المسموح بها في CORS (مفصولة بفاصلة)، مثل: `https://school.example.com`. |
| `ORBIS_SLOW_REQUEST_MS` | اختياري | — | عتبة تسجيل الطلبات البطيئة بالمللي ثانية. |

#### 2) قاعدة البيانات والتخزين
| المتغير | الحالة | الافتراضي | الوصف |
| --- | --- | --- | --- |
| `DATABASE_URL` | **إلزامي في الإنتاج** | — | رابط قاعدة البيانات (`postgresql://...` في الإنتاج، أو SQLite). في التطوير المحلي مع سطح المكتب تُدار الإعدادات عبر ملف التهيئة. |
| `ORBIS_DB_MAX_CONNECTIONS` | اختياري | افتراضي المجمع | الحد الأقصى لاتصالات قاعدة البيانات. |
| `STORAGE_LOCAL_ROOT` | اختياري | مسار البيانات الافتراضي | المجلد الجذري لتخزين الملفات والمرفقات محلياً. |
| `ORBIS_LICENSE_DATA_DIR` | اختياري | مسار بيانات النظام | مجلد حفظ لقطة الترخيص وهوية التثبيت. |
| `ORBIS_CLI_DIR` | اختياري | مسار بيانات المستخدم | مجلد حالة `orbis-cli`. |
| `ORBIS_SERVER_CONFIG_FILE` | اختياري | `server.json` داخل مجلد البيانات | مسار مخصص لملف إعدادات الخادم. |

#### 3) الأمان والمفاتيح وTLS
| المتغير | الحالة | الافتراضي | الوصف وطريقة التوليد |
| --- | --- | --- | --- |
| `JWT_SECRET` | **إلزامي في الإنتاج** | — | سر توقيع رموز JWT (≥ 32 محرفاً، ويرفض القيم التجريبية المعروفة). التوليد: `openssl rand -hex 32` |
| `MFA_ENCRYPTION_KEY` | **إلزامي في الإنتاج** (عند تعدد النسخ/CLI) | يُشتق في التطوير فقط | مفتاح تشفير أسرار المصادقة الثنائية؛ يجب أن يكون ثابتاً ومتطابقاً بين الخادم وCLI. التوليد: `openssl rand -hex 32` |
| `CREDENTIALS_DIRECTORY` | اختياري (تلقائي عبر `systemd`) | — | يضبطه `systemd` تلقائياً عند استخدام `LoadCredential=` لقراءة سر هوية الجهاز (`installation-id`) بأمان. |
| `TLS_ENABLED` | اختياري | `false` | تفعيل TLS المباشر على الخادم (`true`/`false`) عند عدم إنهاء TLS في Reverse Proxy. |
| `TLS_CERT_PATH` | عند `TLS_ENABLED=true` | — | مسار ملف شهادة TLS (`fullchain.pem`). |
| `TLS_KEY_PATH` | عند `TLS_ENABLED=true` | — | مسار ملف المفتاح الخاص للشهادة (`privkey.pem`). |
| `TLS_FINGERPRINT` | اختياري | — | بصمة الشهادة SHA-256 عند الحاجة للتثبيت. |

#### 4) التكامل مع Mulverse وتراخيص Orbis
| المتغير | الحالة | الافتراضي | الوصف وطريقة التوليد |
| --- | --- | --- | --- |
| `MULVERSE_API_URL` (أو `MULVERSE_BASE_URL`) | اختياري | `https://api.mulverse.com` | عنوان API لمنصة Mulverse. |
| `MULVERSE_ORBIS_ENCRYPTION_KEY` | **إلزامي عند ربط التراخيص** | — | مفتاح `32` بايت بصيغة Hex (`64` محرفاً) لتشفير بيانات/مفاتيح تكامل Mulverse محلياً. التوليد: `openssl rand -hex 32` |
| `MULVERSE_LICENSE_KEY_ID` | **إلزامي في البناء الرسمي** | — | معرّف مفتاح التحقق العام المضمَّن وقت البناء (Compile-time). |
| `MULVERSE_LICENSE_PUBLIC_KEY_B64` | **إلزامي في البناء الرسمي** | — | المفتاح العام `Ed25519` بصيغة Base64 (المأخوذ من Mulverse) للتحقق من التراخيص دون اتصال. |
| `ORBIS_RELEASES_BASE_URL` | اختياري | — | رابط أساسي بديل لتنزيل إصدارات CLI/الخادم. |

#### 5) البث المباشر وWorker
| المتغير | الحالة | الافتراضي | الوصف |
| --- | --- | --- | --- |
| `LIVEKIT_URL` | اختياري (للفصول المباشرة) | — | رابط خادم LiveKit (`wss://livekit.example.com`). |
| `LIVEKIT_API_KEY` | اختياري (للفصول المباشرة) | — | مفتاح LiveKit API من إعدادات خادم LiveKit. |
| `LIVEKIT_API_SECRET` | اختياري (للفصول المباشرة) | — | سر LiveKit API من إعدادات خادم LiveKit. |
| `ORBIS_WORKER_AUTOPILOT_TICK_SECS` | اختياري | — | الفاصل الزمني بالثواني لدورة الـ Worker. |
| `ORBIS_WORKER_EVENT_POLL_MS` | اختياري | — | الفاصل الزمني بالمللي ثانية لاستطلاع الأحداث. |

---

### ب. واجهة الويب وسطح المكتب (`apps/web` & `apps/desktop`)

| المتغير | الحالة | الافتراضي | الوصف |
| --- | --- | --- | --- |
| `VITE_API_URL` | **إلزامي للويب** | `http://localhost:3000` (أو `same-origin` في Docker) | عنوان API للواجهة عند العمل في المتصفح. |
| `VITE_APP_ENV` | اختياري | `development` | وضع الواجهة (`development` / `production`). |
| `VITE_ORBIS_TEMPLATE_CATALOG_URL` | اختياري | — | رابط HTTPS لملف JSON الخاص بفهرس القوالب الجاهزة. |

---

### ج. تطبيق الموبايل (`apps/mobile`)

| المتغير | الحالة | الافتراضي | الوصف |
| --- | --- | --- | --- |
| `EXPO_PUBLIC_MULVERSE_API_URL` | اختياري | `https://api.mulverse.com` | رابط Mulverse المضمّن في حزمة الموبايل للبحث عن المؤسسات. |
| `ORBIS_REQUIRE_RELEASE_SIGNING` | **إلزامي في الإصدارات** | `false` (`true` تلقائياً في `CI=true`) | يفرض وجود توقيع Release Android حقيقي ويمنع الرجوع إلى `debug.keystore`. |

---

## 3. المتغيرات القديمة التي تم حذفها / الاستغناء عنها

### في Mulverse:
- `CLOUDFLARE_ACCOUNT_ID`، `CLOUDFLARE_R2_BUCKET`، `CLOUDFLARE_R2_ACCESS_KEY_ID`، `CLOUDFLARE_R2_SECRET_ACCESS_KEY`، `CLOUDFLARE_R2_PUBLIC_BASE_URL`، `MULVERSE_ARTIFACT_STORAGE_PROVIDER`، `MULVERSE_ARTIFACT_STAGING_DIR` (تم إيقاف الرفع إلى R2 من داخل منصة Mulverse).

### في Orbis:
- متغيرات الذكاء الاصطناعي القديمة (`GEMINI_API_KEY`، `GEMINI_MODEL`، `OPENAI_API_KEY`، `OPENAI_BASE_URL`، `OPENAI_MODEL`، `ANTHROPIC_API_KEY`، `ANTHROPIC_MODEL`، `LLM_PROVIDER`، `OLLAMA_URL`، `OLLAMA_MODEL`): يُدار الذكاء الاصطناعي الآن بالكامل عبر **التكاملات (App Store Integrations)** لكل مؤسسة.
- `SOLVER_SERVICE_URL`: تم الاستغناء عن خدمة الجدولة المنفصلة.
- `CORS_ORIGINS` و`MAX_REQUEST_BYTES` و`ORBIS_API_DATABASE_URL`: غير مستخدمة في الخادم الحالي (يُستخدم `ORBIS_WEB_ORIGINS` و`DATABASE_URL`).
- `ORBIS_DEV_ALLOW_LOCAL_HTTP`: تم حذفه من تطبيق الموبايل لفرض HTTPS-only.

---

## 4. متغيرات وأسرار CI/CD (GitHub Actions — `.github/workflows/`)

### أ. أسرار المستودع (`Repository Secrets`)

| الاسم | المسارات المستخدمة | الوصف وطريقة التوليد / الحصول عليه |
| --- | --- | --- |
| `GITHUB_TOKEN` | تلقائي في GitHub | يُوفَّر تلقائياً من GitHub Actions لنشر صور GHCR (`backend-release.yml`, `web-release.yml`) وإدارة الإصدارات وفحص `cargo-audit`. |
| `MULVERSE_RELEASE_API_TOKEN` | `release.yml`, `backend-release.yml`, `web-release.yml`, `mobile-release.yml`, `mulverse.yml` | رمز Bearer يطابق `MULVERSE_RELEASE_API_TOKEN` في خادم Mulverse؛ التوليد: `openssl rand -hex 32`. |
| `CLOUDFLARE_R2_ACCESS_KEY_ID` | `release.yml`, `backend-release.yml`, `web-release.yml`, `mobile-release.yml` | مفتاح الوصول لحاوية Cloudflare R2 التي ترفع إليها مسارات CI أصول الإصدارات (R2 S3 API Token). |
| `CLOUDFLARE_R2_SECRET_ACCESS_KEY` | `release.yml`, `backend-release.yml`, `web-release.yml`, `mobile-release.yml` | المفتاح السري الموافق لـ `CLOUDFLARE_R2_ACCESS_KEY_ID` من Cloudflare R2. |
| `TAURI_SIGNING_PRIVATE_KEY` | `release.yml` | المفتاح الخاص لتوقيع حزم التحديث التلقائي لسطح المكتب (Tauri Updater). يُولَّد عبر `bunx tauri signer generate`. |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | `release.yml` | كلمة مرور فك قفل `TAURI_SIGNING_PRIVATE_KEY` (إن وُجدت عند التوليد). |
| `ANDROID_KEYSTORE_BASE64` | `mobile-release.yml` | ملف `release.keystore` محوّل إلى Base64 (`base64 -w0 release.keystore`) لتوقيع APK الإنتاجي. |
| `ANDROID_KEYSTORE_PASSWORD` | `mobile-release.yml` | كلمة مرور ملف Keystore الخاص بـ Android. |
| `ANDROID_KEY_ALIAS` | `mobile-release.yml` | الاسم المستعار للمفتاح داخل Keystore (مثل `orbis`). |
| `ANDROID_KEY_PASSWORD` | `mobile-release.yml` | كلمة مرور المفتاح داخل Keystore. |

### ب. متغيرات المستودع (`Repository Variables`)

| الاسم | المسارات المستخدمة | الوصف والقيمة المتوقعة |
| --- | --- | --- |
| `CLOUDFLARE_R2_ACCOUNT_ID` | `release.yml`, `backend-release.yml`, `web-release.yml`, `mobile-release.yml` | معرّف حساب Cloudflare المكوّن من `32` خانة Hex (لوحة Cloudflare R2). |
| `CLOUDFLARE_R2_BUCKET` | `release.yml`, `backend-release.yml`, `web-release.yml`, `mobile-release.yml` | اسم حاوية R2 المستضيفة لحزم الإصدارات (مثل `orbis-releases`). |
| `R2_RETAINED_RELEASES` | `release.yml` | عدد الإصدارات المحتفظ بها في R2 عند التنظيف التلقائي (الافتراضي: `3`). |
| `TAURI_UPDATER_ENDPOINT` | `release.yml`, `backend-release.yml`, `web-release.yml`, `mobile-release.yml`, `mulverse.yml` | الرابط العام عبر HTTPS لمخزن التحديثات/الأصول في R2 (مثل `https://updates.mulverse.com`). |
| `TAURI_UPDATER_PUBLIC_KEY` | `release.yml` | المفتاح العام المقابل لـ `TAURI_SIGNING_PRIVATE_KEY` (يُنتجه `tauri signer generate`). |
| `MULVERSE_API_BASE_URL` | `mulverse.yml` | رابط منصة Mulverse المستخدم عند مزامنة بيانات الإصدارات من CI (مثل `https://api.mulverse.com`). |
| `MULVERSE_APPLICATION_ID` (أو `MULVERSE_PRODUCT_ID`) | `mulverse.yml` | معرّف تطبيق Orbis في منصة Mulverse. |
| `MULVERSE_LICENSE_KEY_ID` | `staging.yml` (وبناء الإنتاج) | معرّف مفتاح التوقيع العام المضمّن في البناء (مثل `key_ed25519_2026_v1`). |
| `MULVERSE_LICENSE_PUBLIC_KEY_B64` | `staging.yml` (وبناء الإنتاج) | المفتاح العام `Ed25519` بصيغة Base64 للتحقق من التراخيص دون اتصال. |

