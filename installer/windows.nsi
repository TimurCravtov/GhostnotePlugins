; Windows installer for one plugin. scripts/package.mjs runs it with:
;   NAME, VERSION, SLUG   the plugin
;   BUNDLE                the finished "<NAME>.vst3" folder
;   OUTFILE               where to write the installer
; Needs only what comes with NSIS 3. Silent install: setup.exe /S

Unicode true
!include "MUI2.nsh"
!include "x64.nsh"

!define PUBLISHER "Ghostnote"
!define HOMEPAGE "https://github.com/TimurCravtov/GhostnotePlugins"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\GhostnotePlugins-${SLUG}"
!define BINARY "Contents\x86_64-win\${NAME}.vst3"

Name "${NAME}"
OutFile "${OUTFILE}"
; The VST3 standard has one folder that every host scans, so there is nothing to choose.
RequestExecutionLevel admin
SetCompressor /SOLID lzma
AllowSkipFiles off
BrandingText "${NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${NAME} installer"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Apache-2.0"

Var Vst3
Var Home

!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "${NAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "This installs ${NAME} as a VST3 plugin for every user of this computer.$\r$\n$\r$\nClose your DAW first. Afterwards, let it rescan its plugins if ${NAME} does not show up by itself.$\r$\n$\r$\nIt goes into the folder that every VST3 host reads:$\r$\n$COMMONFILES64\VST3"
!define MUI_FINISHPAGE_TITLE "${NAME} is installed"
!define MUI_FINISHPAGE_TEXT "Open your DAW and add ${NAME} to a track. To remove it later, use Installed apps in Windows Settings."
!insertmacro MUI_PAGE_WELCOME
!define MUI_LICENSEPAGE_TEXT_BOTTOM "Free to use, also in music you sell. Keep the attribution when you pass the plugin or its code on."
!define MUI_LICENSEPAGE_BUTTON "&Next >"
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro Folders
  SetRegView 64
  SetShellVarContext all
  StrCpy $Vst3 "$COMMONFILES64\VST3\${NAME}.vst3"
  StrCpy $Home "$PROGRAMFILES64\Ghostnote Plugins\${NAME}"
!macroend

; Windows locks a plugin that is loaded, and half-replaced files would be worse than none.
!macro WaitUntilFree
  retry:
  IfFileExists "$Vst3\${BINARY}" 0 free
  ClearErrors
  FileOpen $0 "$Vst3\${BINARY}" a
  IfErrors 0 close
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} is in use. Close your DAW, then try again." /SD IDCANCEL IDRETRY retry
  SetErrorLevel 3
  Quit
  close:
  FileClose $0
  free:
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "${NAME} needs 64-bit Windows." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  !insertmacro Folders
FunctionEnd

Function un.onInit
  !insertmacro Folders
FunctionEnd

Section "Install"
  !insertmacro WaitUntilFree
  RMDir /r "$Vst3"
  SetOutPath "$Vst3"
  File /r "${BUNDLE}/*.*"

  SetOutPath "$Home"
  WriteUninstaller "$Home\Uninstall.exe"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "URLInfoAbout" "${HOMEPAGE}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayIcon" "$Home\Uninstall.exe"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "InstallLocation" "$Vst3"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" '"$Home\Uninstall.exe"'
  WriteRegStr HKLM "${UNINSTALL_KEY}" "QuietUninstallString" '"$Home\Uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Section "Uninstall"
  !insertmacro WaitUntilFree
  RMDir /r "$Vst3"
  Delete "$Home\Uninstall.exe"
  RMDir "$Home"
  ; Only goes away with the last Ghostnote plugin.
  RMDir "$PROGRAMFILES64\Ghostnote Plugins"
  DeleteRegKey HKLM "${UNINSTALL_KEY}"
SectionEnd
