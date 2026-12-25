Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\lark-bridge"
!define WVKEY "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define BUILD "../src-tauri/target/x86_64-pc-windows-gnu/release"
!define MUI_ICON "../src-tauri/icons/icon.ico"
Name "Larky 0.9.12"
OutFile "../artifacts/Larky 0.9.12 Windows x64 Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\lark-bridge"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Larky.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
; The Tauri single-instance window remains alive while the UI is hidden.
; Probe existing binaries without writing to them, including during shutdown.
!macro CheckIdleFile name
 ${If} ${FileExists} "$INSTDIR\${name}"
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\${name}", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r0'
  StrCmp $0 -1 busy
  System::Call 'kernel32::CloseHandle(p r0)'
 ${EndIf}
!macroend
!macro RequireStopped
 check_running:
 FindWindow $0 "local.larkbridge.desktop-sic" "local.larkbridge.desktop-siw"
 StrCmp $0 0 +2
 Goto busy
 !insertmacro CheckIdleFile "lark-bridge.exe"
 !insertmacro CheckIdleFile "Lark Bridge.exe"
 !insertmacro CheckIdleFile "Larky.exe"
 !insertmacro CheckIdleFile "WebView2Loader.dll"
 Goto idle
 busy:
 IfSilent cancel
 MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "请在系统托盘中选择「退出 Larky」（旧版为 Lark Bridge），再点「重试」。关闭窗口后程序仍会在后台运行。若已退出，请检查安装目录是否可写。" IDRETRY check_running
 cancel:
 SetErrorLevel 32
 Abort
 idle:
!macroend
Function .onInit
 ${IfNot} ${RunningX64}
  MessageBox MB_OK "需要 64 位 Windows。"
  Abort
 ${EndIf}
 SetRegView 32
 ReadRegStr $0 HKLM "${WVKEY}" "pv"
 ${If} $0 == ""
 ${OrIf} $0 == "0.0.0.0"
  ReadRegStr $0 HKCU "${WVKEY}" "pv"
 ${EndIf}
 ${If} $0 == ""
 ${OrIf} $0 == "0.0.0.0"
  MessageBox MB_YESNO "未检测到 Microsoft Edge WebView2 Runtime。是否打开微软官方下载页面？安装运行时后请再次启动此安装包。" IDNO done
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  done:
  Abort
 ${EndIf}
FunctionEnd
Section
 !insertmacro RequireStopped
 SetShellVarContext current
 SetOutPath "$INSTDIR"
 File "/oname=Larky.exe" "${BUILD}/larky.exe"
 File "${BUILD}/WebView2Loader.dll"
 File "../THIRD_PARTY.md"
 File "../docs/04-pilot.md"
 File "../docs/guide.pdf"
 Delete "$SMPROGRAMS\lark-bridge.lnk"
 Delete "$SMPROGRAMS\lark-bridge 使用说明.lnk"
 ; Keep the existing installation folder and migrate only enabled login items.
 Delete "$SMPROGRAMS\Lark Bridge.lnk"
 Delete "$SMPROGRAMS\Lark Bridge 使用说明.lnk"
 ReadRegStr $1 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "lark-bridge"
 ReadRegStr $2 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lark Bridge"
 ${If} $1 != ""
 ${OrIf} $2 != ""
   WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Larky" '"$INSTDIR\Larky.exe" --background'
   DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "lark-bridge"
   DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lark Bridge"
 ${EndIf}
 Delete "$INSTDIR\Lark Bridge.exe"
 Delete "$INSTDIR\lark-bridge.exe"
 CreateShortcut "$SMPROGRAMS\Larky 使用说明.lnk" "$INSTDIR\guide.pdf"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\Larky.lnk" "$INSTDIR\Larky.exe"
 WriteRegStr HKCU "${UNKEY}" "DisplayName" "Larky"
 WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "0.9.12"
 WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Larky.exe"
SectionEnd
Section "Uninstall"
 !insertmacro RequireStopped
 SetShellVarContext current
 Delete "$SMPROGRAMS\Larky.lnk"
 Delete "$SMPROGRAMS\Larky 使用说明.lnk"
 DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Larky"
 Delete "$SMPROGRAMS\lark-bridge.lnk"
 Delete "$INSTDIR\Larky.exe"
 Delete "$INSTDIR\WebView2Loader.dll"
 Delete "$INSTDIR\THIRD_PARTY.md"
 Delete "$INSTDIR\04-pilot.md"
 Delete "$INSTDIR\guide.pdf"
 Delete "$SMPROGRAMS\lark-bridge 使用说明.lnk"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
 DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "lark-bridge"
 DeleteRegKey HKCU "${UNKEY}"
SectionEnd
