; Installateur NSIS optionnel pour BlocNote (Windows x64).
; Build : makensis packaging/windows/blocnote.nsi   (après cargo build --release --target x86_64-pc-windows-msvc)
!define APPNAME "BlocNote"
!define APPVERSION "0.1.0"

Name "${APPNAME} ${APPVERSION}"
OutFile "dist\blocnote-setup-x64.exe"
InstallDir "$PROGRAMFILES64\BlocNote"
RequestExecutionLevel admin

Section "Install"
  SetOutPath $INSTDIR
  File "target\x86_64-pc-windows-msvc\release\blocnote.exe"
  CreateDirectory "$SMPROGRAMS\BlocNote"
  CreateShortcut "$SMPROGRAMS\BlocNote\BlocNote.lnk" "$INSTDIR\blocnote.exe"
  CreateShortcut "$DESKTOP\BlocNote.lnk" "$INSTDIR\blocnote.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\blocnote.exe"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$SMPROGRAMS\BlocNote\BlocNote.lnk"
  RMDir "$SMPROGRAMS\BlocNote"
  Delete "$DESKTOP\BlocNote.lnk"
  RMDir "$INSTDIR"
SectionEnd
