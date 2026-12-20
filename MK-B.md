# Arke MK-B — دليل الاستخدام والتوثيق

نسخة شخصية من [Arke](https://github.com/Koimsurai/Arke) (مستكشف ملفات سريع لـ Windows، Rust + GPUI)
مبنية على **0.14.0** (ترخيص AGPL-3.0، استخدام شخصي).
المستودع: `https://github.com/mustafabaker/Arke-MK-B` (خاص) — الفرع `main`.

> القاعدة الدائمة للعمل على هذا المشروع: العقل المدبر (المساعد الرئيسي) يخطّط ويراجع ويدمج ويختبر،
> والنماذج المجانية أو الأقل قدرة تنفّذ الأجزاء الثقيلة المعزولة، ولا تُقبل مخرجات أي نموذج دون مراجعة واختبار.

---

## 1) المزايا المضافة فوق Arke الأصلي

### 1.1 تجربة عربية
- **ترجمة عربية جزئية**: 274 نصاً في القوائم ومساحة العمل (`crates/app/locales/menus.yml` و`workspace.yml`)،
  وباقي النصوص تعود للإنجليزية تلقائياً (fallback).
- **بحث عربي ذكي** (`crates/core/src/arabic.rs`): البحث يتجاهل اختلاف الهمزات (أ/إ/آ/ٱ → ا)،
  والألف المقصورة (ى → ي)، والتاء المربوطة (ة → ه)، والهمزة على واو/ياء (ؤ → و، ئ → ي)،
  ويحذف التشكيل والتطويل من نص البحث. مثال: `احمد` يجد «أحمد»، `مصطفي` يجد «مصطفى».
- الشعار: حروف **MK-B** (صُمّم بالكود: `brand/mk-b-logo.svg` · `mk-b-256.png` · `mk-b.ico`)
  ومستبدل في أيقونة التطبيق. اللون المميز: `#f5a623`.

### 1.2 السرعة والذاكرة (لجهاز 8GB)
- **وضع توفير الذاكرة** (`crates/app/src/media.rs`): كاشات الصور المصغّرة تنخفض للنصف تلقائياً
  على الأجهزة التي ذاكرتها أقل من 12GB.
- **فحص التحديثات مطفأ افتراضياً** (`update_auto: false`) حتى لا يطمس تحديث Arke الرسمي تعديلاتنا.
  تحديث MK-B يدوي من مستودعنا (القسم 5).
- إعدادات النظام المطبقة على الجهاز (خارج المشروع): خطة الطاقة Fast Work، تعطيل SysMain وDiagTrack،
  DNS لإعلانات AdGuard (IPv4+IPv6).

### 1.3 أوامر لوحة الأوامر (`Ctrl+Shift+P`)
| الأمر (عربي) | id | ماذا يفعل |
|---|---|---|
| فتح المجلد في OpenCode | `open_in_opencode` | يشغّل `opencode-cli.exe <المجلد>` في نافذة Windows Terminal |
| حفظ البحث الحالي | `save_search` | يحفظ نص البحث/الفلتر الحالي ونطاقه في `saved_searches.json` |
| مشاركة المجلد على الشبكة المحلية (أو إيقاف المشاركة) | `share_folder` | سيرفر HTTP على المنفذ 53318 لعرض المجلد وتنزيل ملفاته؛ نفس الأمر يوقفه |
| الذكاء: لخّص هذا المجلد | `ai_summarize` | ملخص قصير من أسماء الملفات فقط (بدون محتوى) يظهر كإشعار |
| الذكاء: اقترح وسوماً للمحدد | `ai_suggest_tags` | وسوم مقترحة كإشعار (لا تُطبَّق تلقائياً) |
| الذكاء: اقترح أسماء منظمة للمحدد | `ai_suggest_renames` | اقتراحات إعادة تسمية كإشعار |
| تراجع عن آخر نقل لقاعدة | `undo_rule_move` | يعيد آخر ملف نقلته قاعدة إلى مساره الأصلي ويسجّل التشغيل بحالة `undone` (رسالة نجاح أو سبب الفشل في إشعار) |
| التحقق من التحديثات | `check_updates` | يفتح الإعدادات › حول › التحديثات ويبدأ فحص إصدار جديد من هذا المستودع فورًا (`Ctrl+Alt+U`) |

### 1.4 لوحة الانتقال (`Ctrl+T`)
- **بحوث محفوظة**: تظهر في اللوحة بوسم «بحث محفوظ»؛ اختيارها يعيد كتابة البحث في اللوحة النشطة
  ويفعّل نطاقه (هذا المجلد / الفرعية / الكمبيوتر).
- **وسوم**: اكتب `#اسم` ثم Enter → يوسم العناصر المحددة في اللوحة النشطة (ينشئ الوسم تلقائياً
  بلون من 8 ألوان). اكتب `!#اسم` ثم Enter → يزيل الوسم من المحدد.
- **ملفات موسومة**: تظهر كـ `اسم الملف  #الوسم`؛ اختيارها يفتح مجلد الملف.

### 1.5 مشاركة المجلد (HTTP محلي)
- الأمر `share_folder` يبدأ سيرفر HTTP على `0.0.0.0:53318` يخدم المجلد النشط:
  - `GET /s/<رمز>/` → صفحة HTML عربية RTL بملفات المجلد وأحجامها (الروابط داخلها نسبية `f/<اسم>`).
  - `GET /s/<رمز>/f/<اسم>` → تنزيل الملف (`Content-Disposition`).
  - كل طلب بلا الرمز الصحيح → 403، والرمز 32 حرفًا hex يُولَّد لكل مشاركة ويُكتب في اللوج مع الرابط.
  - محمي من اختراق المسارات (`..`، `\`، `:`، NUL، الأسماء المنتهية بنقطة أو فراغ → 403)،
    و`canonicalize` يمنع أن يشير symlink/junction داخل المجلد إلى خارجه (403).
  - كل اتصال في خيط مستقل بحد أقصى 16 اتصالًا متزامنًا، ويتوقف تلقائيًا بعد 30 دقيقة بلا طلبات.
- الرابط: `http://<IP-جهازك>:53318/s/<رمز>/` (IP من واجهة الشبكة الافتراضية).
- نفس الأمر يوقف المشاركة (المنفذ يُغلق).
- عند التشغيل يُنسخ الرابط تلقائيًا إلى الحافظة ويظهر إشعار داخل النافذة بالرابط؛ وعند الإيقاف يظهر إشعار «أُوقفت المشاركة» (وفشل فتح المنفذ يظهر كخطأ).

### 1.6 القواعد التلقائية (مراقب خلفي)
مراقب (`mkb-rules`) يقرأ `rules.json` كل 12 ثانية وينفّذ القواعد المفعّلة على **الملفات الجديدة**
في مجلدات القواعد (ما هو موجود عند أول رؤية للمجلد لا يُمسّ). لا يعمل في استدعاءات CLI.
- **لا تُنفَّذ أي قاعدة قبل الموافقة الصريحة**: يجب أن يحتوي `rules.json` على `"confirmed": true`؛
  بدونه يتوقف المراقب ولا يلمس الملفات، ويظهر إشعارًا مرة واحدة (ويُسجَّل في اللوج).

مثال `rules.json` (في `%APPDATA%\Arke\mkb\rules.json`):
```json
{
  "confirmed": true,
  "rules": [
    {
      "name": "PDF إلى الفواتير",
      "folder": "%USERPROFILE%\\Downloads",
      "conditions": [{ "Extension": "pdf" }],
      "action": { "MoveTo": "%USERPROFILE%\\Documents\\Invoices" },
      "enabled": true
    },
    {
      "name": "وسم الصور",
      "folder": "%USERPROFILE%\\Downloads",
      "conditions": [{ "Extension": "jpg" }],
      "action": { "Tag": "صور" },
      "enabled": true
    }
  ],
  "runs": []
}
```
- **الشروط** (كلها AND؛ قاعدة بلا شروط لا تطابق): `{"Extension":"pdf"}` · `{"NameContains":"نص"}` · `{"SizeMin":N}` · `{"SizeMax":N}`.
- **الإجراءات**: `{"MoveTo":"مجلد"}` (نقل مع تفادي تصادم الأسماء: `a (2).pdf`) · `{"Tag":"وسم"}` · `"Notify"` (إشعار داخل النافذة + سجل).
- أول قاعدة مطابقة (بترتيب `rules`) لكل ملف. كل تنفيذ يُضاف إلى `runs` في نفس الملف
  (rule, path, action, status: done/skipped/failed/notified/undone, at, target اختياري لمسار النقل).
- **التراجع**: أمر `undo_rule_move` يبحث عن آخر تشغيل `done` له `target` ويعيد الملف إلى `path`،
  ويرفض إن كان المسار الأصلي مشغولًا أو الملف اختفى.
- **أخطاء ملفات البيانات**: أي ملف JSON تالف (وسوم، بحوث محفوظة، قواعد، إعدادات ذكاء) يظهر
  كخطأ في النافذة مرة واحدة لكل رسالة (لا يتكرر مع كل تحميل) ولا يُستبدل الملف.
- الفشل (`failed`) لا يُعلَّم كمُعالج ويُعاد تلقائيًا في الدورة التالية. ملف `rules.json` تالف يظهر
  كخطأ في الواجهة ولا يُستبدل؛ أخطاء التشغيل تظهر أيضًا في اللوج.

### 1.7 الذكاء السحابي (API فقط — لا نموذج محلي)
- الإعداد: `%APPDATA%\Arke\mkb\ai.json`:
```json
{ "enabled": true, "provider": "open-code-go", "base_url": "", "model": "deepseek-v4.1-flash" }
```
  المزودون: `open-code-go` · `open-router` · `open-ai` · `custom` (مع `base_url`). `base_url` الفارغ يعني الافتراضي للمزود.
- المفتاح: `%APPDATA%\Arke\mkb\ai_key.txt`. عند أول قراءة على Windows يُشفَّر الملف بـ DPAPI لحساب المستخدم (بادئة `DPAPI1\0`) ويُكتب مكانه؛ الملف النصي القديم يُرحَّل تلقائيًا.
- الإرسال عبر WinHTTP الموجود في المشروع (`arke_remote::http`)، ويُضاف هيدر `x-opencode-session` تلقائياً لـ OpenCode Go. عنوان المزود يجب أن يكون `https://` (يُسمح بـ `http://` للمحلي فقط).
- الخصوصية: تُرسل **أسماء الملفات فقط** (لا محتوى)، والنتائج تظهر كإشعارات ولا تُطبَّق تلقائياً.
- الردود تُحلَّل بتسامح (JSON داخل ``` أو نص زائد) عبر `crates/mkb/src/ai_prompts.rs`.

### 1.8 Arke كافتراضي
- `open_folders_in_arke=true` + `win_e_opens_arke=true` + `keep_running=true` في `%APPDATA%\Arke\settings.json`،
  والتسجيل في `HKCU\Software\Classes` (المجلدات و Win+E يفتحان Arke).
- تم التحقق عملياً: فتح مجلد عبر Shell يفتح Arke بدون Explorer.

---

### 1.9 اختصارات MK-B الافتراضية (لا تتعارض مع الأصلية)
| الأمر | الاختصار |
|---|---|
| فتح المجلد في OpenCode | `Ctrl+Alt+O` |
| حفظ البحث الحالي | `Ctrl+Alt+S` |
| مشاركة المجلد / إيقافها | `Ctrl+Alt+M` |
| الذكاء: لخّص هذا المجلد | `Ctrl+Alt+L` |
| الذكاء: اقترح وسوماً | `Ctrl+Alt+T` |
| الذكاء: اقترح أسماء منظمة | `Ctrl+Alt+R` |
| التحقق من التحديثات | `Ctrl+Alt+U` |

كلها قابلة للتغيير من الإعدادات › اختصارات لوحة المفاتيح، ولا تصادم أي اختصار من اختصارات Arke الأصلية.

### 1.10 الشق (Split) — سلوك جديد
- على تبويب غير مقسوم، زر/حدث **Split** لم يعد يكرر نفس المجلد في اللوح الثاني:
  تفتح لوحة `Ctrl+T` لاختيار مجلد اللوح الثاني (اختر مجلداً أو اكتب مساراً ثم Enter)؛
  Esc يلغي ويُبقي التبويب كما هو. المجلد الحالي يبقى في اللوح الأول والمختار في الثاني.
- حالياً الشق **لوحان لكل تبويب** (بنية الأصل). الشق إلى 4 ألواح (شبكة 2×2) يتطلب تحويل نموذج
  اللوحين الثابت إلى قائمة ألواح في `workspace/panes.rs` وكل من يعتمد عليه — مرحلة مستقلة قادمة.

## 2) الملفات والبيانات

| المسار | المحتوى |
|---|---|
| `%APPDATA%\Arke\settings.json` | إعدادات Arke (لغة ar، ثيم، لون `#f5a623`، update_auto=false…) |
| `%APPDATA%\Arke\mkb\tags.json` | الوسوم: `{ tags: [{name,color}], assignments: {path: [tags]} }` |
| `%APPDATA%\Arke\mkb\saved_searches.json` | `{ searches: [{name, query, scope}] }` — scope: folder/subfolders/tabs/pc |
| `%APPDATA%\Arke\mkb\rules.json` | القواعد + سجل التشغيل `runs` |
| `%APPDATA%\Arke\mkb\ai.json` · `ai_key.txt` | إعدادات الذكاء والمفتاح |
| `AppData\Local\Programs\Arke\arke.exe` | النسخة المثبتة |

اسم المنتج في موارد exe هو «MK-B» (ProductName/FileDescription) منذ 0.15.5؛ أسماء نوافذ API التكامل (`ArkeWindow`) بقيت كما هي.

أسماء الوسوم والبحث غير حساسة لحالة الأحرف؛ مسارات Windows تُقارن بحالة موحّدة و`/` = `\` وبلا شرطة نهاية.

---

## 3) بنية المشروع (ما أضفناه)

```
crates/mkb/                  مكتبة MK-B المستقلة (منطق صرف + JSON، 93 اختباراً)
  src/store.rs               حفظ JSON آمن (ملف مؤقت ثم إعادة تسمية) + data_dir
  src/tags.rs                TagStore: إنشاء/حذف/إعادة تسمية/إسناد/إزالة/عدّ
  src/saved.rs               SavedSearches: إضافة/إزالة/إعادة تسمية/بحث
  src/rules.rs               RuleStore: قاعدة، شروط، إجراءات، سجل، مطابقة
  src/rules_plan.rs          تخطيط تنفيذ القواعد (destination/plan/tags_for)
  src/share.rs               ثوابت LocalSend 53317/224.0.0.167 + منفذ المشاركة 53318 + رسائل v2.2
  src/share_routes.rs        توجيه HTTP: route/file_url/html_index/content_disposition/percent_decode
  src/ai.rs                  ProviderKind + AiConfig + chat_request/request_headers/extract_*
  src/ai_prompts.rs          رسائل الأوامر الثلاثة + محلّلات JSON
crates/core/src/arabic.rs    تطبيع عربي للبحث
crates/app/src/mkb_actions.rs  أفعال MK-B (OpenCode، مشاركة، AI chat عبر WinHTTP، مراقب القواعد)
crates/app/src/explorer/mkb.rs تشغيل بحث محفوظ + وسوم المحدد + أوامر AI للوحة
crates/app/src/palette.rs    إضافات لوحة Ctrl+T (بحوث محفوظة، وسوم، TaggedPath)
crates/app/src/workspace/palette_overlay.rs  عرض/تنفيذ عناصر MK-B
brand/                       شعار MK-B (svg/png/ico) + نسخة احتياطية للرسمي
Arke-MK-B-Tools/             سكربتات PowerShell للـ Integration API (فتح/بحث/حالة)
tools/make-tree.ps1 + GIT_TREE.md  شجرة المشروع
PLAN_MK-B_v0.15.md           خطة التطوير
```

---

## 4) الاختبارات
- `cargo test -p arke-mkb` → **93 اختباراً** (tags, saved, rules, share, ai, store, rules_plan, share_routes, ai_prompts).
- تحقق يدوي موثّق: أوامر API الجديدة تظهر في `arke.exe --api -` ← `commands`،
  سيرفر المشاركة 200/تنزيل/403/إيقاف، افتراضي ويندوز، البحث العربي.

---

## 5) البناء والتحديث
```powershell
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_BUILD_JOBS="2"
Set-Location "$env:USERPROFILE\Documents\Default Project\Arke-src"
cargo test -p arke-mkb
cargo build --release                     # ~14 دقيقة
# ثم: إغلاق كل عمليات arke (بما فيها نسخة الخلفية) ونسخ target\release\arke.exe إلى:
#     $env:LOCALAPPDATA\Programs\Arke\arke.exe
```
- **مزامنة مع الأصل**: الأصل قد يعمل force push، فاستخدم `git fetch origin main --depth 1 && git reset --hard origin/main`
  ثم أعد تطبيق تعديلاتنا (أو `git pull` إن توافق التاريخ)، واحذف `.github/workflows` مجدداً قبل الدفع
  (وإلا تعود إشعارات run failed)، ثم `git push mkb main`.
- **مهم**: عند تغيير نسخة الأصل، التعديلات التي يجب إعادة تطبيقها: `settings.rs` (update_auto=false)،
  `arabic.rs` + أسطر البحث، `media.rs` (budget)، `crates/lang` (ar)، ملفات locales، `arke.ico`، `mkb_actions.rs`،
  `explorer/mkb.rs`، `palette.rs`/`palette_overlay.rs`، `commands.rs`/`workspace*.rs`/`render.rs` (الأوامر)،
  `crates/mkb` كاملة.

## 6) ما لم يُنفَّذ بعد
- صفحة وسوم في الشريط الجانبي + فلترة `tag:` داخل البحث.
- البحث الموحّد عبر كل التبويبات المفتوحة.
- استقبال LocalSend (أُرسل فقط عند الحاجة لاحقاً)، إشعارات سطح مكتب لقواعد Notify (حالياً تُسجَّل).
- توقيع الكود، تحديث تلقائي من مستودعنا.
