# سجل تغييرات MK-B

## 0.17.0 — 2026-12-20

### التحديث من داخل البرنامج + اختصار مساعدة
- مفتاح minisign خاص بـ MK-B: العام مدمج في `crates/app/src/update_sig.rs`، والخاص محفوظ في GitHub Secret `MINISIGN_SECRET_KEY`.
- `mkb-release` يوقّع `arke-<version>.exe` عبر `cargo xtask sign-release` (يتحقق من تطابق المفتاح مع المدمج) ويرفع `arke-<version>.exe.minisig` مع الإصدار؛ ملاحظات الإصدار تُؤخذ تلقائيًا من هذا الملف.
- أمر جديد في لوحة الأوامر: «التحقق من التحديثات» (`check_updates`) باختصار افتراضي `Ctrl+Alt+U`: يفتح Settings › About › Updates ويبدأ الفحص فورًا، ثم زر التثبيت يستبدل arke.exe بلا إعادة تثبيت.
- الانتقال من أي إصدار أقدم من 0.17.0 (0.15.1…0.16.1) إلى 0.17.0 يحتاج استبدال `arke.exe` يدويًا مرة واحدة؛ من 0.17.0 فصاعدًا التحديث من داخل البرنامج.
- NOTICE وREADME: حقوق التعديلات © 2026 mustafabaker إلى جانب حقوق الأصل © 2026 Koimsurai.
- إصلاح: إزالة كتابة notes.md اليدوية القديمة من workflow الإصدار واستبدالها بقسم الإصدار من MK-B-CHANGELOG.md.

## 0.16.1 — 2026-12-20

### Linux: خطوة ثانية (تشغيل فعلي)
- بناء Linux الفعلي (`ARKE_UNPORTED=1 cargo build --release --target x86_64-unknown-linux-gnu -p arke-app --bin arke`) نجح: ELF 64-bit بحجم 73.6MB، `--version` يعيد `arke 0.16.0 (1605a772)`، وتشغيله على CachyOS بقي حيًا 12 ثانية بلا انهيار (تحذير Mesa/Intel Vulkan فقط) [FACT].
- `total_physical_memory` على Linux تقرأ `MemTotal` من `/proc/meminfo` لتفعيل وضع توفير الذاكرة تلقائيًا (<12GB).
- «فتح المجلد في OpenCode» على Linux: يبحث عن `opencode-cli`/`opencode` في PATH ويفتحه في `$TERMINAL`/`x-terminal-emulator`/konsole/… أو detached.
- إصدار 0.16.1 يُبنى رسميًا على Actions عند تغيير `mkb-version.txt` فقط؛ تعديلات الكود تمر عبر CI (`mkb-release` لم يعد يعمل على كل دفعة كود).

## 0.16.0 — 2026-12-20

### النشر العام و CI
- المستودع صار عامًا (رخصة AGPL-3.0 متوافقة)، ونُظّفت المسارات الشخصية من الوثائق الحية.
- `.github/workflows/ci.yml`: وظيفة Linux ووظيفة Windows تشغّلان `cargo test -p arke-mkb` و`cargo test -p arke-core arabic` و`cargo check --release -p arke-app --bin arke` على Windows.
- اختبارات `rules_plan` صارت محايدة لنظام التشغيل (109 اختبارًا تمر على Linux وWindows)، وأُصلح اختبار `arabic.rs` الذي كان يقارن `أحمد.txt` بـ `احمد`.

### P2 — أول خطوة Linux: HTTP مشترك للذكاء
- `arke_platform::windows::http::post_text` (WinHTTP، بلا redirects) و`arke_platform::linux::http::post_text` (ureq؛ https إلا loopback) مع اختبارات `post_url`/`is_loopback_http`.
- واجهة `platform::http::post_text` في التطبيق + تنفيذ Linux + stub لغير المدعوم.
- `mkb_actions::http_post_json` لم يعد يستورد `arke_remote::http` (Windows فقط).
- الإصدار 0.16.0 بُني بواسطة GitHub Actions الرسمي (fxc) ونُشر تلقائيًا.

## 0.15.5 — 2026-12-19

### هوية ونظافة بناء
- موارد النسخة في exe صارت MK-B: ProductName = MK-B، FileDescription = MK-B Explorer، CompanyName = MK-B (مع بقاء InternalName/OriginalFilename = arke/arke.exe).
- سكربت بناء `scripts/build-windows.sh`: يضبط `RUSTFLAGS` بـ `--remap-path-prefix` للجذر والمستودع وrustup، ويستخدم `crate/bin`ersion الصحيح و`cargo xwin` على غير Windows؛ الـ exe الناتج لا يحمل مسارات مجلد المستخدم.
- حل مسار التنزيل انتقل إلى دالة نقية `arke_mkb::share_routes::resolve_download` مع اختبارات (ملف داخل، مفقود، مجلد، رابط رمزي يخرج → Forbidden، رابط داخلي مسموح) ويستدعيها السيرفر.
- ملاحظة: أسماء نوافذ النظام (`ArkeWindow` …) بقيت كما هي لأنها جزء من API التكامل الموثق (`docs/integration.md`)؛ تغييرها يحتاج خطة توافق منفصلة.

## 0.15.4 — 2026-12-19

### التراجع وأخطاء البيانات
- أمر جديد في لوحة الأوامر: «تراجع عن آخر نقل لقاعدة» (`undo_rule_move`): يعيد آخر ملف نقلته قاعدة إلى مساره الأصلي، يرفض إن كان المسار مشغولًا أو الملف مفقودًا، ويسجّل التشغيل `undone`.
- سجل التشغيل `runs` صار يحمل `target` اختياريًا لعمليات النقل (السجلات القديمة تُقرأ بلا target).
- وحدة `rules_undo` مع 5 اختبارات (تراجع بسيط، تراجع متسلسل، رفض المسار المشغول/الملف المفقود، تجاهل غير النقل والقديم، قراءة السجلات القديمة).
- أخطاء قراءة أي ملف بيانات (tags/saved_searches/rules/ai) تُبلَّغ عبر `set_load_reporter` وتظهر إشعارًا في النافذة مرة واحدة لكل رسالة بدل الصمت.

## 0.15.3 — 2026-12-19

### الوضوح والموافقة
- المشاركة: الرابط يُنسخ تلقائيًا إلى الحافظة ويظهر إشعار بالرابط عند التشغيل، وإشعار عند الإيقاف، وخطأ ظاهر إذا كان المنفذ مشغولًا.
- القواعد: لا يُنفَّذ شيء قبل `"confirmed": true` في `rules.json`، مع إشعار تذكيري مرة واحدة وإعادة التذكير إذا أُزيل التأكيد.
- إجراء `Notify` صار إشعارًا داخل النافذة (عبر قائمة إجراءات الواجهة) وليس سطر لوج فقط.
- `rules.json` التالف يظهر كخطأ في النافذة ولا يُستبدل؛ والمراقب يعيد استخدام النسخة المحمّلة بدل إعادة القراءة والكتابة فوقها.
- توضيح في `MK-B.md` و`README.md` و`SECURITY.md`.

## 0.15.2 — 2026-12-19

### الأمان
- المشاركة المحلية: رابط سرّي `/s/<رمز>/` (32 حرفًا hex لكل مشاركة)؛ كل طلب بلا الرمز 403. إيقاف تلقائي بعد 30 دقيقة بلا طلبات. خيط لكل اتصال بحد 16. رفض symlink/junction التي تخرج من المجلد عبر `canonicalize`. منع الأسماء المنتهية بنقطة أو فراغ (قاعدة تطبيع Windows).
- الذكاء: مفتاح `ai_key.txt` يُشفَّر تلقائيًا بـ Windows DPAPI لأول قراءة ويُستبدل مكانه. رفض عناوين المزوّد غير المشفرة (`http://` مسموح للمحلي فقط).
- القواعد: التشغيل الفاشل لا يُعلَّم كمُعالج ويُعاد تلقائيًا في الدورة التالية.
- المخازن: ملف مؤقت فريد لكل عملية حفظ، نسخة `.bak` للملف السابق قبل كل استبدال، قفل كتابة داخل العملية (`with_write_lock`) لمسارات القراءة-التعديل-الكتابة، ودالة `load_json_checked` تُبلّغ عن تلف JSON بدل الافتراضي الصامت.

### الاختبارات
- اختبارات جديدة: التوكن والمسارات والأسماء المنتهية بنقطة/فراغ في `share_routes`، `share_url` و`new_token`، قيود عناوين AI، تزامن الحفظ والنسخة الاحتياطية والتحقق من التلف في `store`.

## 0.15.1 — 2026-12-19
- أول إصدار من مستودعنا: README وSECURITY وNOTICE جديدة، `release.toml` و`SOURCE_URL` لمستودعنا، حذف FUNDING، ورفع `arke.exe` على GitHub Releases.
