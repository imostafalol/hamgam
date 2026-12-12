<div dir="rtl">

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/img/logotype-dark.png">
    <img src="docs/assets/img/logotype-light.png" alt="همگام" width="360">
  </picture>
</p>

<h3 align="center">اعلان‌ها و پیامک‌های گوشی اندرویدی، روی لپ‌تاپ ویندوزی<br>بدون اینترنت، بدون سرور و با رمزنگاری کامل</h3>

<p align="center">
  <img src="https://img.shields.io/badge/version-1.0.0-2F6BFF?style=for-the-badge" alt="نسخه ۱٫۰٫۰">
  <img src="https://img.shields.io/badge/License-MIT-13204A?style=for-the-badge" alt="MIT">
  <img src="https://img.shields.io/badge/Rust-core-B7410E?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Android-7%2B-16A974?style=for-the-badge&logo=android&logoColor=white" alt="Android 7+">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2A52E8?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10/11">
  <img src="https://img.shields.io/badge/offline-LAN%20only-4C8DFF?style=for-the-badge" alt="آفلاین">
</p>

<p align="center">
  <a href="release/v1.0.0">⬇️ دانلود نسخهٔ ۱٫۰٫۰</a> ·
  <a href="docs/install-and-pairing.md">📲 راهنمای نصب و جفت‌سازی</a> ·
  <a href="docs/README.md">📚 مستندات</a> ·
  <a href="docs/build-from-source.md">🛠️ ساخت از سورس</a> ·
  <a href="design-kit/README.md">🎨 کیت طراحی</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <img src="docs/assets/img/hamgam-banner.jpg" alt="همگام: اعلان‌ها و پیامک‌های گوشی روی لپ‌تاپ" width="100%">
</p>

---

## ✨ همگام در یک جمله

**همگام** اعلان‌ها و پیامک‌های گوشی اندرویدی را روی لپ‌تاپ ویندوزی نشان می‌دهد و اجازه می‌دهد همان‌جا جواب بدهید. دو دستگاه فقط روی **هات‌اسپات گوشی** یا شبکهٔ محلی مشترک به هم وصل می‌شوند؛ نه اینترنت لازم است، نه حساب کاربری و نه سرور.

> 💡 **ایدهٔ اصلی:** گوشی سر جایش بماند و حواس شما روی کار؛ هر چیزی که روی گوشی می‌آید، با یک نگاه روی لپ‌تاپ دیده شود.

| ۰ | ۶ رقم | ۲ | ۴ | ۱۵ بسته |
|:---:|:---:|:---:|:---:|:---:|
| سرور و ارتباط اینترنتی | کد جفت‌سازی، یک بار برای همیشه | سیم‌کارت، با انتخاب سیم برای هر پیام | معماری پردازنده در یک APK | ترافیک نگه‌داشتن اتصال در ساعت |

---

## 🎯 مسئله و راه‌حل

وقتی پشت لپ‌تاپ کار می‌کنید، هر لرزش گوشی یعنی برداشتن گوشی، باز کردن قفل و گم شدن رشتهٔ فکر. ابزارهای موجود برای این کار معمولاً یا به اینترنت و حساب ابری وابسته‌اند، یا پیامک‌ها را از سرورهای خارج از کشور رد می‌کنند، یا روی شبکه‌های محدود و با فیلترشکن روشن کار نمی‌کنند.

- اینترنت همیشه در دسترس یا پایدار نیست، ولی هات‌اسپات گوشی همیشه هست.
- پیامک‌ها و کدهای تأیید اطلاعات حساس‌اند و نباید از هیچ سروری رد شوند.
- فیلترشکن روی لپ‌تاپ معمولاً مسیر شبکهٔ محلی را هم می‌گیرد.

| | راه‌حل همگام |
|---|---|
| 📡 **کاملاً محلی** | ارتباط مستقیم گوشی و لپ‌تاپ روی هات‌اسپات یا شبکهٔ محلی؛ هیچ داده‌ای به اینترنت نمی‌رود |
| 🔐 **رمزنگاری از ابتدا** | جفت‌سازی با کد ۶ رقمی روی SPAKE2 و Noise، و هر اتصال با Noise_IK و امنیت پیشرو |
| 💬 **پاسخ از همان‌جا** | جواب پیامک و اعلان‌های دارای پاسخ سریع (تلگرام، واتس‌اپ و…) از پنجره، پنجرهٔ هشدار یا اعلان ویندوز |
| 🔋 **سبک برای باتری** | بدون پرس‌وجوی دوره‌ای؛ فقط وقتی خبری هست چیزی فرستاده می‌شود |
| 🛡️ **سازگار با فیلترشکن** | اتصال به گوشی مستقیم روی کارت شبکهٔ هات‌اسپات بسته می‌شود، حتی وقتی فیلترشکن روشن است |

### همگام برای چه کسانی است

| مخاطب | نیاز | همگام چه می‌دهد |
|---|---|---|
| برنامه‌نویس، طراح و هر کسی که پشت لپ‌تاپ کار می‌کند | تمرکز، بی آن‌که پیام مهمی از دست برود | اعلان‌ها و پیامک‌ها در یک پنجره، با بی‌صدا کردن و پنهان کردن هر برنامه |
| دانشجو و کارمند | جواب سریع به پیامک و پیام‌رسان | پاسخ از لپ‌تاپ با صفحه‌کلید کامل |
| کسانی که کد تأیید پیامکی می‌گیرند | دیدن کد بدون برداشتن گوشی | پیامک تازه در پنجرهٔ هشدار، کنار کارشان |
| کاربر دو سیم‌کارت | فرستادن از سیم درست | سیم پیش‌فرض، پرسیدن هر بار یا انتخاب سیم برای هر پیام |
| هر کسی که به حریم خصوصی اهمیت می‌دهد | دادهٔ شخصی روی هیچ سروری نرود | بدون حساب، بدون سرور، بدون ارسال داده به اینترنت |

<p align="center">
  <img src="docs/assets/img/how-it-works.png" alt="همگام چطور کار می‌کند: گوشی، هات‌اسپات، لپ‌تاپ" width="100%">
</p>

---

## 📸 تصاویر برنامهٔ ویندوز

همهٔ تصاویر از رابط واقعی برنامه در حالت نمایشی (`?demo=1`) و با دادهٔ ساختگی گرفته شده‌اند.

### پیامک‌ها

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-sms-light.jpg" alt="گفتگوی پیامکی، تم روشن"><br><sub>گفتگوی پیامکی با نشان سیم‌کارت هر پیام</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-sms-dark.jpg" alt="گفتگوی پیامکی، تم تیره"><br><sub>گفتگوی پیامکی، تم تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-quick-light.jpg" alt="نمای سریع پیام تازه"><br><sub>نمای سریع پیام تازه، داخل همان پنجره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-quick-dark.jpg" alt="نمای سریع، تم تیره"><br><sub>نمای سریع، تم تیره</sub></td>
  </tr>
</table>

### پیام جدید و مخاطبین گوشی

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-new-light.jpg" alt="پیام جدید"><br><sub>پیام جدید با مخاطبین پرکاربرد</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-new-search-light.jpg" alt="جست‌وجوی مخاطب"><br><sub>جست‌وجو در مخاطبین گوشی</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-new-pick-light.jpg" alt="نوشتن پیام"><br><sub>گیرنده انتخاب شد، نوشتن پیام</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-new-ask-light.jpg" alt="انتخاب سیم‌کارت"><br><sub>حالت «هر بار بپرس»: انتخاب سیم پیش از ارسال</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-new-send-dark.jpg" alt="پیام فرستاده شد"><br><sub>پیام فرستاده شد و گفتگو باز شد، تم تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-new-nocontacts-light.jpg" alt="بدون دسترسی به مخاطبین"><br><sub>بدون دسترسی به مخاطبین: نوشتن شماره</sub></td>
  </tr>
</table>

### اعلان‌ها

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-messaging-light.jpg" alt="اعلان پیام‌رسان"><br><sub>اعلان پیام‌رسان با تاریخچه و پاسخ سریع</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-messaging-dark.jpg" alt="اعلان پیام‌رسان، تیره"><br><sub>اعلان پیام‌رسان، تم تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-picture-light.jpg" alt="اعلان تصویری"><br><sub>اعلان با تصویر بزرگ</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-progress-light.jpg" alt="اعلان پیشرفت"><br><sub>اعلان پیشرفت (دانلود) با دکمه‌ها</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-call-light.jpg" alt="تماس ورودی"><br><sub>تماس ورودی</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-menu-light.jpg" alt="منوی اعلان"><br><sub>منوی هر اعلان: سنجاق، تعویق، بی‌صدا، پنهان کردن</sub></td>
  </tr>
</table>

### پخش‌کنندهٔ موسیقی

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-media-light.jpg" alt="کارت پخش موسیقی"><br><sub>کارت پخش با کاور، نوار زمان و کنترل‌ها</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-media-dark.jpg" alt="کارت پخش، تیره"><br><sub>کارت پخش، تم تیره</sub></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><img src="docs/assets/img/desktop-media-fallback-light.jpg" alt="پخش‌کننده با اعلان سفارشی" width="70%"><br><sub>پخش‌کننده‌هایی که اعلان سفارشی دارند هم کنترل می‌شوند</sub></td>
  </tr>
</table>

### صدای گوشی و کار سریع

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-volume-dark.jpg" alt="کنترل صدای گوشی"><br><sub>کنترل صدای رسانه، زنگ، اعلان، هشدار و مکالمه از لپ‌تاپ</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-hover-row-light.jpg" alt="دکمهٔ خوانده شد"><br><sub>«خوانده شد» با یک کلیک روی هر گفتگو یا اعلان</sub></td>
  </tr>
</table>

### پنجرهٔ هشدار

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/popup-notif.png" alt="پنجرهٔ هشدار اعلان" width="380"><br><sub>پنجرهٔ هشدار با پاسخ سریع</sub></td>
    <td align="center"><img src="docs/assets/img/popup-sms.png" alt="پنجرهٔ هشدار پیامک" width="380"><br><sub>پیامک تازه در پنجرهٔ هشدار</sub></td>
  </tr>
</table>

### نوار کناری، جفت‌سازی و تنظیمات

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-rail-open-light.jpg" alt="نوار کناری باز"><br><sub>نوار کناری با نام گوشی، باتری و وضعیت اتصال</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-rail-pinned-dark.jpg" alt="نوار کناری سنجاق‌شده"><br><sub>نوار کناری سنجاق‌شده، تم تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-pair-light.jpg" alt="جفت‌سازی"><br><sub>جفت‌سازی با کد ۶ رقمی</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-search-dark.jpg" alt="در جست‌وجوی گوشی"><br><sub>در جست‌وجوی گوشی، با راهنمای فیلترشکن</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-settings-light.jpg" alt="تنظیمات"><br><sub>تنظیمات: هشدار، تم، حرکت و اجرای خودکار</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-settings-sim-light.jpg" alt="تنظیمات سیم‌کارت"><br><sub>سیم‌کارت پیش‌فرض و برنامه‌ها</sub></td>
  </tr>
</table>

<details>
<summary>همهٔ تصاویر در تم مقابل</summary>

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-new-dark.jpg" alt=""><br><sub>پیام جدید، تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-new-search-dark.jpg" alt=""><br><sub>جست‌وجوی مخاطب، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-new-pick-dark.jpg" alt=""><br><sub>نوشتن پیام، تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-new-ask-dark.jpg" alt=""><br><sub>انتخاب سیم، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-new-send-light.jpg" alt=""><br><sub>پیام فرستاده شد، روشن</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-new-nocontacts-dark.jpg" alt=""><br><sub>بدون مخاطبین، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-picture-dark.jpg" alt=""><br><sub>اعلان تصویری، تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-progress-dark.jpg" alt=""><br><sub>اعلان پیشرفت، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-call-dark.jpg" alt=""><br><sub>تماس ورودی، تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-menu-dark.jpg" alt=""><br><sub>منوی اعلان، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-media-fallback-dark.jpg" alt=""><br><sub>پخش‌کنندهٔ سفارشی، تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-rail-open-dark.jpg" alt=""><br><sub>نوار کناری باز، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-rail-pinned-light.jpg" alt=""><br><sub>نوار سنجاق‌شده، روشن</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-pair-dark.jpg" alt=""><br><sub>جفت‌سازی، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-search-light.jpg" alt=""><br><sub>در جست‌وجوی گوشی، روشن</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-settings-dark.jpg" alt=""><br><sub>تنظیمات، تیره</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/assets/img/desktop-settings-sim-dark.jpg" alt=""><br><sub>تنظیمات سیم‌کارت، تیره</sub></td>
    <td align="center"><img src="docs/assets/img/desktop-call-light.jpg" alt=""><br><sub>تماس ورودی، روشن</sub></td>
  </tr>
</table>

</details>

> 📱 تصاویر برنامهٔ اندروید بعد از آزمایش روی گوشی‌های واقعی به این بخش اضافه می‌شود.

---

## 🚀 قابلیت‌ها

- **پیامک:** همهٔ گفتگوها با تاریخچهٔ ۶۰ روز اخیر (تا ۱۵۰۰ پیام)، فیلتر خوانده‌نشده‌ها، جست‌وجو، وضعیت ارسال و تلاش دوباره برای پیام ناموفق.
- **پیام جدید:** جست‌وجو در مخاطبین گوشی با نام یا شماره، مخاطبین پرکاربرد و ستاره‌دار، یا نوشتن مستقیم شماره.
- **دو سیم‌کارت:** سیم پیش‌فرض گوشی، «هر بار بپرس» یا یک سیم ثابت؛ انتخاب سیم برای هر پیام و نشان رنگی سیم کنار هر پیام.
- **پاسخ به اعلان‌ها:** برای هر اعلانی که پاسخ سریع دارد (پیام‌رسان‌ها، ایمیل)، همراه با دکمه‌های خود اعلان با آیکون مناسب.
- **اعلان‌های غنی:** پیام‌رسان با تاریخچهٔ گفتگو، تماس، تصویر بزرگ، متن بلند، فهرستی، نوار پیشرفت.
- **پخش‌کنندهٔ موسیقی:** کاور آلبوم، پخش و توقف، بعدی و قبلی و جابه‌جایی روی نوار زمان از طریق MediaSession؛ برای پخش‌کننده‌هایی که اعلان سفارشی دارند، کنترل از راه دکمه‌های خود اعلان.
- **صدای گوشی:** تغییر صدای رسانه، زنگ تماس، اعلان‌ها، زنگ هشدار و مکالمه، بی‌صدا کردن هر کدام، و جابه‌جایی بین صدا، لرزش و بی‌صدا؛ اسلایدر صدای رسانه روی کارت پخش هم هست.
- **خوانده شد:** دکمهٔ «خوانده شد» روی گفتگوها، اعلان‌ها، پنجرهٔ هشدار و اعلان بومی ویندوز.
- **مدیریت اعلان‌ها:** سنجاق کردن، تعویق، بی‌صدا یا پنهان کردن هر برنامه، پاک کردن همه، و حذف با کشیدن که روی گوشی هم حذف می‌شود.
- **سه شیوهٔ هشدار:** نمای سریع داخل پنجره، پنجرهٔ هشدار اختصاصی همگام با پاسخ سریع، یا اعلان بومی ویندوز با جعبهٔ پاسخ.
- **ظاهر:** تم روشن، تیره یا هماهنگ با سیستم؛ فونت وزیرمتن، اعداد فارسی، تاریخ شمسی و رابط کاملاً راست‌به‌چپ؛ حالت حرکت کم.
- **ویندوز:** برنامهٔ سینی سیستم، اجرای خودکار با ویندوز، نصب بدون نیاز به دسترسی مدیر، یک نسخهٔ در حال اجرا.
- **اندروید:** سرویس پیش‌زمینه با اعلان کم‌اهمیت، شروع دوباره بعد از روشن شدن گوشی، به خاطر سپردن تا ۵ لپ‌تاپ جفت‌شده.

### سبک‌های اعلان

| سبک | چه چیزی نشان داده می‌شود | کار از روی لپ‌تاپ |
|---|---|---|
| پیام‌رسان (`messaging`) | نام گفتگو و چند پیام آخر با نام فرستنده | پاسخ سریع، دکمه‌های اعلان |
| تماس (`call`) | نام تماس‌گیرنده | پاسخ یا رد تماس از دکمه‌های اعلان |
| تصویر بزرگ (`bigpicture`) | تصویر اعلان و متن کامل | دکمه‌های اعلان |
| متن بلند و فهرستی (`bigtext`، `inbox`) | متن کامل یا همهٔ سطرها | پاسخ، بایگانی و دکمه‌های دیگر |
| پیشرفت (`progress`) | نوار پیشرفت زنده یا نامعین | توقف، لغو و دکمه‌های دیگر |
| موسیقی (`media`) | کاور، عنوان، هنرمند، نوار زمان | پخش، توقف، بعدی، قبلی، جابه‌جایی |
| ساده | عنوان، متن و آیکون برنامه | حذف از گوشی |

---

## 🛠️ فناوری و معماری

| لایه | انتخاب |
|---|---|
| هستهٔ مشترک | Rust، بدون runtime ناهمگام؛ رشته‌ها روی `accept` و `recv` می‌خوابند |
| گوشی | لایهٔ نازک Java (شنوندهٔ اعلان، گیرندهٔ پیامک، سرویس پیش‌زمینه) و هستهٔ Rust از راه JNI |
| لپ‌تاپ | برنامهٔ Rust با `tao` و `wry` (WebView2)، `tray-icon` و اعلان WinRT |
| رابط ویندوز | HTML، CSS و JS خالص بدون مرحلهٔ build؛ فونت وزیرمتن داخل برنامه |
| رمزنگاری | `snow` (Noise) و `spake2` |
| ساخت | بدون Gradle: `cargo` ← `aapt2` ← `javac` ← `d8` ← `apksigner`؛ ویندوز با `mingw` و NSIS |

```
 Android phone (usually the hotspot gateway)            Windows laptop
┌──────────────────────────────────────────┐            ┌─────────────────────────────────┐
│ Java (thin): NotifListener, SmsReceiver, │            │ Hamgam.exe (Rust)               │
│ SMS observer, HamgamService (FGS),       │            │  tao window + WebView2 UI (RTL) │
│ MainActivity, Bridge                     │            │  tray-icon, WinRT toasts        │
│        │ JNI (JSON strings)              │            │        │                        │
│ libhamgam.so (Rust, crates/phone-core)   │◀── TCP ───▶│ crates/client-core (engine)     │
│  TCP :47310  UDP :47311 (discovery)      │  Noise IK  │  discovery, reconnect, ping     │
└──────────────────────────────────────────┘            └─────────────────────────────────┘
            crates/proto: messages · framing · Noise · SPAKE2 · discovery
```

لایهٔ Java فقط رویدادهای اندروید را می‌گیرد و به هستهٔ Rust می‌دهد؛ همهٔ شبکه، رمزنگاری و منطق پروتکل در Rust است و بین گوشی و لپ‌تاپ مشترک است.

| بسته (crate) | نقش |
|---|---|
| [`crates/proto`](crates/proto) | پروتکل سیمی: پیام‌های JSON، قاب‌بندی، نشست Noise، جفت‌سازی SPAKE2، کشف UDP |
| [`crates/phone-core`](crates/phone-core) | هستهٔ گوشی: سرور شبکهٔ محلی، جفت‌سازی، پخش رویدادها؛ از راه JNI در اندروید بارگذاری می‌شود |
| [`crates/client-core`](crates/client-core) | موتور سمت لپ‌تاپ: پیدا کردن گوشی، جفت‌سازی، نگه‌داشتن نشست، کش آیکون‌ها؛ مستقل از رابط |
| [`crates/desktop`](crates/desktop) | برنامهٔ ویندوز: سینی، اعلان‌ها، پنجرهٔ اصلی و پنجرهٔ هشدار؛ رابط در `ui/` |
| [`crates/sim`](crates/sim) | شبیه‌ساز گوشی و آزمون‌های سرتاسری روی TCP واقعی |
| [`android/`](android) | لایهٔ Java، منابع، مانیفست و `build.sh` |
| [`windows/`](windows) | `build.sh` و نصب‌کنندهٔ NSIS |

جزئیات بیشتر: [معماری و پروتکل (انگلیسی)](docs/ARCHITECTURE.md) · [قرارداد رابط ویندوز](docs/UI-CONTRACT.md)

---

## 🔐 پروتکل و امنیت

- **کشف:** لپ‌تاپ روی همهٔ کارت‌های شبکه پیام `HGM1?` را به درگاه UDP `47311` می‌فرستد و گوشی با نام، درگاه و اثر انگشت کلیدش جواب می‌دهد. آخرین IP شناخته‌شده و درگاه پیش‌فرض شبکه هم مستقیم امتحان می‌شوند.
- **جفت‌سازی:** گوشی یک کد ۶ رقمی نشان می‌دهد که ۳ دقیقه و فقط برای **یک تلاش** معتبر است. SPAKE2 روی کد یک کلید ۳۲ بایتی می‌سازد و `Noise_XXpsk3` با همان کلید، کلیدهای ثابت و نام دستگاه‌ها را مبادله می‌کند. کسی که فقط ترافیک را شنود کند نمی‌تواند کد را به‌صورت آفلاین حدس بزند.
- **نشست:** `Noise_IK_25519_ChaChaPoly_BLAKE2s` روی TCP `47310`. لپ‌تاپ کلید ثابت گوشی را می‌شناسد و گوشی فقط لپ‌تاپ‌های جفت‌شده را می‌پذیرد. هر اتصال امنیت پیشرو دارد.
- **قاب‌ها:** طول ۴ بایتی و حداکثر ۶۵۵۳۵ بایت؛ پیام‌های بزرگ (تاریخچهٔ پیامک، تصویرها) خودکار تکه می‌شوند تا ۸ مگابایت.
- **قابل گسترش:** هر طرف در پیام `hello` فهرست قابلیت‌هایش (`caps`) را اعلام می‌کند و پیام‌ها و فیلدهای ناشناخته نادیده گرفته می‌شوند؛ پس گوشی و لپ‌تاپ را می‌شود جدا از هم به‌روز کرد.
- **فیلترشکن:** در ویندوز، اتصال به گوشی مستقیم به کارت شبکه‌ای بسته می‌شود که گوشی رویش است، نه به مسیرهایی که فیلترشکن ساخته.

سند کامل: [پروتکل و امنیت](docs/protocol-and-security.md) · [حریم خصوصی](docs/privacy.md) · [گزارش آسیب‌پذیری](SECURITY.md)

---

## 🔋 باتری و کارایی

- **بدون پرس‌وجوی دوره‌ای، بدون تایمر، بدون wake lock** در گوشی؛ همه‌چیز رویدادمحور است.
- تنها ترافیک دوره‌ای یک `ping` از لپ‌تاپ هر ۲۴۰ ثانیه است (حدود ۱۵ بستهٔ کوچک در ساعت) و keepalive سیستم‌عامل هم ۲۴۰ ثانیه است. گوشی نشستی را که ۱۱ دقیقه ساکت مانده می‌بندد.
- وضعیت باتری فقط با تغییر یک درصد کامل یا وصل و جدا شدن شارژر فرستاده می‌شود.
- آیکون‌ها یک بار فرستاده و روی لپ‌تاپ نگه داشته می‌شوند.
- **هدف:** مصرف باتری گوشی کمتر از ۱٪ در ساعت. این عدد هدف طراحی است و هنوز روی دستگاه‌های واقعی اندازه‌گیری نشده.

---

## 📦 نصب و راه‌اندازی

فایل‌های آماده در [`release/v1.0.0`](release/v1.0.0) است:

| فایل | برای | توضیح |
|---|---|---|
| [`Hamgam.apk`](release/v1.0.0/Hamgam.apk) | اندروید ۷ به بالا | بستهٔ `ir.hamgam.app`، برای arm64، armv7، x86_64 و x86 |
| [`Hamgam-Setup.exe`](release/v1.0.0/Hamgam-Setup.exe) | ویندوز ۱۰ و ۱۱ | نصب برای همان کاربر، بدون دسترسی مدیر |
| [`Hamgam-certificate.cer`](release/v1.0.0/Hamgam-certificate.cer) | ویندوز (اختیاری) | گواهی عمومی امضای برنامه |
| [`راهنمای-نصب.pdf`](release/v1.0.0/راهنمای-نصب.pdf) | همه | راهنمای قدم‌به‌قدم چاپی |
| [`SHA256SUMS.txt`](release/v1.0.0/SHA256SUMS.txt) | همه | چکیدهٔ فایل‌ها برای بررسی سلامت |

### گوشی اندروید

1. `Hamgam.apk` را به گوشی بفرستید و بازش کنید. اگر پرسید، «نصب از این منبع» را مجاز کنید.
2. اگر Play Protect جلوی نصب را گرفت، بخش [Play Protect](docs/install-and-pairing.md#play-protect) را ببینید: «جزئیات بیشتر» و بعد «نصب در هر حال»، یا نصب با `adb install`.
3. همگام را باز کنید و در کارت راه‌اندازی همهٔ دکمه‌های **اجازه** را بزنید: دسترسی به اعلان‌ها، پیامک، نمایش اعلان، بدون محدودیت باتری و (اختیاری) مخاطبین و وضعیت تلفن برای سیم‌کارت‌ها.
4. در اندروید ۱۳ به بالا اگر «دسترسی به اعلان‌ها» خاکستری بود: تنظیمات ← برنامه‌ها ← همگام ← منوی ⋮ ← «اجازه دادن به تنظیمات محدودشده».
5. هات‌اسپات گوشی را روشن کنید.

### لپ‌تاپ ویندوز

1. `Hamgam-Setup.exe` را اجرا کنید. چون گواهی امضا شخصی است، SmartScreen هشدار می‌دهد: «More info» و بعد «Run anyway».
2. همگام نصب می‌شود و با روشن شدن ویندوز، بی‌صدا در سینی سیستم اجرا می‌شود.
3. لپ‌تاپ را به هات‌اسپات گوشی وصل کنید.
4. اگر ویندوز دربارهٔ WebView2 پیغام داد، «Microsoft Edge WebView2 Runtime» را نصب کنید (روی ویندوز ۱۱ از قبل هست).

### جفت‌سازی، فقط یک بار

1. در برنامهٔ گوشی «نمایش کد جفت‌سازی» را بزنید.
2. همان کد ۶ رقمی را در پنجرهٔ همگام روی لپ‌تاپ وارد کنید.
3. چند ثانیه بعد نام گوشی با نقطهٔ سبز «وصل» دیده می‌شود. از این به بعد هر بار که لپ‌تاپ به هات‌اسپات وصل شود، خودش و بدون کد وصل می‌شود.

> ⚠️ **محدودیت‌های شناخته‌شده:** همگام هنوز روی گوشی‌ها و لپ‌تاپ‌های واقعی زیادی آزموده نشده است. فیلترشکن‌هایی که «کیل‌سوئیچ» یا دیوارهٔ آتش دارند (مثل Windscribe) ترافیک شبکهٔ محلی را می‌بندند، مگر گزینهٔ «Allow LAN Traffic» را روشن کنید. بعضی پخش‌کننده‌ها جابه‌جایی روی نوار زمان یا آهنگ بعدی را در اختیار نمی‌گذارند.

راهنمای کامل با عیب‌یابی: [راهنمای نصب و جفت‌سازی](docs/install-and-pairing.md) · [نسخهٔ PDF](docs/pdf/install-and-pairing.pdf)

---

## 🧰 ساخت از سورس

```bash
# tests (any OS)
cargo test -p hamgam-proto -p hamgam-client -p hamgam-sim -p hamgam-desktop

# phone simulator: try the Windows app without a phone
cargo run -p hamgam-sim

# APK (Android SDK 34, NDK r27, your own keys/)
android/build.sh

# Windows installer (mingw-w64, NSIS, osslsigncode)
windows/build.sh
```

کلیدهای امضا در مخزن **نیستند**. ساخت keystore اندروید با `keytool` و گواهی امضای ویندوز در [`keys/README.md`](keys/README.md) و [ساخت از سورس](docs/build-from-source.md) آمده است.

## 🧩 افزودن قابلیت

هر قابلیت تازه یک مسیر مشخص دارد: پیام در `proto`، هستهٔ گوشی، JNI، لایهٔ اندروید، موتور لپ‌تاپ، رابط ویندوز و آزمون سرتاسری. نمونهٔ قدم‌به‌قدم (همگام‌سازی کلیپ‌بورد) در [`docs/EXTENDING.md`](docs/EXTENDING.md) است.

---

## 🎨 هویت بصری

<table>
  <tr>
    <td align="center"><img src="docs/assets/img/hamgam-icon.png" alt="نشان همگام" width="140"><br><sub>نشان: دو حباب گفتگو، گوشی و لپ‌تاپ</sub></td>
    <td align="center"><img src="docs/assets/img/logotype-light.png" alt="لوگوتایپ" width="300"><br><sub>لوگوتایپ</sub></td>
  </tr>
</table>

<p align="center"><img src="docs/assets/img/palette.png" alt="پالت رنگ همگام" width="100%"></p>

| رنگ | کد | کاربرد |
|---|---|---|
| ![](https://placehold.co/24x24/2F6BFF/2F6BFF.png) آبی همگام | `#2F6BFF` | رنگ اصلی، تم روشن |
| ![](https://placehold.co/24x24/4B82FF/4B82FF.png) آبی روشن‌تر | `#4B82FF` | رنگ اصلی، تم تیره |
| ![](https://placehold.co/24x24/2A52E8/2A52E8.png) آبی عمیق | `#2A52E8` | انتهای گرادیان نشان |
| ![](https://placehold.co/24x24/16A974/16A974.png) سبز | `#16A974` | وصل، موفق |
| ![](https://placehold.co/24x24/D98A12/D98A12.png) کهربایی | `#D98A12` | هشدار |
| ![](https://placehold.co/24x24/E5484D/E5484D.png) قرمز | `#E5484D` | خطا، حذف |
| ![](https://placehold.co/24x24/E9EBF0/E9EBF0.png) مه | `#E9EBF0` | پس‌زمینهٔ تم روشن |
| ![](https://placehold.co/24x24/0C0D10/0C0D10.png) شب | `#0C0D10` | پس‌زمینهٔ تم تیره |

| کاربرد | فونت |
|---|---|
| رابط، اعداد و لوگوتایپ | وزیرمتن (Vazirmatn)، متغیر ۱۰۰ تا ۹۰۰، مجوز SIL OFL 1.1 |
| مقیاس اندازه | ۱۲، ۱۳، ۱۴، ۱۶، ۲۰ و ۲۴ پیکسل |

<p align="center"><img src="docs/assets/img/iconset.png" alt="آیکون‌های همگام" width="100%"></p>

همهٔ توکن‌ها (رنگ، شعاع، سایه، حرکت) در [`design-kit/tokens.json`](design-kit/tokens.json) و کیت کامل در [`design-kit`](design-kit/README.md) است.

---

## 📚 مستندات

| سند | زبان | فایل‌ها |
|---|---|---|
| معرفی همگام | فارسی | [MD](docs/introduction.md) · [PDF](docs/pdf/introduction.pdf) |
| راهنمای نصب و جفت‌سازی | فارسی | [MD](docs/install-and-pairing.md) · [PDF](docs/pdf/install-and-pairing.pdf) |
| پروتکل و امنیت | فارسی | [MD](docs/protocol-and-security.md) · [PDF](docs/pdf/protocol-and-security.pdf) |
| ساخت از سورس | فارسی | [MD](docs/build-from-source.md) · [PDF](docs/pdf/build-from-source.pdf) |
| حریم خصوصی | فارسی | [MD](docs/privacy.md) · [PDF](docs/pdf/privacy.pdf) |
| معماری و پروتکل | انگلیسی | [MD](docs/ARCHITECTURE.md) |
| افزودن قابلیت | انگلیسی | [MD](docs/EXTENDING.md) |
| قرارداد رابط ویندوز | انگلیسی | [MD](docs/UI-CONTRACT.md) |

---

## 🗂️ ساختار مخزن

```
hamgam/
├── crates/
│   ├── proto/          پروتکل: پیام‌ها، قاب‌بندی، Noise، SPAKE2، کشف
│   ├── phone-core/     هستهٔ گوشی (libhamgam.so از راه JNI)
│   ├── client-core/    موتور لپ‌تاپ، مستقل از رابط
│   ├── desktop/        برنامهٔ ویندوز؛ ui/ رابط و ui-icons/ آیکون‌ها
│   └── sim/            شبیه‌ساز گوشی و آزمون‌های سرتاسری
├── android/            لایهٔ Java، منابع، مانیفست، build.sh
├── windows/            build.sh و نصب‌کنندهٔ NSIS
├── tools/              اسکرین‌شات، درج آیکون‌ها، دادهٔ نمایشی
├── docs/               مستندات (MD و PDF) و تصاویر
├── design-kit/         توکن‌ها، پالت، آیکون‌ها، نشان و فونت
├── release/v1.0.0/     APK، نصب‌کنندهٔ ویندوز، گواهی، راهنما، چکیده‌ها
├── keys/               فقط README؛ کلیدهای خودتان اینجا می‌آیند و در git نمی‌روند
└── icons.yaml          قواعد طراحی آیکون‌ها
```

---

## 🗺️ نقشهٔ راه

- [ ] آزمایش روی گوشی‌ها و لپ‌تاپ‌های واقعی بیشتر و اندازه‌گیری واقعی مصرف باتری
- [ ] تصاویر برنامهٔ اندروید در همین صفحه
- [ ] همگام‌سازی کلیپ‌بورد (نمونهٔ مستند افزودن قابلیت)
- [ ] فرستادن فایل و تصویر بین گوشی و لپ‌تاپ
- [ ] پیامک چندرسانه‌ای (MMS) و نمایش تصویر پیام‌ها
- [ ] اتصال از راه Wi-Fi Direct و حالتی که لپ‌تاپ هات‌اسپات است
- [ ] نسخهٔ لینوکس و macOS برای لپ‌تاپ (موتور `client-core` مستقل از رابط است)
- [ ] گواهی امضای معتبر برای ویندوز

---

## 🤝 مشارکت

مشارکت شما خوشحال‌مان می‌کند: گزارش اشکال، پیشنهاد قابلیت، ترجمه، آزمایش روی دستگاه‌های تازه یا کد. پیش از شروع [راهنمای مشارکت](CONTRIBUTING.md) و [آیین رفتار](CODE_OF_CONDUCT.md) را بخوانید. گزارش آسیب‌پذیری امنیتی را عمومی نکنید و طبق [SECURITY.md](SECURITY.md) بفرستید.

## مجوز

کد همگام با [مجوز MIT](LICENSE) منتشر شده است. فونت وزیرمتن با مجوز SIL OFL 1.1 است و فهرست مجوز کتابخانه‌ها در [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) آمده است. تغییرات نسخه‌ها: [CHANGELOG.md](CHANGELOG.md)

---

<p align="center">
  <img src="docs/assets/img/hamgam-icon.png" alt="همگام" width="64"><br>
  <b>همگام</b> · نسخهٔ ۱٫۰٫۰ · مجوز MIT
</p>

</div>
