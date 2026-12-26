<div dir="rtl">

# کلیدهای امضا

این پوشه فقط برای کلیدهای امضای خودتان است. هیچ کلیدی در مخزن نیست و `.gitignore` همه‌چیز را به‌جز همین فایل نادیده می‌گیرد. هرگز این فایل‌ها را کامیت یا منتشر نکنید.

## اندروید

`android/build.sh` این دو فایل را از همین پوشه می‌خواند:

- `hamgam-release.jks`: keystore امضای APK
- `keystore.properties`: مقادیر `KEY_ALIAS`، `STORE_PASS` و `KEY_PASS`

```bash
mkdir -p keys
keytool -genkeypair -v -keystore keys/hamgam-release.jks -alias hamgam \
  -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Your Name, C=IR"
cat > keys/keystore.properties <<'EOT'
KEY_ALIAS=hamgam
STORE_PASS=...
KEY_PASS=...
EOT
chmod 600 keys/*
```

## ویندوز

لازم نیست دستی کاری بکنید. `windows/build.sh` در اولین اجرا گواهی امضای خودامضا (`hamgam-codesign.pfx`، `.key`، `.crt`) و `codesign.properties` را همین‌جا می‌سازد و نصب‌کننده را با `osslsigncode` امضا می‌کند.

## پشتیبان‌گیری

کلید امضای اندروید را جایی امن نگه دارید. اگر گم شود، نمی‌توانید به‌روزرسانی‌ای منتشر کنید که روی نسخهٔ نصب‌شده بنشیند.

## مسیر دیگر

برای استفاده از پوشهٔ دیگری: `KEYS=/path/to/keys android/build.sh`. جزئیات بیشتر در [ساخت از سورس](../docs/build-from-source.md).

</div>
