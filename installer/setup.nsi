Unicode true
!include "LogicLib.nsh"
!addplugindir /x86-unicode "${PAYLOAD}"
!include "x64.nsh"
!include "WordFunc.nsh"
!include "FileFunc.nsh"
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
ManifestDPIAwareness PerMonitorV2,PerMonitor
Icon "../assets/app.ico"
UninstallIcon "../assets/app.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "CompanyName" "NOIVARD Studio"
VIAddVersionKey "ProductName" "NOIVARD Browser"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "NOIVARD Browser Setup"
VIAddVersionKey "LegalCopyright" "NOIVARD Studio"
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow
AllowSkipFiles off
LoadLanguageFile "${NSISDIR}/Contrib/Language files/Russian.nlf"
Var DesktopLink
Var Launch
Var Old
Var Interactive
Var FirstRun
Var Theme
Var TempExe
Var UpdatePID

; /S bypasses the window completely. In interactive mode only the native
; plug-in owns a window. Keep it loaded until the UI thread has finished.
!macro Init mode
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Требуется 64-разрядная Windows." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  ; The process owns this handle for its lifetime, including the final page.
  System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\NOIVARDBrowserSetup") p.r1 ?e'
  Pop $0
  ${If} $1 == 0
  ${OrIf} $0 == 183
    MessageBox MB_ICONEXCLAMATION "Установщик NOIVARD уже запущен или недоступен." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  SetRegView 64
  StrCpy $INSTDIR "${ROOT}"
  ReadRegStr $Old HKCU "${KEY}" "DisplayVersion"
  ${If} $Old != ""
    ${VersionCompare} "$Old" "${VERSION}" $0
    ${If} $0 == 1
      MessageBox MB_ICONSTOP "Уже установлена более новая версия NOIVARD Browser." /SD IDOK
      SetErrorLevel 2
      Abort
    ${EndIf}
  ${EndIf}
  StrCpy $Interactive 0
  StrCpy $Launch 0
  StrCpy $DesktopLink 0
  StrCpy $FirstRun 0
  ${If} ${FileExists} "$DESKTOP\NOIVARD Browser.lnk"
    StrCpy $DesktopLink 1
  ${EndIf}
  ${IfNot} ${Silent}
    SetSilent silent
    !if "${mode}" == "install"
      ${If} $Old == ""
      ${AndIfNot} ${FileExists} "$LOCALAPPDATA\NOIVARD Studio\Browser\profile.txt"
      ${AndIfNot} ${FileExists} "$LOCALAPPDATA\NOIVARD Studio\Browser\preferences.json"
      ${AndIfNot} ${FileExists} "$LOCALAPPDATA\ValeBrowser\profile.txt"
      ${AndIfNot} ${FileExists} "$LOCALAPPDATA\ValeBrowser\preferences.json"
        StrCpy $FirstRun 1
      ${EndIf}
    !endif
    ClearErrors
    Noivard::Begin /NOUNLOAD "${mode}" "${VERSION}" "$Old" "$DesktopLink" "$INSTDIR" "$FirstRun"
    StrCpy $DesktopLink ""
    Pop $DesktopLink
    Pop $Theme
    ${If} $DesktopLink == "cancel"
      SetErrorLevel 1
      Abort
    ${EndIf}
    ${If} $DesktopLink == "1"
    ${OrIf} $DesktopLink == "0"
      StrCpy $Interactive 1
    ${Else}
      MessageBox MB_ICONSTOP "Не удалось открыть окно установки NOIVARD."
      SetErrorLevel 2
      Abort
    ${EndIf}
  ${EndIf}
  ClearErrors
!macroend

Function .onInit
  !insertmacro Init install
  ; Normal /S installation must not auto-start anything. Only a confirmed
  ; browser update supplies a parent PID. Never accept a command or path.
  StrCpy $UpdatePID 0
  ${If} $Interactive == 0
    ${GetParameters} $0
    ${GetOptions} "$0" "/NOIVARDUPDATE=" $1
    ${IfNot} ${Errors}
      IntOp $UpdatePID $1 + 0
      ${If} $UpdatePID != 0
        System::Call 'kernel32::OpenProcess(i 0x100000, i 0, i $UpdatePID) p.r2'
        ${If} $2 == 0
          SetErrorLevel 2
          Abort
        ${EndIf}
        System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\NOIVARD.Restart.$UpdatePID") p.r3'
        ${If} $3 == 0
          SetErrorLevel 2
          Abort
        ${EndIf}
        System::Call 'kernel32::SetEvent(p r3) i.r4'
        System::Call 'kernel32::CloseHandle(p r3)'
        ${If} $4 == 0
          SetErrorLevel 2
          Abort
        ${EndIf}
        ${If} $2 != 0
          System::Call 'kernel32::WaitForSingleObject(p r2, i 30000) i.r3'
          System::Call 'kernel32::CloseHandle(p r2)'
          ${If} $3 != 0
            SetErrorLevel 2
            Abort
          ${EndIf}
        ${EndIf}
        ; Other windows may still be releasing their WebView2 controllers.
        StrCpy $3 100
        wait_windows:
          Sleep 100
          FindWindow $2 "NOIVARDWindow"
          StrCmp $2 0 windows_closed
          IntOp $3 $3 - 1
          IntCmp $3 0 windows_closed windows_closed wait_windows
        windows_closed:
      ${EndIf}
    ${EndIf}
    ClearErrors
  ${EndIf}
FunctionEnd
Function un.onInit
  !insertmacro Init remove
FunctionEnd

!macro Step number
  ${If} $Interactive == 1
    Noivard::Step /NOUNLOAD "${number}"
  ${EndIf}
  ClearErrors
!macroend
!macro Finish result
  ${If} $Interactive == 1
    StrCpy $Interactive 0
    Noivard::Finish /NOUNLOAD "${result}"
    Pop $Launch
  ${EndIf}
!macroend
!macro Failed
  !insertmacro Finish error
  SetErrorLevel 2
!macroend
; Also handle automatic aborts from NSIS, e.g. extraction failures.
Function .onInstFailed
  ${If} $TempExe != ""
    Delete "$TempExe"
  ${EndIf}
  !insertmacro Failed
  ${If} $UpdatePID != 0
    Exec '"$INSTDIR\NOIVARD.exe" --after-update=$UpdatePID --update-failed'
    MessageBox MB_ICONEXCLAMATION "Не удалось обновить NOIVARD. Повторите проверку в разделе «О браузере»."
  ${EndIf}
FunctionEnd
Function un.onUninstFailed
  !insertmacro Failed
FunctionEnd

Section
  ; Recheck after confirmation, including silent installs.
  FindWindow $0 "NOIVARDWindow"
  StrCmp $0 0 0 failed
  !insertmacro Step 1
  SetOutPath "$INSTDIR"
  IfErrors failed
  ; Extract beside the target and replace only a fully written executable.
  GetTempFileName $TempExe "$INSTDIR"
  IfErrors failed
  File "/oname=$TempExe" "${PAYLOAD}/NOIVARD.exe"
  File "${PAYLOAD}/WebView2Loader.dll"
  File "${PAYLOAD}/LICENSE.txt"
  File "${PAYLOAD}/NOTICE.txt"
  File "${PAYLOAD}/ThirdParty.txt"
  File "../assets/AdAway.txt"
  SetOutPath "$INSTDIR\filters"
  File "../assets/filters/*.txt"
  SetOutPath "$INSTDIR"
  IfErrors failed
  System::Call 'kernel32::MoveFileExW(w "$TempExe", w "$INSTDIR\NOIVARD.exe", i 1) i.r0'
  StrCmp $0 1 0 failed
  StrCpy $TempExe ""
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  IfErrors failed

  !insertmacro Step 2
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
  IfErrors failed

  !insertmacro Step 3
  CreateShortcut "$SMPROGRAMS\NOIVARD Browser.lnk" "$INSTDIR\NOIVARD.exe"
  ${If} $DesktopLink == 1
    CreateShortcut "$DESKTOP\NOIVARD Browser.lnk" "$INSTDIR\NOIVARD.exe"
  ${ElseIf} $Interactive == 1
  ${AndIf} $Old != ""
  ${AndIf} ${FileExists} "$DESKTOP\NOIVARD Browser.lnk"
    Delete "$DESKTOP\NOIVARD Browser.lnk"
  ${EndIf}
  IfErrors failed
  ${If} $FirstRun == 1
    ${If} $Theme == "mono"
    ${OrIf} $Theme == "ice"
    ${OrIf} $Theme == "ember"
      FileOpen $0 "$INSTDIR\initial-theme.txt" w
      IfErrors failed
      FileWrite $0 "$Theme"
      FileClose $0
      IfErrors failed
    ${EndIf}
  ${EndIf}
  !insertmacro Finish ok
  ${If} $UpdatePID != 0
    ClearErrors
    Exec '"$INSTDIR\NOIVARD.exe" --after-update=$UpdatePID'
    ${If} ${Errors}
      MessageBox MB_ICONEXCLAMATION "Обновление установлено. Откройте NOIVARD через меню «Пуск»."
    ${EndIf}
  ${ElseIf} $Launch == 1
    ClearErrors
    Exec '"$INSTDIR\NOIVARD.exe"'
    ${If} ${Errors}
      MessageBox MB_ICONEXCLAMATION "Не удалось запустить NOIVARD. Откройте браузер через меню «Пуск»."
    ${EndIf}
  ${EndIf}
  Goto done
  failed:
    !insertmacro Failed
    Abort
  done:
SectionEnd

Section "Uninstall"
  FindWindow $0 "NOIVARDWindow"
  StrCmp $0 0 0 failed
  !insertmacro Step 1
  Delete "$INSTDIR\NOIVARD.exe"
  IfErrors failed
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\ThirdParty.txt"
  Delete "$INSTDIR\AdAway.txt"
  Delete "$INSTDIR\filters\easylist.txt"
  Delete "$INSTDIR\filters\easyprivacy.txt"
  Delete "$INSTDIR\filters\CC-BY-SA-3.0.txt"
  Delete "$INSTDIR\filters\GPL-3.0.txt"
  Delete "$INSTDIR\filters\README.txt"
  Delete "$INSTDIR\filters\SHA256SUMS.txt"
  RMDir "$INSTDIR\filters"
  ${If} ${FileExists} "$INSTDIR\initial-theme.txt"
    Delete "$INSTDIR\initial-theme.txt"
  ${EndIf}
  Delete "$INSTDIR\Uninstall.exe"
  IfErrors failed
  !insertmacro Step 2
  DeleteRegValue HKCU "Software\RegisteredApplications" "NOIVARD Browser"
  DeleteRegKey HKCU "${CLIENT}"
  DeleteRegKey HKCU "${URLCLASS}"
  DeleteRegKey HKCU "${KEY}"
  IfErrors failed
  !insertmacro Step 3
  Delete "$SMPROGRAMS\NOIVARD Browser.lnk"
  ${If} ${FileExists} "$DESKTOP\NOIVARD Browser.lnk"
    Delete "$DESKTOP\NOIVARD Browser.lnk"
  ${EndIf}
  IfErrors failed
  ; Do not recursively remove the program directory or touch the profile.
  RMDir "$INSTDIR"
  !insertmacro Finish ok
  Goto done
  failed:
    !insertmacro Failed
    Abort
  done:
SectionEnd
