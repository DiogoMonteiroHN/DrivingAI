# Como gravar uma sessão do F1 25 (para os testes)

1. **Descarregar o gravador:** no GitHub → separador **Actions** → **gravador** → a execução mais recente (verde) → em *Artifacts* descarrega **drivingai-gravador-windows** e extrai o `drivingai-gravador.exe` para uma pasta (ex.: `C:\DrivingAI`).
   - O Windows pode avisar "app desconhecida" (ainda não está assinada): *Mais informações → Executar mesmo assim*.
2. **No jogo (F1 25):** Definições → Definições de telemetria (em inglês: *Settings → Telemetry Settings*):
   - Telemetria UDP: **Ligado** · Endereço IP: **127.0.0.1** · Porta: **20777**
   - Frequência de envio (*UDP Send Rate*): **60 Hz** · Formato UDP (*UDP Format*): **2026** · "A tua telemetria": Restrita (chega para o teu carro)
   - O formato **2026** só aparece com o **2026 Season Pack** instalado; sem ele o jogo só oferece 2025 (o gravador avisa).
3. **Abrir uma janela de comandos** nessa pasta (na barra de endereço do Explorador escreve `cmd` e Enter) e correr:
   ```
   drivingai-gravador gravar --minutos 4
   ```
   Deve dizer "A gravar em sessao-….dai". De 5 em 5 segundos mostra quantos pacotes recebeu.
4. **Jogar:** um contrarrelógio ou treino livre, **3 a 5 voltas** (se possível 1 volta com uma saída de pista e 1 volta limpa). Depois **Ctrl+C** na janela para parar.
5. **Verificar:** `drivingai-gravador info sessao-….dai` — deve mostrar "Formatos: {2026: …}".
6. **Enviar-me o ficheiro** `.dai` (aqui no chat), comprimido em `.zip` (comprime muito bem). A 60 Hz são cerca de **30–40 MB por minuto**; 4 minutos ≈ 120–160 MB antes de comprimir (confirmamos com a primeira gravação).

O gravador só escuta no próprio PC (127.0.0.1), não mexe no jogo e nunca apaga ficheiros.
