; Keep Tauri's native pages, update flags and app-data deletion guards.
!define MUI_WELCOMEPAGE_TITLE "Set up BeReal Studio"
!define MUI_WELCOMEPAGE_TEXT "Browse your BeReals, restore photo details and make recap videos on this PC.$\r$\n$\r$\nFinish any exports and close Studio before continuing.$\r$\n$\r$\nChoose Next to get started."
!define MUI_FINISHPAGE_TITLE "BeReal Studio is ready"
!define MUI_FINISHPAGE_TEXT "Open Studio to explore your archive. You can check for updates in Settings."
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Studio keeps your data for a future reinstall unless you select the box below. Archives and exports outside Studio's app data folders stay in place."
!define MUI_UNCONFIRMPAGE_TEXT_LOCATION "Remove Studio from"

; The native uninstaller owns deletion. Declining here removes only the app.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONEXCLAMATION "Permanently delete Studio data for this Windows account?$\r$\n$\r$\nThis includes settings, local libraries, downloaded models and cached files. Files saved inside these folders will also be deleted.$\r$\n$\r$\n$APPDATA\${BUNDLEID}$\r$\n$LOCALAPPDATA\${BUNDLEID}$\r$\n$\r$\nChoose No to uninstall Studio and keep your data." /SD IDNO IDYES studio_delete_confirmed
    StrCpy $DeleteAppDataCheckboxState 0
    studio_delete_confirmed:
  ${EndIf}
!macroend
