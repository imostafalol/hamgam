; Hamgam for Windows - per-user installer (no admin needed).
Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!ifndef SRC
  !define SRC "..\dist\win"
!endif

!include "MUI2.nsh"

Name "همگام"
Caption "نصب همگام"
OutFile "..\dist\Hamgam-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Hamgam"
InstallDirRegKey HKCU "Software\Hamgam" "InstallDir"
BrandingText "همگام"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Hamgam"
VIAddVersionKey "FileDescription" "Hamgam installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "Hamgam"
VIAddVersionKey "LegalCopyright" "MIT"

!define MUI_ICON "..\crates\desktop\res\hamgam.ico"
!define MUI_UNICON "..\crates\desktop\res\hamgam.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Hamgam.exe"
!define MUI_FINISHPAGE_RUN_TEXT "اجرای همگام"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Farsi"

Section "Hamgam" SecMain
  ; Close a running copy so files can be replaced on update.
  nsExec::Exec 'taskkill /IM Hamgam.exe /F'
  Sleep 400
  SetOutPath "$INSTDIR"
  File "${SRC}\Hamgam.exe"
  File "${SRC}\LICENSES.txt"
  File "${SRC}\WebView2Loader.dll"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateShortCut "$SMPROGRAMS\همگام.lnk" "$INSTDIR\Hamgam.exe"
  WriteRegStr HKCU "Software\Hamgam" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Hamgam" '"$INSTDIR\Hamgam.exe" --hidden'

  ; Let the phone reach us on the hotspot (private network) without a prompt.
  ; Needs admin; silently skipped otherwise - Windows then asks on first run.
  nsExec::Exec 'netsh advfirewall firewall add rule name="Hamgam" dir=in action=allow program="$INSTDIR\Hamgam.exe" profile=private,public'

  !define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\Hamgam"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "همگام (Hamgam)"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Hamgam"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\Hamgam.exe"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /IM Hamgam.exe /F'
  Sleep 400
  Delete "$INSTDIR\Hamgam.exe"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\همگام.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Hamgam"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\Hamgam.Desktop"
  DeleteRegKey HKCU "Software\Hamgam"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Hamgam"
  ; Pairing keys and caches in %APPDATA%\Hamgam are kept on purpose (re-install keeps the pairing).
SectionEnd
