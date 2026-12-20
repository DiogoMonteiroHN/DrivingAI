# Pacotes para clonar a voz do engenheiro (ElevenLabs)

Pedido da Conta A (20/12, 16:45): a voz da ElevenLabs de cada língua tem de soar como a voz
gravada dessa língua. O Diogo cria a voz na ElevenLabs (clonagem) e compara-a no
Super Admin → Voz (`/pt/admin/voz`).

## Ficheiros
- `pt-PT.mp3`, `pt-BR.mp3`, `es-ES.mp3`, `en-GB.mp3`: ~90 s cada (36–38 frases), MP3 128 kbit/s,
  mono 24 kHz. Frases e fins de frase variados da biblioteca gravada (bandeiras, chuva, spotter,
  conselhos, elogios, planos de corrida), pausas de 0,35 s, sem música.
- Gerados por `python3 scripts/voz/pacote_clonagem.py --lingua <língua> --saida <ficheiro>`
  (o script lista as frases usadas).
- Amostras de comparação (a frase do Super Admin dita com a voz gravada, montada como a app a
  diz): `web/public/vozes/amostras/<língua>.ogg`.
- ⚠️ Qualidade: a biblioteca está em Opus ~24 kbit/s. Para um clone melhor, usar os originais
  (MP3 do serviço) guardados no repositório privado `drivingai-voz-originais` (faltam lá 46 pedaços PT-PT, perdidos antes).

## ⚠️ Antes de clonar: as condições de uso NÃO estão confirmadas
As vozes foram geradas com o Google **Gemini 3.1 Flash TTS** (voz pré-feita **Charon**), através
do revendedor **MuAPI**. Pesquisa feita a 20/12/2026 **só com excertos de pesquisa na web** (o
proxy desta sessão não deixou abrir as páginas; nada foi conferido na versão em vigor):

- **Google (termos da Gemini API, versões arquivadas de 2025):** não reclama a propriedade do
  conteúdo gerado; mas proíbe "use the Services to develop models that compete with the
  Services" e "reverse engineer, extract or replicate any component of the Services". Um clone
  de uma voz do Google noutro serviço de voz **pode ser lido como isso**. Há uma pergunta igual
  no fórum da Google sem resposta oficial. Os termos também restringiam serviços "Preview" em
  produção, e o modelo aparece descrito como "Preview" (não verificado).
- **ElevenLabs:** a clonagem é para a voz do próprio utilizador ou uma voz que ele esteja
  autorizado a usar (paráfrase, não confirmada). A voz Charon é do Google.
- **MuAPI:** termos de 2/7/2025 (PDF); o utilizador fica com os direitos dos resultados, mas
  não se viu se passam adiante as restrições do Google. Lei indiana.

**Decisão do Diogo (20/12/2026): avançar com a clonagem**, com o risco acima conhecido (termos
não confirmados na versão em vigor). O Diogo cria as vozes na ElevenLabs a partir destes pacotes.

**Recomendação original:** não clonar enquanto alguém não ler os termos atuais na íntegra (ou pedir
resposta escrita ao Google/ElevenLabs). Alternativa sem este risco: escolher na ElevenLabs uma
voz da biblioteca deles parecida com a gravada, usando as amostras de comparação.
