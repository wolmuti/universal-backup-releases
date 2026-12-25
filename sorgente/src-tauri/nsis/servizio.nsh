; Il servizio tiene aperto il programma: va fermato prima di sostituirlo e riavviato dopo.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --servizio-ferma'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --servizio-ripristina'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --servizio-ferma'
  Pop $0
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$SYSDIR\sc.exe" delete UniversalBackup'
    Pop $0
  ${EndIf}
!macroend
