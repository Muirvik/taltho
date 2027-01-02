Unicode True
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define APPNAME "Smidvi"
!ifndef VERSION
  !define VERSION "0.11.1"
!endif

Name "Smidvi"
OutFile "SmidviSetup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\Smidvi"
InstallDirRegKey HKCU "Software\Smidvi" "InstallDir"
BrandingText "Smidvi"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Dutch.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\German.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\French.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Spanish.nlf"
LangString CloseFirst ${LANG_ENGLISH} "Close Smidvi and try again."
LangString CloseFirst ${LANG_DUTCH} "Sluit Smidvi en probeer opnieuw."
LangString CloseFirst ${LANG_GERMAN} "Schließe Smidvi und versuche es erneut."
LangString CloseFirst ${LANG_FRENCH} "Fermez Smidvi et réessayez."
LangString CloseFirst ${LANG_SPANISH} "Cierra Smidvi y vuelve a intentarlo."
LangString WebDownload ${LANG_ENGLISH} "Downloading Microsoft WebView2..."
LangString WebDownload ${LANG_DUTCH} "Microsoft WebView2 wordt opgehaald..."
LangString WebDownload ${LANG_GERMAN} "Microsoft WebView2 wird heruntergeladen..."
LangString WebDownload ${LANG_FRENCH} "Téléchargement de Microsoft WebView2..."
LangString WebDownload ${LANG_SPANISH} "Descargando Microsoft WebView2..."
LangString WebFinish ${LANG_ENGLISH} "WebView2 setup finished ($3)."
LangString WebFinish ${LANG_DUTCH} "WebView2-installatie afgerond ($3)."
LangString WebFinish ${LANG_GERMAN} "WebView2-Installation beendet ($3)."
LangString WebFinish ${LANG_FRENCH} "Installation de WebView2 terminée ($3)."
LangString WebFinish ${LANG_SPANISH} "Instalación de WebView2 finalizada ($3)."
LangString un.Erase ${LANG_ENGLISH} "Also remove Smidvi data (chats, settings and local server)? Choose No to keep it."
LangString un.Erase ${LANG_DUTCH} "Verwijder ook de Smidvi-gegevens (gesprekken, instellingen en lokale server)? Kies Nee om ze te bewaren."
LangString un.Erase ${LANG_GERMAN} "Auch Smidvi-Daten löschen (Chats, Einstellungen und lokaler Server)? Wähle Nein, um sie zu behalten."
LangString un.Erase ${LANG_FRENCH} "Supprimer aussi les données de Smidvi (conversations, paramètres et serveur local) ? Choisissez Non pour les conserver."
LangString un.Erase ${LANG_SPANISH} "¿Eliminar también los datos de Smidvi (chats, ajustes y servidor local)? Elige No para conservarlos."

LangString un.CloseFirst ${LANG_ENGLISH} "Close Smidvi and try again."
LangString un.CloseFirst ${LANG_DUTCH} "Sluit Smidvi en probeer opnieuw."
LangString un.CloseFirst ${LANG_GERMAN} "Schließe Smidvi und versuche es erneut."
LangString un.CloseFirst ${LANG_FRENCH} "Fermez Smidvi et réessayez."
LangString un.CloseFirst ${LANG_SPANISH} "Cierra Smidvi y vuelve a intentarlo."
!macro StopInstalledSmidvi PREFIX
  InitPluginsDir
  File /oname=$PLUGINSDIR\stop-smidvi.ps1 "stop-smidvi.ps1"
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "$PLUGINSDIR\stop-smidvi.ps1" "$INSTDIR"'
  Pop $0
  StrCmp $0 "0" +2
  Abort "$(${PREFIX}CloseFirst)"
!macroend

Section "Smidvi" SecMain
  SetShellVarContext current
  !insertmacro StopInstalledSmidvi ""
  RMDir /r "$INSTDIR\web"
  SetOutPath "$INSTDIR"
  File /r "payload\*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Smidvi"
  CreateShortcut "$SMPROGRAMS\Smidvi\Smidvi.lnk" "$INSTDIR\smidvi-desktop.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\Smidvi\Uninstall Smidvi.lnk" "$INSTDIR\uninstall.exe"
  nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\set_aumid.ps1" -ShortcutPath "$SMPROGRAMS\Smidvi\Smidvi.lnk" -AppId "com.smidvi.desktop"'

  WriteRegStr HKCU "Software\Smidvi" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Smidvi" "Version" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "DisplayName" "Smidvi"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "Publisher" "Smidvi"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi" "NoRepair" 1
  SetRegView 64
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ReadRegStr $1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ReadRegStr $2 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" 0 webview_ok
  StrCmp $1 "" 0 webview_ok
  StrCmp $2 "" 0 webview_ok
  DetailPrint "$(WebDownload)"
  ExecWait '"$INSTDIR\MicrosoftEdgeWebView2Setup.exe" /silent /install' $3
  DetailPrint "$(WebFinish)"
webview_ok:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  !insertmacro StopInstalledSmidvi "un."
  Delete "$SMPROGRAMS\Smidvi\Smidvi.lnk"
  Delete "$SMPROGRAMS\Smidvi\Uninstall Smidvi.lnk"
  RMDir "$SMPROGRAMS\Smidvi"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smidvi"
  DeleteRegKey HKCU "Software\Smidvi"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Smidvi"
  IfSilent keep_data
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(un.Erase)" IDNO keep_data
  RMDir /r "$LOCALAPPDATA\Smidvi"
  RMDir /r "$APPDATA\smidvi-desktop"
  ; Browser data of the app window, including the login cookie.
  RMDir /r "$LOCALAPPDATA\com.smidvi.desktop"
keep_data:
  Delete "$INSTDIR\smidvi-desktop.exe"
  Delete "$INSTDIR\smidvi.exe"
  Delete "$INSTDIR\MicrosoftEdgeWebView2Setup.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\set_aumid.ps1"
  Delete "$INSTDIR\build.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\web"
  RMDir "$INSTDIR"
SectionEnd
