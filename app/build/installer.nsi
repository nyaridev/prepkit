; The Windows installer: installs PrepKit and its CLI for this user only and offers "Start PrepKit with Windows" on its
; first page. It only hands that choice to the app, which saves it as its preference and owns the start entry
; (app/src/system/start.rs).
;
; Build it with `build.bat`, or:
;   makensis /DVERSION=1.0.0 /DPROGRAM=<prepkit.exe> /DCLI=<prepkit-cli.exe> /DOUTPUT=<setup.exe> installer.nsi
; For a try beside an installed copy, also: /DNAME="PrepKit Test" /DID=<id> /DENTRY=<id>, with a program built with
; PREPKIT_TEST_ID=<id>.
;
; /S installs without a window. /UPDATE is how the app updates itself: it waits for the running copy to quit, and opens
; the new one at the end.

Unicode true
SetCompressor /SOLID lzma
ManifestDPIAware true
RequestExecutionLevel user

!include MUI2.nsh
!include LogicLib.nsh
!include nsDialogs.nsh
!include FileFunc.nsh

!define /ifndef NAME "PrepKit"
!define /ifndef ID "com.nyaridev.prepkit"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${ID}"
; The app's data folder and the file where the choice waits, which the app takes once.
!define DATA "$APPDATA\${ID}"
!define CHOICE "start-with-system"
; Where Windows keeps what starts with it; the entry has the name the app gives it.
!define /ifndef ENTRY "${NAME}"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define RUN_APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"
BrandingText "${NAME} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${NAME} setup"
VIAddVersionKey "LegalCopyright" "© 2026 nyaridev"

Var Updating
Var StartBox
; Empty until the page shows: updates and silent installs skip it, and hand nothing over.
Var Start

!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_WELCOMEPAGE_TEXT "This installs ${NAME} ${VERSION} for you, without asking for an administrator.$\r$\n$\r$\nOver an older version, your settings stay as they are."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW WelcomeShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE WelcomeLeave
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${NAME}.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Waits until the program can be replaced: while it runs, Windows keeps its file from being opened for writing. An
; update gives it time to quit; a person is asked to.
!macro WaitForQuit
  StrCpy $1 0
  ${While} ${FileExists} "$INSTDIR\${NAME}.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\${NAME}.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${Break}
    ${EndIf}
    ${If} $1 < 80
    ${AndIf} ${Silent}
      IntOp $1 $1 + 1
      Sleep 250
    ${ElseIf} ${Silent}
      SetErrorLevel 2
      Quit
    ${Else}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} is running. Quit it from its tray icon's menu, then click Retry." IDRETRY +2
      Quit
    ${EndIf}
  ${EndWhile}
!macroend

; Clears the CLI's place. A script may be using it, which can take minutes: Windows lets a running program be renamed, so
; it finishes under another name, and the next install takes that file away.
!macro ClearCli
  Delete "$INSTDIR\prepkit-cli.old.exe"
  Delete "$INSTDIR\prepkit-cli.exe"
  ${If} ${FileExists} "$INSTDIR\prepkit-cli.exe"
    Rename "$INSTDIR\prepkit-cli.exe" "$INSTDIR\prepkit-cli.old.exe"
  ${EndIf}
!macroend

Function .onInit
  ClearErrors
  ${GetParameters} $0
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Updating "1"
  ${EndIf}
FunctionEnd

; The first page: the box under its text. Off on a new PC, as the app's own setting is; over an installed copy it shows
; what's set now.
Function WelcomeShow
  ${If} $Start == ""
    StrCpy $Start ${BST_UNCHECKED}
    ReadRegStr $0 HKCU "${RUN}" "${ENTRY}"
    ${If} $0 != ""
      StrCpy $Start ${BST_CHECKED}
    ${EndIf}
  ${EndIf}
  ${NSD_CreateCheckbox} 120u 178u 195u 12u "Start ${NAME} with Windows"
  Pop $StartBox
  SetCtlColors $StartBox "" "FFFFFF"
  ${NSD_SetState} $StartBox $Start
FunctionEnd

Function WelcomeLeave
  ${NSD_GetState} $StartBox $Start
FunctionEnd

Section
  !insertmacro WaitForQuit
  SetOutPath "$INSTDIR"
  File "/oname=${NAME}.exe" "${PROGRAM}"
  !insertmacro ClearCli
  ; Should its place still be taken, the older CLI stays, and the app is installed all the same.
  SetOverwrite try
  File "/oname=prepkit-cli.exe" "${CLI}"
  SetOverwrite on
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Only in the Start menu. It gets no app id, as Rune gives the window none on Windows: both go by the program's path, so
  ; a pinned one and the running app are one taskbar button.
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${NAME}.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\${NAME}.exe"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "nyaridev"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0

  ${If} $Start != ""
    CreateDirectory "${DATA}"
    FileOpen $R9 "${DATA}\${CHOICE}" w
    ${If} $Start == ${BST_CHECKED}
      FileWrite $R9 "1"
    ${Else}
      FileWrite $R9 "0"
    ${EndIf}
    FileClose $R9
  ${EndIf}

  ${If} $Updating == "1"
    Exec '"$INSTDIR\${NAME}.exe"'
  ${EndIf}
SectionEnd

; Leaves the settings, and an ffmpeg PrepKit installed, which other tools may use.
Section Uninstall
  !insertmacro WaitForQuit
  Delete "$INSTDIR\${NAME}.exe"
  !insertmacro ClearCli
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
  DeleteRegValue HKCU "${RUN}" "${ENTRY}"
  DeleteRegValue HKCU "${RUN_APPROVED}" "${ENTRY}"
SectionEnd
