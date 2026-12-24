# Horizon Nova — وصفة البناء المؤكدة (محلياً وسحابياً)

هذه الوثيقة تسجّل ما تحقق فعلاً في 25 ديسمبر 2026 على آلة Linux متواضعة (2 نواة، 4 GB RAM)
وبوثائق كل قيمة مثبّتة (pinned). أي آلة Linux x86-64 جديدة تبدأ من هنا.

> **الحالة عند كتابة هذا:** البوابة A نجحت كاملة محلياً — `--hello --pkg` (28 فحص pkg ناجح)
> و`--smoke --pkg` (29 فحص ناجح). بناء اللعبة الكاملة جارٍ/مجدول، والسحابة جاهزة
> (workflow ‏`nova-ps4-build`).

---

## 1. المدخلات المثبّتة (أُعيد استخدامها في السحابة كما هي)

| المدخل | المصدر المثبّت | التحقق |
|---|---|---|
| حزمة SDK | `orbis-ports/orbis-porting-kit` release ‏`orbis-sdk-v1` | sha256 ‏`f4f079a4df334b46a76996f895283904283d6a006f97102aafaa53d4ecfc9622` |
| الوحدات النمطية | OpenOrbis-PS4-Toolchain tag ‏`v0.5.4` (`samples/piglet`): `libc.prx`، `libSceFios2.prx`، `right.sprx` | tag ثابت |
| libssl/libcrypto 1.1 | حزمة Debian bullseye ‏`libssl1.1_1.1.1w-0+deb11u1_amd64.deb` (تُستخرج بـ `dpkg-deb -x` — للرب لا حاجة) | إصدار مثبّت |
| clang/lld/llvm | LLVM 18/19 — المستخدم محلياً 19.1.7 عبر micromamba (لا sudo)، وسحابياً 18 من apt أوبونتو 24.04 (نفس إصدار LLVM الذي قُطعت منه الحزمة) | — |
| Rust | nightly + المكوّن `rust-src` داخل `.ps4-sdk/rustup` و`.ps4-sdk/cargo` | rustup |
| vkloader | مصدر الشيفلة نفسها من الحزمة (`orbis-compat/vkloader/`) تُترجم بـ clang نحو `x86_64-pc-freebsd12-elf` | — |

ملاحظة مهمة عن **مضيف البناء**: السكربتات تستدعي `clang`/`clang++`/`ld.lld`/`llvm-ar`/`llvm-objcopy`
من `PATH` مباشرة، فآلة لا تملك sudo تستطيع تجهيزها في مجلد مستخدم (micromamba/conda) ثم تصدير `PATH`.

## 2. خطوات التجهيز (أرضية مشتركة لكل بناء)

```bash
# في جذر المستودع — نزنل الحزمة ونثبتها بالبصمة
mkdir -p .ps4-sdk
curl -sSL -o /tmp/orbis-sdk-v1.tar.gz \
  https://github.com/orbis-ports/orbis-porting-kit/releases/download/orbis-sdk-v1/orbis-sdk-v1.tar.gz
echo "f4f079a4df334b46a76996f895283904283d6a006f97102aafaa53d4ecfc9622  /tmp/orbis-sdk-v1.tar.gz" \
  | sha256sum -c
tar -C .ps4-sdk -xzf /tmp/orbis-sdk-v1.tar.gz

# وحدات pkg الثلاث (OpenOrbis v0.5.4)
base=https://raw.githubusercontent.com/OpenOrbis/OpenOrbis-PS4-Toolchain/v0.5.4/samples/piglet
mkdir -p .ps4-sdk/modules/sce_module .ps4-sdk/modules/sce_sys/about
for f in sce_module/libSceFios2.prx sce_module/libc.prx sce_sys/about/right.sprx; do
  curl -sSL -o ".ps4-sdk/modules/$f" "$base/$f"
done

# openssl 1.1 (لتغليف pkg فقط) — بلا sudo
curl -sSL -o /tmp/libssl1.1.deb \
  http://deb.debian.org/debian/pool/main/o/openssl/libssl1.1_1.1.1w-0+deb11u1_amd64.deb
dpkg-deb -x /tmp/libssl1.1.deb /tmp/ssl11
mkdir -p .ps4-sdk/openssl11/lib
cp /tmp/ssl11/usr/lib/x86_64-linux-gnu/lib{ssl,crypto}.so.1.1 .ps4-sdk/openssl11/lib/

# vkloader: ترجمة الشيفلة من الحزمة
B=.ps4-sdk/orbis-sdk-v1
for f in vkloader vkthunks; do
  clang --target=x86_64-pc-freebsd12-elf -O2 -Wall -fPIC -funwind-tables -march=btver2 \
    -D__PS4__ -DPS4 -D__ORBIS__ -D_BSD_SOURCE=1 -isysroot "$B/sdk" \
    -isystem "$B/orbis-compat/include" -isystem "$B/sdk/include" -isystem "$B/mesa/include" \
    -c "$B/orbis-compat/vkloader/$f.c" -o ".ps4-sdk/lib/vkloader_$f.o"
done
llvm-ar rcsD .ps4-sdk/lib/libps4-vkloader.a \
  .ps4-sdk/lib/vkloader_vkloader.o .ps4-sdk/lib/vkloader_vkthunks.o

# Rust داخل .ps4-sdk كما يريد build.sh
K="$PWD/.ps4-sdk"
curl -sSL https://sh.rustup.rs -o /tmp/rustup-init.sh
RUSTUP_HOME="$K/rustup" CARGO_HOME="$K/cargo" sh /tmp/rustup-init.sh -y \
  --default-toolchain nightly --profile minimal --component rust-src
```

بعد ذلك البناء العادي كما في README:

```bash
export PATH="<مسار LLVM>/bin:$PATH"          # للسكربت
JOBS=2 bash ps4/build.sh --hello --pkg       # بوابة A
JOBS=2 bash ps4/build.sh --smoke --pkg       # اختبار toolchain لـ Rust
JOBS=2 bash ps4/build.sh --pkg               # اللعبة كاملة
```

النواتج في `.local/ps4-out/` (eboot + pkg موقّع تثبيتاً بالفعل بعد فحص `PkgTool.Core pkg_validate`).

## 3. البناء السحابي (GitHub Actions) — `nova-ps4-build`

الـ workflow في `.github/workflows/nova-ps4-build.yml` يفعل كل ما في القسم 2 على
runner أوبونتو 24.04 (4 أنوية) ثم يبني الثلاثة: hello وsmoke واللعبة، ويرفع
الـ pkgs كـ artifact باسم `nova-ps4-pkgs` (يبقى 30 يوماً).

- التشغيل: صفحة Actions في المستودع → **Nova PS4 build** → **Run workflow**.
- المستودع عام، فدقائق Linux CI بلا حدود — البناء الثقيل (اللعبة كاملة) للسحابة،
  والآلة المحلية للتجارب السريعة وsmoke.
- اللعبة الناتجة لا تحوي ملفات Mojang (لا facts ولا أصول): تُستورد عبر FTP بعد
  التثبيت — نفس مسار `docs/FORK_SETUP.md`.
- اختيارياً يمكن تزويد `horizon-facts-26.3.zip`/`horizon-wasm-std.wasm` لاحقاً
  كـ secrets أو artifacts قبل تشغيل البناء لدمجها في pkg.

## 4. أرقام مقاسة من الجهاز الضعيف (للتوقع فقط)

| البناء | الزمن على 2 نواة/4GB |
|---|---|
| التجهيز كاملاً (تحميل + LLVM + Rust) | ~20 دقيقة |
| `--hello` (شيم + eboot) | ~1 دقيقة |
| `--smoke --pkg` (يشمل إعادة بناء std لهدف orbis) | ~6 دقائق (35 ثانية ترجمة Rust نفسها) |
| اللعبة كاملة | قيد القياس — على 2 نواة تُقدَّر بساعة+؛ السحابة أسرع بكثير |

## 5. ما يخص جهاز 12.52 تحديداً (Slim)

- الخطر الأول (رموز libkernel) يُحسم ببوابة B في `docs/FORK_SETUP.md` بعد أول تشغيل
  فعلي؛ الأداة والقائمة جاهزتان (`scripts/libkernel_diff.py`، `data/required_symbols.txt`).
- smoke pkg هو الاختبار الأغنى قبل اللعبة: يكتب كل خطوة في `/data/horizon/logs/smoke.txt`
  ويعرض الخطوة والعنوان على الشاشة عند التعليق — اقرأ الملف عبر FTP إن حدث.
- Slim وليس Pro: الرمز يُبنى بـ `ATTRIBUTE` واحد لكل الأجهزة (يدعم Pro أيضاً)، لا
  تغيير مطلوب في البناء؛ الفرق المتوقع هو الأداء فقط (وثّق FPS في README عند التجربة).

## 6. نتيجة التدقيق المرجعية (25 ديسمبر 2026)

بعد اكتمال بناء اللعبة على السحابة، استُخرجت القائمة المرجعية المطلقة من `horizon-client.oelf`
(الملف في الـ artifact السحابي، والتوقيع الزائف ينقل DYNAMIC خارج حدود eboot لذا يُقرأ الـ OELF):

- **227 دالة مستوردة** إجمالاً (بقائمة `data/required_symbols_full.txt` في المستودع).
- **83 رمز `sce*`** — هي ما يُدقَّق ضد exports الـ libkernel الخاص بـ 12.52 في البوابة B.
- الفرق عن قائمة المصدر (61): **23 رمزاً إضافياً** كلها من Mesa RADV/vkloader/orbis-compat المترجمة داخل الثنائي
  (عائلة `sceGnm*` لإرسال أوامر GPU، ورموز خرائط الذاكرة `sceKernelMap*`)، ورمز واحد في قائمة المصدر
  (`sceKernelInternalMemoryGetAvailableSize`) لم يعد يُستورد فعلياً في الثنائي.

الأمر (على أي آلة فيها dump مفكوك من 12.52):

```bash
python3 scripts/libkernel_diff.py exports libkernel_12.52.dump -o lk_1252.json
python3 scripts/libkernel_diff.py check data/required_symbols_full.txt lk_1252.json
```
