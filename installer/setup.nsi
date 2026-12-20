Unicode true
!include "LogicLib.nsh"
!include "nsDialogs.nsh"
!include "x64.nsh"
!include "WordFunc.nsh"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser"
!define CLIENT "Software\Clients\StartMenuInternet\NOIVARDBrowser"
!define URLCLASS "Software\Classes\NOIVARD.URL"
!define ROOT "$LOCALAPPDATA\Programs\NOIVARD Browser"
Name "NOIVARD Browser"
Caption "NOIVARD Studio   /   Browser  ${VERSION}"
BrandingText "NOIVARD Studio"
OutFile "../dist/NOIVARD-Setup.exe"
InstallDir "${ROOT}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
Icon "../assets/app.ico"
UninstallIcon "../assets/app.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "CompanyName" "NOIVARD Studio"
VIAddVersionKey "ProductName" "NOIVARD Browser"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "NOIVARD Browser Setup"
VIAddVersionKey "LegalCopyright" "NOIVARD Studio"
ShowInstDetails nevershow
InstallColors F5F5F8 18181C
LoadLanguageFile "${NSISDIR}/Contrib/Language files/Russian.nlf"
Var DesktopLink
Var Launch
Var Banner
Var Old
Var Dialog
Var Heading
Var Runtime
Page custom Welcome OptionsLeave
Page instfiles
Page custom Ready FinishLeave
UninstPage uninstConfirm
UninstPage instfiles
UninstallText "Удалить NOIVARD Browser и ярлыки? Ваш профиль, закладки и загрузки останутся на компьютере."
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Требуется 64-разрядная Windows." /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  StrCpy $INSTDIR "${ROOT}"
  ReadRegStr $Old HKCU "${KEY}" "DisplayVersion"
  ${If} $Old != ""
    ${VersionCompare} "$Old" "${VERSION}" $0
    ${If} $0 == 1
      MessageBox MB_ICONSTOP "Уже установлена более новая версия NOIVARD Browser." /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
  StrCpy $DesktopLink 0
  IfFileExists "$DESKTOP\NOIVARD Browser.lnk" 0 +2
  StrCpy $DesktopLink 1
  StrCpy $Launch 0
  InitPluginsDir
  File /oname=$PLUGINSDIR\banner.bmp "banner.bmp"
  CreateFont $Heading "Segoe UI" 13 600
FunctionEnd
Function Brand
  nsDialogs::Create 1018
  Pop $Dialog
  ${If} $Dialog == error
    Abort
  ${EndIf}
  SetCtlColors $Dialog F5F5F8 19191D
  ${NSD_CreateBitmap} 0 0 100% 46% ""
  Pop $0
  ${NSD_SetStretchedImage} $0 "$PLUGINSDIR\banner.bmp" $Banner
FunctionEnd
Function RuntimeLink
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
FunctionEnd
Function Welcome
  Call Brand
  ${If} $Old == ""
    StrCpy $1 "Установить NOIVARD Browser"
    StrCpy $2 "Установка для текущего пользователя без прав администратора."
  ${Else}
    StrCpy $1 "Обновить NOIVARD до ${VERSION}"
    StrCpy $2 "Версия $Old. Закройте все окна NOIVARD. Профиль сохранится."
  ${EndIf}
  ${NSD_CreateLabel} 4% 49% 94% 15% "$1"
  Pop $0
  SendMessage $0 ${WM_SETFONT} $Heading 1
  SetCtlColors $0 F5F5F8 19191D
  ${NSD_CreateLabel} 4% 65% 92% 13% "$2"
  Pop $0
  SetCtlColors $0 C8C8D0 19191D
  ${NSD_CreateCheckbox} 4% 81% 55% 13% "Ярлык на рабочем столе"
  Pop $0
  SetCtlColors $0 F5F5F8 19191D
  ${NSD_SetState} $0 $DesktopLink
  StrCpy $DesktopLink $0
  ${NSD_CreateLink} 62% 82% 37% 13% "Скачать WebView2"
  Pop $Runtime
  SetCtlColors $Runtime B4DFFF 19191D
  ${NSD_OnClick} $Runtime RuntimeLink
  nsDialogs::Show
  ${NSD_FreeBitmap} $Banner
FunctionEnd
Function OptionsLeave
  ${NSD_GetState} $DesktopLink $DesktopLink
FunctionEnd
Function Ready
  Call Brand
  ${NSD_CreateLabel} 4% 52% 92% 16% "NOIVARD Browser установлен"
  Pop $0
  SendMessage $0 ${WM_SETFONT} $Heading 1
  SetCtlColors $0 F5F5F8 19191D
  ${NSD_CreateLabel} 4% 69% 92% 12% "Версия ${VERSION}    /    Браузер доступен в меню «Пуск»."
  Pop $0
  SetCtlColors $0 C8C8D0 19191D
  ${NSD_CreateCheckbox} 4% 83% 90% 12% "Запустить NOIVARD Browser"
  Pop $Launch
  SetCtlColors $Launch F5F5F8 19191D
  ${NSD_Check} $Launch
  nsDialogs::Show
  ${NSD_FreeBitmap} $Banner
FunctionEnd
Function .onInstSuccess
  IfSilent end
  ${If} $Launch == 1
    Exec '"$INSTDIR\NOIVARD.exe"'
  ${EndIf}
  end:
FunctionEnd
Function FinishLeave
  ${NSD_GetState} $Launch $Launch
FunctionEnd
!macro RequireClosed
  retry:
  FindWindow $0 "NOIVARDWindow"
  ${If} $0 != 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Закройте все окна NOIVARD и нажмите «Повторить»." /SD IDCANCEL IDRETRY retry
    Abort
  ${EndIf}
!macroend
Section
  !insertmacro RequireClosed
  StrCpy $INSTDIR "${ROOT}"
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}/WebView2Loader.dll"
  File "${PAYLOAD}/LICENSE.txt"
  File "${PAYLOAD}/NOTICE.txt"
  File "${PAYLOAD}/ThirdParty.txt"
  File "../assets/AdAway.txt"
  File "${PAYLOAD}/NOIVARD.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "NOIVARD Browser"
  WriteRegStr HKCU "${KEY}" "Publisher" "NOIVARD Studio"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\NOIVARD.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ; Offer HTTP(S) handling in Windows Default apps. Only Windows can assign it.
  WriteRegStr HKCU "${CLIENT}" "" "NOIVARD Browser"
  WriteRegStr HKCU "${CLIENT}\DefaultIcon" "" '"$INSTDIR\NOIVARD.exe",0'
  WriteRegStr HKCU "${CLIENT}\shell\open\command" "" '"$INSTDIR\NOIVARD.exe"'
  WriteRegStr HKCU "${CLIENT}\Capabilities" "ApplicationName" "NOIVARD Browser"
  WriteRegStr HKCU "${CLIENT}\Capabilities" "ApplicationDescription" "NOIVARD Studio — браузер для Windows"
  WriteRegStr HKCU "${CLIENT}\Capabilities" "ApplicationIcon" '"$INSTDIR\NOIVARD.exe",0'
  WriteRegStr HKCU "${CLIENT}\Capabilities\URLAssociations" "http" "NOIVARD.URL"
  WriteRegStr HKCU "${CLIENT}\Capabilities\URLAssociations" "https" "NOIVARD.URL"
  WriteRegStr HKCU "${URLCLASS}" "" "NOIVARD Browser URL"
  WriteRegStr HKCU "${URLCLASS}" "URL Protocol" ""
  WriteRegStr HKCU "${URLCLASS}\DefaultIcon" "" '"$INSTDIR\NOIVARD.exe",0'
  WriteRegStr HKCU "${URLCLASS}\shell\open\command" "" '"$INSTDIR\NOIVARD.exe" "%1"'
  WriteRegStr HKCU "Software\RegisteredApplications" "NOIVARD Browser" "${CLIENT}\Capabilities"
  CreateShortcut "$SMPROGRAMS\NOIVARD Browser.lnk" "$INSTDIR\NOIVARD.exe"
  ${If} $DesktopLink == 1
    CreateShortcut "$DESKTOP\NOIVARD Browser.lnk" "$INSTDIR\NOIVARD.exe"
  ${Else}
    Delete "$DESKTOP\NOIVARD Browser.lnk"
  ${EndIf}
SectionEnd
Section "Uninstall"
  SetRegView 64
  StrCpy $INSTDIR "${ROOT}"
  !insertmacro RequireClosed
  Delete "$INSTDIR\NOIVARD.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\ThirdParty.txt"
  Delete "$INSTDIR\AdAway.txt"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\NOIVARD Browser.lnk"
  Delete "$DESKTOP\NOIVARD Browser.lnk"
  DeleteRegValue HKCU "Software\RegisteredApplications" "NOIVARD Browser"
  DeleteRegKey HKCU "${CLIENT}"
  DeleteRegKey HKCU "${URLCLASS}"
  DeleteRegKey HKCU "${KEY}"
  RMDir "$INSTDIR"
SectionEnd
