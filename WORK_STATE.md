# Arke — حالة العمل الشخصي (Fork محلي)

## الهدف
نسخة شخصية من Arke (مستكشف ملفات سريع لـ Windows، Rust + GPUI) معدّلة لطلبات المستخدم فقط.
المشروع الأصلي: https://github.com/Koimsurai/Arke — ترخيص AGPL-3.0 (استخدام خاص = بدون نشر إلزامي).

## الحالة الحالية (2026-12-18)

- الفورك محدّث على **Arke 0.14.0** (commit `9b32d3f chore(release): 0.14.0 (#2050)`).
- المصدر في: `C:\Users\TURKI\Documents\Default Project\Arke-src`
- النسخة المبنية تعمل: `Arke-src\target\release\arke.exe` (56.7 MB، 2026-12-18 13:20).
  - تحقق: `Version: 0.14.0`, نافذة `Home - Arke` تفتح طبيعياً.
- البناء الأخير: `cargo build --release` → `BUILD_EXIT=0` في 77m56s (سجل: `build-0.14.log`).
- النسخة الرسمية المثبّتة: Arke 0.14.0 في `C:\Users\TURKI\AppData\Local\Programs\Arke\`
  (خدمة `ArkeIndex` تشغل `C:\Program Files\Arke\arke-indexd.exe`).

## التعديلات المحلية على الكود

1. `crates/app/src/settings.rs` (داخل `impl Default for Settings`):
   `update_auto: true` → `false` مع تعليق:
   `// Personal build: never contact GitHub for update checks unless asked.`
   السبب: لو الفورك حدّث نفسه، التحديث الرسمي الموقّع سيطمس تعديلاتنا.

ملاحظة: الإعدادات مشتركة بين النسخ في `C:\Users\TURKI\AppData\Roaming\Arke\settings.json`
(حالياً `"update_auto": true` للنسخة الرسمية، و`"update_channel_choice": "stable"`).
أي تعديل جديد على الافتراضيات لازم يُزامَن مع هذا الملف وإلا القيمة القديمة تطغى.

## حقائق مهمة من فحص الكود

- خدمة الفهرسة (global search) مطفأة افتراضياً (`enabled: false` في `global_search.rs`).
- أركن بدون تليمتري، ولا يرفع نفسه لصلاحيات admin.
- الترجمات عبر `rust_i18n`: `crates/app/locales/app.yml` (~11822 سطر)، `core.yml`، `remote.yml`.
  7 لغات؛ **لا يوجد عربي**. لإضافة عربي: سطر `ar:` لكل مفتاح + تعريف في `win::locale_for`.
- RTL: دعم جزئي للنص العربي في حقول الإدخال فقط؛ لا تخطيط معكوس كامل.
- الثيم/الألوان: `crates/ui/src/theme.rs`.
- Integration API بدون بناء: `docs/integration.md` (`--api` JSON أو `WM_COPYDATA`).

## الخطوات الجاية (اختيار المستخدم)

1. ترجمة عربية جزئية (الأكثر استخداماً، والباقي إنجليزي بالـ fallback).
2. ثيم وألوان مخصّصة.
3. RTL كامل (مؤجّل).

## كيف نحدّث ونبني لاحقاً

```powershell
$env:PATH="C:\Users\TURKI\.cargo\bin;$env:PATH"
$env:CARGO_BUILD_JOBS="2"
Set-Location 'C:\Users\TURKI\Documents\Default Project\Arke-src'
# مزامنة مع الأصل (الأصل قد يعمل force push، لذا reset آمن):
git stash push -m "local tweaks" crates/app/src/settings.rs
git fetch origin main --depth 1
git reset --hard origin/main
git stash pop
# ثم البناء:
cargo build --release
```

- Rust مثبّت في `C:\Users\TURKI\.cargo\bin` (rustup 1.29.4، toolchain يحدده `rust-toolchain.toml`).
- المسار غير مضاف إلى PATH افتراضياً (تثبيت بـ `--no-modify-path`).
- أغلق أي `arke.exe` شغّال قبل البناء (يقفل الملف).
- البناء الكامل على هذه الأجهزة: 25–80 دقيقة حسب مقدار ما تغيّر.
