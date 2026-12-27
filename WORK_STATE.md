# Arke MK-B — حالة العمل (نسخة شخصية)

## الهدف
نسخة شخصية من Arke (مستكشف ملفات لـ Windows، Rust + GPUI) باسم **Arke MK-B** وشعاره الحروف MK-B.
المصدر الأصلي: https://github.com/Koimsurai/Arke (AGPL-3.0، استخدام خاص بدون نشر إلزامي).
مستودعنا: https://github.com/mustafabaker/Arke-MK-B (خاص/private).

## التعديلات المطبّقة (فوق Arke 0.14.0)
1. `crates/core/src/arabic.rs` — تطبيع عربي للبحث: أ/إ/آ/ٱ→ا، ى→ي، ة→ه، ؤ→و، ئ→ي، وإزالة التشكيل والتطويل من الاستعلام.
   مربوط في `search.rs` (المصدر والاستعلام، exact_first) و`name_words.rs` (التظليل).
2. ترجمة عربية جزئية (274 نصاً): 125 في `menus.yml` و149 في `workspace.yml`، واللغة `ar` مسجّلة في `crates/lang/src/lib.rs`.
3. `crates/app/src/settings.rs` — `update_auto` افتراضياً `false` (للحفاظ على الفورك من التحديث الرسمي الذي يطمس تعديلاتنا).
4. `crates/app/src/media.rs` — كاشات أصغر تلقائياً على أجهزة أقل من 12GB RAM (وضع توفير الذاكرة)، مع ميزة `Win32_System_SystemInformation`.
5. الشعار MK-B: `brand/mk-b-logo.svg`، `mk-b-256.png`، `mk-b.ico` — والأيقونة مستبدلة في `crates/app/assets/brand/arke.ico`.
6. سكربتات ربط جاهزة في `%USERPROFILE%\Documents\Default Project\Arke-MK-B-Tools`:
   `open-in-arke.ps1`، `arke-search.ps1`، `arke-state.ps1` (عبر Integration API بدون بناء).

## التثبيت الحالي
- المثبّت: `%USERPROFILE%\AppData\Local\Programs\Arke\arke.exe` = بناءنا (0.14.0 + التعديلات).
- خدمة الفهرسة: `ArkeIndex` تشغّل `C:\Program Files\Arke\arke-indexd.exe` (نسخة 0.14.0 الرسمية، لم تتغير).
- الإعدادات: `%APPDATA%\Arke\settings.json` → theme=dark، accent=#f5a623، language=ar، update_auto=false.
- احتياطي النسخة الرسمية السابقة: `brand\arke-official-0.14.0-backup.exe`.
- حُذفت النسخة القديمة المحمولة 0.11.2 من `Default Project\Arke`.

## كيف نحدّث ونبني لاحقاً
```powershell
$env:PATH="%USERPROFILE%\.cargo\bin;$env:PATH"
$env:CARGO_BUILD_JOBS="2"
Set-Location '%USERPROFILE%\Documents\Default Project\Arke-src'
# مزامنة مع الأصل (قد يعمل force push):
git stash push -m "local" crates/app/src/settings.rs
git fetch origin main --depth 1
git reset --hard origin/main
git stash pop
cargo build --release
# بعد نجاح البناء: استبدل arke.exe المثبت، ثم
git add -A crates brand WORK_STATE.md
git commit -m "..."
git push mkb main
```
- Rust: `%USERPROFILE%\.cargo\bin` (rustup 1.29.4، الأداة حسب `rust-toolchain.toml`). المسار غير مضاف لـ PATH افتراضياً.
- أغلق Arke قبل البناء (يقفل `target\release\arke.exe`).
- البناء الكامل: 25–80 دقيقة على هذا الجهاز؛ البناء الجزئي (crate التطبيق فقط): ~14 دقيقة.

## الخطوات الجاية المحتملة
- ترجمة عربية كاملة (بقيت ~1736 نصاً من 2010).
- RTL كامل للواجهة (شغل واسع في GPUI).
- إضافة ملفات .reg لقائمة "فتح في Arke" في قائمة سياق المجلدات (تحتاج صلاحيات مدير).

## تقدم الخطة (v0.15)
- 2026-12-19: أُنشئت وحدة `crates/mkb` (arke-mkb) كاملة:
  - `tags.rs` (وسوم + تخزين tags.json) — كتبها نموذج DeepSeek V4.1 Flash Free، راجعها العقل المدبر.
  - `saved.rs` (بحوث محفوظة saved_searches.json) — نفس النموذج.
  - `rules.rs` (قواعد أتمتة rules.json) و`share.rs` (LocalSend v2.2 + روابط المشاركة) — نموذج Muse Ember 1.1 Free.
  - `ai.rs` (إعدادات وطلبات الذكاء السحابي OpenAI-compatible + هيدر x-opencode-session) — نموذج Hy4 Flash Free.
  - `store.rs` (حفظ JSON آمن) — العقل المدبر.
  - 47 اختبار وحدة تمر (`cargo test -p arke-mkb`). الـ commit: `2f4b5f5e`.
- الخطوة التالية: ربط `arke-mkb` بالتطبيق (settings + command palette + أمر فتح المجلد في OpenCode).
- الخطة الكاملة: `PLAN_MK-B_v0.15.md` (بدون الهيكس).

## ملاحظات مهمة (تحديث)
- حُذف مجلد `.github/workflows` من مستودعنا لمنع تشغيلات GitHub Actions الفاشلة (إشعارات "run failed") لأنه لا توجد أسرار المشروع الأصلي لدينا. عند مزامنة قادمة مع الأصل يجب حذف المجلد مجدداً قبل الدفع.
- GIT_TREE.md و tools/make-tree.ps1: شجرة المشروع (التاريخ + الملفات المتتبعة).

## تحديث 2026-12-19
- النسخة المثبتة الجديدة: arke.exe 56.6MB بتاريخ 2026-12-19 11:37 (بناء 0.15: ربط arke-mkb + أمر "فتح المجلد في OpenCode").
- تم التحقق أن Arke هو افتراضي ويندوز لمجلدات: فتح مجلد عبر Shell فتحه Arke (Default Project - Arke) بلا Explorer.
- الإعدادات: keep_running/open_folders_in_arke/win_e_opens_arke كلها true.
- حُذف .github/workflows من المستودع لمنع إشعارات run failed (الأصل فيه 14 workflow تحتاج أسرار المشروع الأصلي).
- GIT_TREE.md + tools/make-tree.ps1.
- آخر commit مدفوع: 46f8dde7.

## تحديث 2026-12-19 (مساءً) — البحث المحفوظ في الواجهة
- أضيف أمر "حفظ البحث الحالي" (id: save_search) + عرض البحوث المحفوظة في لوحة Ctrl+T (Target::SavedSearch/Source::SavedSearch في palette.rs).
- ملف جديد: `crates/app/src/explorer/mkb.rs` (run_saved_search, current_search_query, current_search_scope).
- `mkb_actions.rs` فيه الآن open_in_opencode وsave_search.
- تحقق عبر API: `arke.exe --api -` مع الأمر commands يُظهر open_in_opencode وsave_search.
- البناء المثبت: 2026-12-19 11:57 (56.7 MB). commit: c6de0681.

## تحديث 2026-12-19 (الوسوم)
- في لوحة Ctrl+T: `#اسم` يوسم العناصر المحددة (ينشئ الوسم تلقائياً بلون من 8)، و`!#اسم` يزيل الوسم.
- التنفيذ: Target::TagSelection/UntagSelection + Source::Tag في palette.rs؛ assign_tag_to_selection/unassign_tag_from_selection في explorer/mkb.rs (تستخدم menu_targets)؛ المعالجة في palette_overlay.rs.
- البناء المثبت: 2026-12-19 12:16 (56.7 MB). commit: f242346b.
- المتبقي من المرحلة 1: البحث الموحّد عبر التبويبات المفتوحة + عرض الوسوم في الشريط الجانبي/فلترة tag:.

## تحديث 2026-12-19 (الدفعة الكاملة — طبقة المحرك)
- أُضيفت 3 وحدات جديدة إلى crates/mkb (كتبتها نماذج مجانية وراجعها العقل المدبر):
  - rules_plan.rs (13 اختبار): تخطيط تنفيذ القواعد (destination/plan/tags_for).
  - share_routes.rs (17 اختبار): توجيه HTTP للمشاركة (route/file_url/html_index/content_disposition/percent_decode).
  - ai_prompts.rs (16 اختبار): رسائل ومحلّلات الذكاء السحابي (summarize/suggest_tags/suggest_renames/parse_*).
- إجمالي اختبارات arke-mkb: 93 ناجحة.
- المتبقي: ربط هذه الوحدات الثلاث بواجهة التطبيق (سيرفر مشاركة فعلي، مراقب قواعد، أوامر AI عبر HTTP) + صفحة الوسوم و tag: في البحث + البحث الموحد.

## تحديث 2026-12-19 (13:22) — المشاركة + مراقب القواعد
- المثبت: build 13:22 (56.9 MB). commit: d220de30.
- أمر جديد في لوحة الأوامر: share_folder ("مشاركة المجلد على الشبكة المحلية").
  - سيرفر HTTP على 53318 يعرض html_index عربي RTL وينزّل الملفات (Content-Disposition).
  - تم التحقق عملياً: GET / -> 200 صفحة عربية؛ تنزيل open-in-arke.ps1 -> 200؛ /f/..%2F..%2FWindows%2Fwin.ini -> 403؛ نفس الأمر يوقف المشاركة (المنفذ يُغلق).
  - API: `arke.exe --api -` مع {"v":1,"cmd":"run","id":"share_folder"} يعمل.
- مراقب القواعد (mkb-rules thread): كل 12 ثانية يقرأ rules.json، أول رؤية للمجلد تعتبر الملفات الموجودة معالجة، ثم ينفّذ MoveTo/Tag/Notify على الملفات الجديدة ويضيف RuleRun في rules.json.
- صيغة rules.json (serde externally tagged):
  {"rules":[{"name":"..","folder":"C:\\\\..","conditions":[{"Extension":"pdf"}],"action":{"MoveTo":"C:\\\\.."},"enabled":true}],"runs":[]}
  الشروط: {"Extension":"pdf"} | {"NameContains":"text"} | {"SizeMin":N} | {"SizeMax":N}؛ الإجراءات: {"MoveTo":"folder"} | {"Tag":"tag"} | "Notify".
- المتبقي: أوامر الذكاء الثلاثة (WinHTTP)، صفحة الوسوم + tag: في البحث، البحث الموحد عبر التبويبات.

## تحديث 2026-12-19 (13:40) — أوامر الذكاء السحابي
- المثبت: build 13:40 (57 MB). commit: 7991e438.
- أوامر جديدة (لوحة الأوامر): ai_summarize ("الذكاء: لخّص هذا المجلد")، ai_suggest_tags ("اقترح وسوماً للمحدد")، ai_suggest_renames ("اقترح أسماء منظمة للمحدد").
- التنفيذ: explorer/mkb.rs (ai_summarize_folder/ai_suggest_tags/ai_suggest_renames: thread + AppEvent::Notice)، mkb_actions.rs (ai_chat + http_post_json عبر arke_remote::http Session/WinHTTP، يقرأ ai.json + ai_key.txt من مجلد mkb).
- إعداد الذكاء: %APPDATA%\Arke\mkb\ai.json: {"enabled":true,"provider":"open-code-go","base_url":"","model":"..."} + %APPDATA%\Arke\mkb\ai_key.txt للمفتاح.
- المتبقي: صفحة الوسوم في الشريط الجانبي + tag: في البحث + البحث الموحد عبر التبويبات المفتوحة.

## تحديث 2026-12-19 (التوثيق + الوصول السريع للموسوم)
- MK-B.md: دليل كامل (المزايا، الملفات، البنية، الاختبارات، البناء).
- palette_overlay: الملفات الموسومة تظهر في Ctrl+T بصيغة "name  #tag" واختيارها يفتح مجلدها.

## تحديث 2026-12-19 (بناء التوثيق + الوصول السريع للموسوم)
- المثبت: build 13:56 57 MB. commit: f4c04bab. MK-B.md موثّق. بانٍ: نجح.

## تحديث 2026-12-19 (الاختصارات + سلوك Split)
- المثبت: build 14:xx (57 MB). commit: be6a2dc7.
- اختصارات افتراضية جديدة لأوامر MK-B (WORKSPACE): open_in_opencode=ctrl-alt-o، save_search=ctrl-alt-s، share_folder=ctrl-alt-m، ai_summarize=ctrl-alt-l، ai_suggest_tags=ctrl-alt-t، ai_suggest_renames=ctrl-alt-r (أضيفت في commands.rs + workspace.rs bind_keys؛ لا تعارض).
- Split لتبويب غير مقسوم: لم يعد يكرر المجلد؛ يفتح لوحة Ctrl+T لاختيار مجلد اللوح الثاني (Workspace.split_from + palette_overlay::pick_folder_for_split + events.rs ToggleSplit). Esc يلغي.
- متبقٍ: شق 4 ألواح (شبكة 2×2) — يحتاج تحويل نموذج اللوحين إلى قائمة ألواح (مرحلة مستقلة).


## تحديث 2026-12-19 (إصدار 0.15.2)
- أمان: مشاركة بتوكن سري 32 حرفًا + 403 بلا توكن + إيقاف تلقائي 30 دقيقة + خيط لكل اتصال (حد 16) + canonicalize ضد symlink + منع الأسماء المنتهية بنقطة/فراغ.
- الذكاء: مفتاح ai_key.txt يُشفَّر بـ DPAPI عند أول قراءة + رفض http لغير المحلي.
- القواعد: الفشل يُعاد في الدورة التالية؛ المخازن: tmp فريد + .bak + with_write_lock + load_json_checked.
- 86 اختبارًا يمر في arke-mkb على Linux باستثناء 9 اختبارات rules_plan تعتمد فواصل مسارات Windows.

## تحديث 2026-12-19 (إصدار 0.15.3 — وضوح وإشعارات)
- المشاركة تنسخ الرابط للحافظة وتعرض إشعارًا بالرابط/الإيقاف/الخطأ.
- القواعد تتطلب "confirmed": true؛ إشعار مرة واحدة عند عدم التأكيد؛ Notify إشعار داخل النافذة عبر Action::Notice وقائمة UI في api_host.
- rules.json التالف يُبلَّغ عنه في النافذة ولا يُستبدل؛ المراقب يستعمل نفس النسخة المحمّلة.
- اختبارات arke-mkb: 87 يمر (غير rules_plan::tests) + plan_does_nothing_until_confirmed يمر.

## تحديث 2026-12-19 (إصدار 0.15.4 — تراجع وأخطاء بيانات)
- أمر undo_rule_move في لوحة الأوامر عبر workspace/commands/render/locales؛ rule_undo.last_move_index/undo_last_move مع 5 اختبارات (93 اختبارًا تمر في mkb بدون rules_plan).
- RuleRun.target اختياري + تسجيله من watch_rules.
- store: LOAD_REPORTER عبر set_load_reporter؛ init() يسجّل report_store_problem الذي يظهر إشعار خطأ مرة واحدة لكل رسالة.

## تحديث 2026-12-19 (إصدار 0.15.5 — هوية ونظافة بناء)
- arke.rc: ProductName/FileDescription/CompanyName = MK-B / MK-B Explorer / MK-B.
- scripts/build-windows.sh مع RUSTFLAGS + --remap-path-prefix (root/cargo registry/rustup) و static CRT.
- share_routes::resolve_download + اختباران جديدان (إجمالي 95 اختبارًا يمر بدون rules_plan) ومربوط بالسيرفر.

## تحديث 2026-12-20 (0.16.0 — عام + CI + أول HTTP مشترك)
- المستودع عام؛ CI.yml (mkb-linux + mkb-windows) أخضر على 15dbac49؛ mkb-release يعمل على Actions.
- post_text في arke_platform windows/linux + منصة التطبيق + mkb_actions يستعملها؛ اختبارات arke-platform http 7 تمر.
- 109 اختبارًا لـ arke-mkb تمر على Linux بعد تحييد مسارات rules_plan؛ اختبار arabic أُصلح.

## تحديث 2026-12-20 (0.16.1 — Linux يعمل فعليًا)
- Linux build release نجح (ELF 73.6MB)؛ --version = arke 0.16.0 (1605a772)؛ تشغيل 12s بلا انهيار مع XDG معزول.
- media.rs total_physical_memory Linux من /proc/meminfo؛ mkb_actions launch_opencode/open_opencode_cli نسخة Linux.
- mkb-release.yml: push فقط على mkb-version.txt + workflow_dispatch؛ إصدار 0.16.1 سينشر عبر Actions.
- v0.16.0 منشور رسميًا (digest 4002e9d4…، 59,890,176 بايت).

## تحديث 2026-12-20 (0.17.0 — تحديث ذاتي موقّع + اختصار Ctrl+Alt+U)
- مفتاح minisign جديد: pub RWSggI8P3iMyEngPTMk8vTnjv4bV+dwtdycgs7RHtPYhXZnT8yZ0oj+4 في update_sig.rs؛ السر MINISIGN_SECRET_KEY أُضيف عبر API (201).
- xtask sign-release + خطوة توقيع في mkb-release + رفع .minisig؛ notes تُستخرج من CHANGELOG.
- أمر check_updates واختصار Ctrl+Alt+U وفتح تبويب About/Updates؛ حقوق التعديلات في NOTICE/README.

## تحديث 2026-12-20 (0.18.0 — زر نسخ الرابط + Ctrl+Alt+C + MK-B في الواجهة)
- إشعار المشاركة بزر NoticeAction ينسخ الرابط + copy_text يعيد المحاولة ويتحقق بالقراءة؛ copy_share_link/Ctrl+Alt+C.
- استبدال Arke بـ MK-B في 1375 نصًا بملفات اللغات (عدا 15 سطر NixOS لمستودع Koimsurai) + عنوان النافذة/التبويب/صفحة المشاركة.
- cargo xwin check Finished 1m06s؛ Linux check Finished 31.7s.

## تحديث 2026-12-21 (0.19.0 — واجهة مفتاح الذكاء + نسخ الأسماء)
- arke-mkb::names (6 اختبارات، المجموع 115)؛ Explorer::copy_file_names/copy_file_table في explorer/mkb.rs بترتيب view()/المحدد.
- أوامر copy_file_names (Ctrl+Alt+N) و_no_ext وcopy_file_table (Ctrl+Alt+V) في workspace/commands/render/locales + قائمة سياق (MenuCommand::CopyNames/CopyNameTable).
- SettingsPanel: حقول ai/ai_model_input/ai_base_input/ai_key_input/ai_note + بطاقة mkb-ai في About (registry order 60) + handlers في about.rs؛ mkb_actions: set_ai_key/clear_ai_key/ai_key_is_set/ai_ping.
- حروف الوصول: ar صارت AfterText في crates/lang؛ access.open_explorer_linux es=H وvi import=Ậ وvi reveal_linux=Ễ وvi open_explorer_linux=Ở؛ اختبارات menu::access 18/18 وmenu:: 49/49 تمر.

## قاعدة الإصدارات (2026-12-21)
- لا تُحذف الإصدارات المنشورة أبدًا؛ كل إصدار جديد يُضاف فوق السابق وتبقى السلسلة كاملة في Releases، لأن التحديث داخل البرنامج يقرأ أحدث إصدار من نفس المستودع، والقديم مرجع وتراجع عند الحاجة.
- استُعيدت كل الإصدارات 0.15.1..0.18.0 بأصولها وبصماتها الأصلية في 2026-12-21 بعد حذفها خطأً في 2026-12-20.
- 0.19.1: إصلاح عرض حقول بطاقة MK-B AI (row_control مزدوج كان يقتل flex_1) + %{url} بدل {url}.
- قاعدة: لا حذف لأي إصدار منشور؛ الكل يبقى متتابعًا في Releases.
- 0.20.0: ai.rs normalize base (strip /models|/chat/completions) + needs_session_header_for + parse_model_ids؛ mkb_actions fetch_ai_models + ai_test_detailed (خطوات مسماة)؛ api Action::AiModels + post_ai_models؛ بطاقة about: persist قبل الاختبار/الجلب + قائمة نماذج + صف ملفات JSON.
- 0.21.0: effective_base_url يطوي اللواحق بتكرار؛ لوحة ai_chat (Workspace fields + ai_chat.rs + Action::AiChatReply + Explorer::ai_chat_context/header + chat_messages).
- 0.22.0: مهلة دردشة 300s (open_with_recv + Options.recv) + retry/timeout عربي؛ ai_chat_parts + base64؛ prepare_chat_parts (صور/نص/PDF/Office)؛ خطط AiAction + parse/strip؛ تنفيذ execute_ai_action محصور بالمجلد؛ لوحة ai_chat بالنجمة والمرفقات والخطط.
- 0.23.0: تكامل DocNano اختياري: mkb_docnano.rs (اكتشاف PATH/venv، تثبيت uv+venv+commit مثبت داخل data_dir/tools، تحليل بعملية خارجية بمهلة وملفات إخراج)، أزرار لوحة المحادثة، DocNanoReply، توثيق.
- 0.23.1: فصل صفوف أزرار لوحة المحادثة (DocNano/مرفقات/جاهزة) مع flex_wrap حتى لا تُقطع الأزرار.
- 0.23.2: زر DocNano في شريط أدوات المستكشف (Icon::PageLine) + أمر docnano_analyze وCtrl+Alt+D عبر ExplorerEvent::DocNanoAnalyze؛ تثبيت بضغطة واحدة دون خطوة تأكيد.
- 0.23.3: valid_rel_path يرفض /abs و\abs على كل الأنظمة (كان /abs يمر على Windows فقط) + اختبار؛ دمج ملاحظات 0.23.2.
- 0.24.0: لوحة DocNano مستقلة (docnano_panel.rs) + نسخ لكل بطاقة/رسالة؛ Office والنصوص محليًا عبر extract_document_text بلا LibreOffice؛ تنسيق أفصل لمحادثة الذكاء.
- 0.24.1: PYTHONIOENCODING=utf-8 وPYTHONUTF8=1 لعملية docnano على ويندوز (charmap can't encode).
- 0.24.2: docnano --summary + تحويل tables إلى Markdown في mkb_docnano (summary_text/table_cell).
- 0.25.0: تحديد نص بالسحب في لوحة DocNano عبر TextSelect (أُعيد تصديره من explorer) + زر نسخ المحدد؛ النقر المزدوج/الثلاثي وShift.
- 0.26.0: بحث في لوحة DocNano (TextInput + docnano_query) مع تظليل المطابقات (signal_wash) وعدّاد نتائج عبر match_ranges.
- 0.27.0: التنقل بين نتائج البحث في لوحة DocNano: Enter=التالي، السابق/التالي، التطابق الحالي بلون أقوى، وتمرير البطاقة عبر canvas bounds + ScrollHandle.set_offset.
- 0.28.0: تظليل البحث أحمر (match_color) مع الأقوى للحالي؛ أول Enter → أول تطابق؛ زر مسح النتائج في لوحة DocNano.
- 0.28.1: التمرير إلى موضع التطابق داخل النص (TextSelect::spot_position + layout.position_for_index) بدل أعلى البطاقة.
- 0.28.2: SHA-256 للـ docnano zip وuv 0.14.0؛ مسح تلقائي لنتائج التحليل؛ تصغير الصور الكبيرة؛ توحيد البحث/التحديد بين المحادثة ولوحة التحليل عبر text_search.rs؛ clippy --lib في CI.
- 0.29.0: crates/localsend (Native LocalSend v2 TLS+PIN+send/receive+loopback test), crates/mkb/src/notes.rs, docnano_text::valid_page_range, crates/mkb/src/speed.rs + Ctrl+Alt+I, أزرار ولوحات جديدة.
- 0.29.1: LocalSend ephemeral port (0) + حقل IP في لوحة LocalSend (إصلاح os error 10048).
- 0.29.2: LocalSend multicast 224.0.0.167 + per-interface sockets + client cert (إصلاح «لا أجهزة»).
- 0.30.0: ترجمة كاملة (mkb_actions.rs + explorer/mkb.rs + workspace.rs + context_bar.rs + settings_panel/about.rs)، LocalSend مصلح، ملاحظات، صفحات DocNano، اختبار سرعة.
