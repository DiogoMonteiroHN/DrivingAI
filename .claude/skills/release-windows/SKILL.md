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
- Instalador MSI/NSIS gerado pelo Tauri; atualizações automáticas pelo updater do Tauri com assinatura.
- Assinar o executável (certificado de code signing) para evitar avisos do SmartScreen — custo a prever no plano.

## Desempenho (bloqueia release)
- Teste de carga: CPU médio < 1%, RAM < 100 MB, 0% GPU durante 30 min a 60 Hz.
- Prioridade de processo "abaixo do normal"; nenhuma sobreposição no ecrã por defeito.
