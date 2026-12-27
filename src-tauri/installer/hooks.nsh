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
!macroend
