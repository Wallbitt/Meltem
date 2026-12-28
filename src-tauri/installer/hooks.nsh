; Closes the app before the installer's own check looks whether it's open. That check gives up if Windows says that not
; everyone who uses the file could be closed, and sometimes that's Windows itself: on an Arm processor its service
; "XtaCache" reads each new program for a while, and an antivirus can do the same. The app is closed by then.
; Whoever is left gets some time to finish. Nothing is said here if that isn't enough: the installer's check does.
!macro CloseAndWait path exe name
  !define CLOSE_ID ${__LINE__}

  Push $0
  Push $1
  Push $2
  !insertmacro IsInUse "${path}"
  ${If} $0 == 1
    nsis_tauri_utils::FindProcess "${exe}"
    Pop $1
    ${If} $1 == 0
      ${IfNot} ${Silent}
      ${AndIf} $PassiveMode != 1
        nsis_tauri_utils::StrReplace "$(appRunningOkKill)" "{{product_name}}" "${name}"
        Pop $1
        MessageBox MB_OKCANCEL "$1" IDOK close_${CLOSE_ID}
        nsis_tauri_utils::StrReplace "$(appRunning)" "{{product_name}}" "${name}"
        Pop $1
        Abort $1
        close_${CLOSE_ID}:
      ${EndIf}
      !insertmacro RestartManager_StartSession $2
      ${If} $2 != ""
        !insertmacro RestartManager_RegisterFile $2 "${path}"
        System::Call 'RSTRTMGR::RmShutdown(i $2, i ${RmForceShutdown}, p 0) i .r1'
        !insertmacro RestartManager_EndSession $2
        ; Without administrator rights Windows may close nobody because of its own service.
        ${If} $1 <> 0
          nsis_tauri_utils::KillProcessCurrentUser "${exe}"
          Pop $1
        ${EndIf}
      ${EndIf}
    ${EndIf}
    ; Up to 15 seconds.
    ${For} $2 1 60
      !insertmacro IsInUse "${path}"
      ${IfThen} $0 == 0 ${|} ${ExitFor} ${|}
      Sleep 250
    ${Next}
  ${EndIf}
  Pop $2
  Pop $1
  Pop $0

  !undef CLOSE_ID
!macroend

; Puts 1 in $0 if somebody uses the file, otherwise 0. Changes $1.
!macro IsInUse path
  !insertmacro RestartManager_StartSession $1
  StrCpy $0 0
  ${If} $1 != ""
    !insertmacro RestartManager_RegisterFile $1 "${path}"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmGetList(i $1, *i, *i 0, p 0, *i) i .r0'
    ${EndIf}
    !insertmacro RestartManager_EndSession $1
    ; There's more to say than fits into nothing, so there's somebody.
    ${If} $0 = 234
      StrCpy $0 1
    ${Else}
      StrCpy $0 0
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CloseAndWait "$INSTDIR\${MAINBINARYNAME}.exe" "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
!macroend

; Version 0.1 was called "Spare Room", so Windows takes Meltem for another program.
; This removes the old one first, with its own uninstaller. Its settings and history stay: Meltem uses them.

Var OldDir
Var OldCheck

!macro NSIS_HOOK_PREINSTALL
  !define OLDKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Spare Room"

  ; Only ours, not another program that happens to have the name.
  ReadRegStr $OldCheck HKCU "${OLDKEY}" "Publisher"
  ${If} $OldCheck == "spareroom"
    ReadRegStr $OldCheck HKCU "${OLDKEY}" "MainBinaryName"
    ReadRegStr $OldDir HKCU "${OLDKEY}" "InstallLocation"
    ; It's written between quotes.
    StrCpy $OldDir $OldDir -1 1
    ${If} $OldCheck == "spare-room.exe"
    ${AndIf} ${FileExists} "$OldDir\uninstall.exe"
      ; Asks before closing it.
      !insertmacro CloseAndWait "$OldDir\spare-room.exe" "spare-room.exe" "Spare Room"
      !insertmacro CheckIfAppIsRunning "$OldDir\spare-room.exe" "Spare Room"
      ; With _?= it runs where it is, so this can wait for it. It can't remove itself then.
      ExecWait '"$OldDir\uninstall.exe" /S _?=$OldDir' $OldCheck
      ${If} $OldCheck == 0
        Delete "$OldDir\uninstall.exe"
        ${If} $OldDir != $INSTDIR
          ; Only if it's empty.
          RMDir "$OldDir"
        ${EndIf}
        DeleteRegKey HKCU "Software\spareroom\Spare Room"
        DeleteRegKey /ifempty HKCU "Software\spareroom"
      ${EndIf}
    ${EndIf}
  ${EndIf}

  !undef OLDKEY

  !insertmacro CloseAndWait "$INSTDIR\${MAINBINARYNAME}.exe" "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
!macroend
