---
name: release-windows
description: Build, assinatura, instalador e atualizações do agente para Windows 11 (Rust + UI leve). Usar ao preparar releases, CI do agente ou instalador.
---

# Release do agente (Windows 11)

## Alvo
- Windows 11 x64 apenas (e futuras versões). Sem suporte a Windows 10.
- UI do agente: Tauri 2 (WebView2 já vem no Windows 11) — janela pequena + ícone na bandeja. A janela pode fechar; o serviço continua.

## WebView2
- O WebView2 Runtime é um componente do Windows separado do browser Edge: desinstalar o Edge (possível no EEE) não o remove, mas há quem o apague à força.
- O instalador do Tauri deve incluir o bootstrapper do WebView2 (`webviewInstallMode`: `embedBootstrapper` ou `offlineInstaller`) para o reinstalar se faltar.
- O agente (captura, regras, voz) não depende do WebView2: se a janela falhar, o serviço e a voz continuam.
- O ecrã ao vivo abre em qualquer browser (Chrome, Firefox, Edge…), não precisa do Edge.

## Build
- `cargo build --release` com target `x86_64-pc-windows-msvc`, em GitHub Actions (`windows-latest`).
- Instalador MSI/NSIS gerado pelo Tauri; atualizações pelo updater do Tauri com assinatura (pacote assinado e verificado antes de instalar; só por HTTPS).
- **Regra das atualizações (decidido):** nunca atualizar sozinho. A app verifica se há versão nova e **avisa** ("Há uma versão nova do LapsMate: o que mudou… [Atualizar agora] [Mais tarde]").
  - **Nunca durante o jogo:** com uma sessão ativa (telemetria a chegar) não mostra o aviso nem instala; guarda-o para quando o jogo parar ou a app abrir.
  - Ao clicar "Atualizar", descarrega e aplica **sem nova instalação** (o updater substitui a app e reinicia em segundos), mantendo definições, preferências e voltas guardadas.
  - Se a atualização falhar, volta à versão anterior e avisa.
  - Exceção: correção de segurança crítica pode ser marcada como "obrigatória", mas mesmo assim só se instala com o jogo parado e com aviso.
- **Publicar em dois passos (decidido a 28/12/2026):** o `release-app` corre os testes do Windows no commit a publicar, assina e deixa a versão em ensaio, que ninguém recebe. O Diogo instala esse mesmo ficheiro e experimenta-o; só com o sim dele o `release-app-para-todos` a oferece. O mesmo workflow serve para voltar atrás. Passos e lista do ensaio em `docs/ESTADO.md`, 1.10.
- Assinar o executável (certificado de code signing) para evitar avisos do SmartScreen — custo a prever no plano.

## Desempenho (bloqueia release)
- Teste de carga: CPU médio < 1%, RAM < 100 MB, 0% GPU durante 30 min a 60 Hz.
  - O processo que percebe os pedidos por voz (`lapsmate.exe --ouvir`) mede-se à parte: cerca de 110 MB de memória própria, mais os 415 MB do ficheiro do modelo, que o sistema pode recuperar. Passa por pouco os 100 MB e o Diogo aceitou-o a 28/12/2026 (`docs/PLANO.md`, orçamento do agente). Medido em Linux: **falta confirmar no Windows**.
  - O modelo da voz está num release à parte (`modelo-voz-1`), que não é o da app. Não o apagar nem trocar o ficheiro: as apps instaladas descarregam de lá e conferem a soma SHA-256. Um modelo novo leva um número novo.
- Prioridade de processo "abaixo do normal"; nenhuma sobreposição no ecrã por defeito.
  - Esse processo corre com prioridade normal e uma thread até se medir no Windows, com um jogo a correr, quanto demora a responder.

## Verificação do sistema e relatórios de erros (decidido)
- Verificação na primeira vez e antes de cada sessão: Windows, WebView2, GPU/driver/codificador de vídeo, CPU/RAM/disco, áudio e microfone, volante/pedais, porta UDP e firewall, chegada real de pacotes do jogo, rede. Resultado verde/amarelo/vermelho; o que falha é desligado em vez de arriscar.
- Relatórios de erros: panic hook do Rust + falhas do processo → envio para o servidor (endpoint próprio, HTTPS, token da app) → Super Admin "Erros", agrupados por assinatura, versão e hardware. Sem dados pessoais nem rádio; identificador anónimo do PC; envio ligado por defeito com opção de desligar e ver o que foi enviado; retenção 90 dias. Botão "Reportar problema".
- Logs: só eventos/erros (nunca por pacote), buffer circular em memória (~10 min, ~200 KB), disco só em erro (máx. 1 MB × 3, rotação), modo diagnóstico temporário, relatórios comprimidos.
