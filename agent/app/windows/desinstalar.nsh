; Ao desinstalar, apaga o modelo do reconhecimento de voz (485 MB) que a app descarregou para
; %LOCALAPPDATA%\LapsMate\modelos. O resto dos dados do piloto (registos, preferencias) fica.
;
; Nao apaga quando a seguir ha outra instalacao:
; - uma atualizacao feita pela app ($UpdateMode);
; - um instalador novo que desinstala primeiro o antigo: corre o desinstalador no sitio dele, e
;   nao de uma copia na pasta temporaria como quem desinstala a serio ($EXEDIR).
;
; (Sem acentos: o ficheiro entra num guiao do NSIS e assim nao depende da codificacao.)
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEDIR != $INSTDIR
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\LapsMate\modelos"
    ; So sai se ficou vazia.
    RMDir "$LOCALAPPDATA\LapsMate"
  ${EndIf}
!macroend
