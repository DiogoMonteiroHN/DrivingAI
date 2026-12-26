//! Clips dos melhores momentos (PLANO §4.27, passo 1.14).
//!
//! Como funciona:
//! - No Windows, a app captura **só a janela do jogo** pela API oficial de captura de ecrã
//!   (Windows.Graphics.Capture) e o próprio Windows codifica-a em H.264 720p a 30 imagens/s
//!   (Media Foundation: reduz a imagem e usa o codificador da placa gráfica, ou o de software
//!   se a placa não tiver). Nunca se lê a memória do jogo nem se abre o processo dele: a
//!   janela encontra-se pela lista de programas do Windows (`processos`).
//! - O vídeo codificado sai em **pedaços de ~5 s** (cada um um MP4 completo, a começar numa
//!   imagem-chave) que ficam num **anel em memória** com os últimos 40 s ([`ring::Ring`]).
//!   Nunca se guardam imagens soltas (30 s de imagens 720p seriam ~2,7 GB).
//! - Quando a telemetria deteta um bom momento, pede-se um clip ([`clipper::Clipper`]): os
//!   pedaços que cobrem o momento juntam-se num só MP4 ([`join::join_segments`]), com limite
//!   de tamanho e de duração. Nunca se grava a corrida toda.
//!
//! A lógica (anel, junção, pedidos, nomes, limites) é Rust puro e testa-se em Linux; só a
//! captura e a codificação ([`gravador`]) dependem do Windows.

pub mod clipper;
pub mod janela;
pub mod join;
pub mod momentos;
pub mod nome;
pub mod pasta;
mod processos;
pub mod regras;
pub mod ring;
pub mod vigia;

#[cfg(windows)]
mod windows_capture;

pub mod gravador;

#[cfg(test)]
mod tests;

#[cfg(all(test, windows))]
mod teste_windows;

/// Tamanho máximo de um clip (bytes). É também o limite por ficheiro no plano Grátis
/// (verificado no servidor); os planos pagos usam o mesmo, para os clips serem iguais.
pub const MAX_CLIP_BYTES: u64 = 10 * 1024 * 1024;

/// Duração máxima de um clip (ms): os clips são de 20–30 s, nunca a corrida toda.
pub const MAX_CLIP_MS: u64 = 30_000;

/// O mais tarde que uma volta pode chegar à app depois da meta (ms), com o jogo a correr: sai
/// quando a seguinte passa dos ~800 m, ou 20 s depois da meta com o carro parado ou lento
/// (`EMIT_AFTER_MS` em `drivingai-pipeline`), mais uma folga para as threads. O anel tem de
/// ainda ter o "antes" do momento nessa altura (ver [`Perfil::max_atras_ms`]).
pub const VOLTA_CHEGA_ATE_MS: u64 = 22_000;

/// O mesmo para uma ultrapassagem: os 5 s em que o piloto tem de ficar à frente (`CONFIRMA_S` em
/// `drivingai-pipeline`), com folga para o resto (a thread dos clips pode estar uns segundos a
/// ler a placa gráfica). A chegada à meta sabe-se logo.
pub const ULTRAPASSAGEM_CHEGA_ATE_MS: u64 = 10_000;

/// Um clip com menos débito do que isto (kbit/s) quase não tem imagem: um momento é sempre com
/// o carro a andar, e o débito pedido ao codificador é de 2500 ou 3500. Medido com o x264 no
/// mesmo débito: preto 13, uma imagem parada com detalhe 180. ⚠️ Por confirmar com os
/// codificadores do Windows: um que encha o débito mesmo sem imagem escapa a isto.
pub const MIN_KBITS: u64 = 100;

/// Largura e altura dos clips (720p).
pub const LARGURA: u32 = 1280;
pub const ALTURA: u32 = 720;

/// Imagens por segundo dos clips.
pub const FPS: u32 = 30;

/// Tamanho do vídeo para uma janela `w`×`h`: cabe em 1280×720 sem deformar a imagem
/// (uma janela 16:10 fica 1152×720; uma ultrawide 3440×1440 fica 1280×536), com lados pares
/// (o codificador H.264 pede-o). Janelas mais pequenas do que 720p não se aumentam.
pub fn tamanho_saida(w: u32, h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (LARGURA, ALTURA);
    }
    let (w64, h64) = (u64::from(w), u64::from(h));
    let (mw, mh) = (u64::from(LARGURA), u64::from(ALTURA));
    // Escala = min(mw/w, mh/h, 1), em inteiros.
    let (sw, sh) = if w64 * mh >= h64 * mw {
        // Mais larga do que 16:9: manda a largura.
        let sw = w64.min(mw);
        (sw, (h64 * sw + w64 / 2) / w64)
    } else {
        let sh = h64.min(mh);
        ((w64 * sh + h64 / 2) / h64, sh)
    };
    let par = |v: u64| (v & !1).max(2) as u32;
    (par(sw), par(sh))
}

/// Modo dos clips (PLANO §4.27, "regras para PCs fracos").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    /// PC normal ou forte: ≈ 3,5 Mbit/s, anel de 40 s, todos os momentos.
    Normal,
    /// PC fraco (o piloto ligou-os à mão): ≈ 2,5 Mbit/s, anel de 40 s, só os momentos
    /// principais (todos menos a melhor curva).
    Leve,
}

/// Parâmetros de gravação de um modo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Perfil {
    pub modo: Modo,
    /// Débito de vídeo pedido ao codificador (bit/s).
    pub bitrate: u32,
    /// Duração de cada pedaço do anel (ms).
    pub segmento_ms: u64,
    /// Quanto vídeo o anel guarda (ms).
    pub anel_ms: u64,
    /// Teto de memória do anel (bytes); passa à frente da duração.
    pub anel_max_bytes: u64,
    /// Quanto vídeo antes do momento entra no clip (ms).
    pub antes_ms: u64,
    /// Quanto vídeo depois do momento entra no clip (ms).
    pub depois_ms: u64,
}

impl Perfil {
    pub const fn normal() -> Self {
        Self {
            modo: Modo::Normal,
            // O PLANO fala em 4–5 Mbit/s; com o limite de 10 MB por clip isso só dava ~20 s
            // no total e o clip perdia o "antes". A 3,5 Mbit/s, os 4 pedaços que um momento
            // de 15 s toca (no pior caso 20 s) dão ~8,8 MB. ⚠️ Ver a qualidade no PC.
            bitrate: 3_500_000,
            segmento_ms: 5_000,
            // 40 s (o PLANO diz 20–30 s): a volta fechada só chega à app ~800 m depois da
            // linha (10–15 s, ou 20 s com o carro lento), e o "antes" do clip ainda tem de
            // estar no anel.
            // 40 s a 3,5 Mbit/s são ~17 MB; folga para picos do débito variável.
            anel_ms: 40_000,
            anel_max_bytes: 24 * 1024 * 1024,
            antes_ms: 12_000,
            depois_ms: 3_000,
        }
    }

    pub const fn leve() -> Self {
        Self {
            modo: Modo::Leve,
            bitrate: 2_500_000,
            segmento_ms: 5_000,
            // 40 s (o PLANO diz 15 s), pela mesma razão do modo normal. Com 30 s só havia
            // vídeo de voltas que chegassem até 15 s depois da meta: as que saem aos 20 s
            // nunca davam clip. 40 s a 2,5 Mbit/s são ~12 MB; folga para picos do débito.
            anel_ms: 40_000,
            anel_max_bytes: 16 * 1024 * 1024,
            antes_ms: 10_000,
            depois_ms: 3_000,
        }
    }

    /// Quanto para trás (ms, a contar de agora) um momento ainda tem o "antes" no anel,
    /// com folga para o pedaço que ainda está a ser gravado.
    pub const fn max_atras_ms(&self) -> u64 {
        self.anel_ms
            .saturating_sub(self.antes_ms + self.segmento_ms)
    }

    pub const fn de(modo: Modo) -> Self {
        match modo {
            Modo::Normal => Self::normal(),
            Modo::Leve => Self::leve(),
        }
    }
}

/// Que momento originou o clip (escolhido pela telemetria; passo 1.14, parte 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoMomento {
    /// O piloto cruzou a meta com a corrida acabada.
    Chegada,
    /// O piloto passou outro carro em pista, numa corrida.
    Ultrapassagem,
    /// Volta mais rápida da sessão.
    VoltaRecorde,
    /// Melhor passagem numa curva.
    MelhorCurva,
    /// Volta do desafio semanal (4.9).
    DesafioSemanal,
}

impl TipoMomento {
    pub const TODOS: [Self; 5] = [
        Self::Chegada,
        Self::Ultrapassagem,
        Self::DesafioSemanal,
        Self::VoltaRecorde,
        Self::MelhorCurva,
    ];

    /// Nome curto, estável, para ficheiros e para a base de dados (só `a-z` e `-`).
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Chegada => "chegada",
            Self::Ultrapassagem => "ultrapassagem",
            Self::VoltaRecorde => "volta-recorde",
            Self::MelhorCurva => "melhor-curva",
            Self::DesafioSemanal => "desafio-semanal",
        }
    }

    /// Momentos que também se gravam no modo leve.
    pub const fn no_modo_leve(self) -> bool {
        !matches!(self, Self::MelhorCurva)
    }

    /// Num clip com vários momentos, fica o nome do mais importante (o maior).
    pub const fn importancia(self) -> u8 {
        match self {
            Self::Chegada => 4,
            Self::Ultrapassagem => 3,
            Self::DesafioSemanal => 2,
            Self::VoltaRecorde => 1,
            Self::MelhorCurva => 0,
        }
    }

    /// Momentos de uma corrida, que chegam um a um (os outros vêm com a volta fechada).
    pub const fn da_corrida(self) -> bool {
        matches!(self, Self::Chegada | Self::Ultrapassagem)
    }
}

/// Um momento detetado, no relógio do gravador (ms desde que começou).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Momento {
    pub tipo: TipoMomento,
    pub quando_ms: u64,
}

/// Um clip pronto (MP4 em memória), à espera de ser guardado no disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPronto {
    pub momento: Momento,
    /// Primeiro e último instante cobertos (ms, relógio do gravador).
    pub de_ms: u64,
    pub ate_ms: u64,
    pub mp4: Vec<u8>,
}

impl ClipPronto {
    pub fn duracao_ms(&self) -> u64 {
        self.ate_ms.saturating_sub(self.de_ms)
    }

    /// O vídeo ocupa tão pouco que quase não tem imagem: preto ou parado.
    pub fn quase_sem_imagem(&self) -> bool {
        // bit/ms = kbit/s
        self.mp4.len() as u64 * 8 < MIN_KBITS * self.duracao_ms()
    }
}
