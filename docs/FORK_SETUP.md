# Horizon Nova — إجراء التشغيل خطوة بخطوة

المبدأ الحاكم: كل خطوة **بوابة** — لا ننتقل للخطوة التالية إلا بعد نجاح سابقتها.

---

## الخطوة 0 — الأمان (فورية، قبل أي شيء)

التوكن الذي أُرسل في المحادثة مكشوف الآن. **اذهب إلى: GitHub → Settings → Developer settings → Personal access tokens → احذفه (Revoke).** أنشئ توكناً جديداً لاحقاً فقط عند الحاجة، بـ scope محدود (`repo` على المستودع الواحد، fine-grained) ولا تُرسله في المحادثات.

## الخطوة 1 — إنشاء الفورك وتطبيق الـ patch (دقائق، بدون توكن في المحادثة)

1. افتح `https://github.com/Comma-off/Horizon-on-PS4` واضغط زر **Fork** — سمِّه `Horizon-Nova`.
2. على جهازك:

```bash
git clone https://github.com/<حسابك>/Horizon-Nova.git
cd Horizon-Nova
git config user.name  "Horizon Nova"
git config user.email "<بريدك>"
git checkout -b nova/main

# انسخ patches/0001-*.patch من هذه الحزمة ثم:
git am 0001-Nova-fork-identity-NOTICE-with-LGPL-compliance-and-c.patch

git push origin nova/main
```

## الخطوة 2 — تجهيز آلة البناء (Linux x86-64)

البناء يتوقع مجلد `.ps4-sdk/` داخل جذر المستودع (git يتجاهله)، بحسب جدول README:

| المجلد | المحتوى | المصدر |
|---|---|---|
| `.ps4-sdk/orbis-sdk-v1/` | bundle الـ OpenOrbis toolchain + orbis-compat + Mesa | منظمة [orbis-ports](https://github.com/orbis-ports) (orbis-porting-kit / orbis-compat / mesa-ps4) |
| `.ps4-sdk/rustup/`, `.ps4-sdk/cargo/` | Rust nightly مع `rust-src` | rustup |
| `.ps4-sdk/lib/libps4-vkloader.a` | محمّل Vulkan | orbis-porting-kit |
| `.ps4-sdk/openssl11/lib/` | `libssl.so.1.1` + `libcrypto.so.1.1` (للتغليف فقط) | توزيعتك أو ثنائيات جاهزة |
| `.ps4-sdk/modules/` | `libc.prx`, `libSceFios2.prx`, `about/right.sprx` من OpenOrbis v0.5.4 (`samples/piglet`) | [OpenOrbis](https://github.com/OpenOrbis/OpenOrbis-PS4-Toolchain/releases) |

```bash
rustup toolchain install nightly --component rust-src
# ثم:
ps4/build.sh --hello        # اختبار البناء المحلي فقط
```

## الخطوة 3 — البوابة A: هل يحمّل loader الثنائيات على 12.52؟

```bash
ps4/build.sh --hello --pkg   # ينتج eboot موقّع + pkg قابل للتثبيت
```

ثبّت الـ pkg الناتج على جهازك (12.52 + GoldHEN 2.4b19+) وشغّله — الناتج المتوقع إشعار (notification) فقط.

- **نجاح** → الربط الديناميكي وcreate-fself يعملان على 12.52. أكبر خطرين سقطا.
- **فشل التثبيت/الإطلاق** → انسخ سجل klog (GoldHEN → FTP + klog plugin) وأرسل لي أول خطأ — هذا يحدد إن كانت المشكلة في الـ PRX modules أو في loader الـ fPKG.

## الخطوة 4 — البوابة B: تدقيق رموز libkernel لـ 12.52

هنا تُحسم مسألة "الأوفستات" عملياً (انظر ANALYSIS.md — البورت مرتبط ديناميكياً؛ ما يهمنا هو **وجود الرموز** لا العناوين):

1. احصل على dump **مفكوك التشفير** لـ libkernel من جهازك (الطريقة التي وثّقتها أنت سابقاً عبر memory dump لـ `libkernel_sys.sprx`).
2. شغّل الأداة:

```bash
python3 scripts/libkernel_diff.py exports libkernel_12.52.dump -o lk_1252.json
python3 scripts/libkernel_diff.py check data/required_symbols.txt lk_1252.json
```

3. الناتج إحدى حالتين:
   - `MISSING: 0` → 12.52 يغطي كل ما يحتاجه البورت. اختم البوابة.
   - رموز مفقودة → نضيف fallbacks في `ps4/shim/` (دوال بديلة أو تعطيل ميزة) — عدد الرموز صغير (61) فالعمل محدود ومحدد.

بعد بناء اللعبة الكاملة، كرر التدقيق بالقائمة المرجعية المطلقة بدل قائمة المصدر:

```bash
python3 scripts/libkernel_diff.py imports .local/ps4-out/eboot.bin -o required_full.txt
python3 scripts/libkernel_diff.py check required_full.txt lk_1252.json
```

(اختياري للمقارنة المرجعية: dump libkernel من أي جهاز 13.52 متوفر، ثم `diff lk_1252.json lk_1352.json` لتوثيق الفروق في مستودع الفورك.)

## الخطوة 5 — البوابة C: اللعبة كاملة على 12.52

```bash
ps4/build.sh --pkg          # بناء اللعبة الكاملة + pkg
```

ثبّت وجرب. المطلوب من هذا الاختبار: قوائم تعمل، عالم يُحمّل، FPS تقريبي على preset Balanced (إن كان جهازك ليس Pro فتوقع أقل من 60 وأوثّق الرقم في README الفورك).

## الخطوة 6 — عمل Nova التطويري (بعد نجاح البوابة C، بالترتيب)

1. **Offline profile**: استبدال `crates/horizon-ps4/src/setup/msa.rs` (تسجيل الدخول) و`first_start.rs`/`fetch.rs` (فحص الملكية والتنزيل) بـ: اختيار اسم + skin/cape من `/data/horizon` + استيراد أصول اللعبة عبر FTP. المنطق المرجعي من فوركك Horizon-Offline-Launcher.
2. **Split screen**: ربط `crates/horizon-splitscreen` + `split_profiles` على viewport واحد من VideoOut بدل نافذة لكل لاعب + يد ثانية عبر winit orbis backend.
3. **لعب بنفس الجهاز**: سيرفر عالم داخلي + عميلان عبر loopback — يعيد استخدام كود multiplayer الموجود في Horizon.
4. إصلاح لوحة المفاتيح على الشاشة (README الأساس يقول: الإدخال كان يضيع — مُصلَّح لكن غير مختبر على كونسول).

## قواعد ثابتة طوال العمل

- كل commit في الفورك يوثّق ما تغيّر (LGPL obligation) ويحدّث NOTICE.md.
- لا تبلغ فريق Horizon عن مشاكل هذا الفورك (طلب صريح من المؤلف الأساسي).
- الأصول المملوكة لـ Mojang لا تُرفع للمستودع أبداً.
