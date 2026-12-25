//! O ficheiro `LMEXT` v1 (secção 1 de `docs/formatos/EXTRAS-DA-VOLTA.md`): escrever, comprimir
//! e ler.
//!
//! Nas colunas, um ponto sem valor tem o valor reservado do tipo ([`Valor::AUSENTE`]): nunca 0.
//! Ler é ler dados de fora: o tamanho comprimido, o declarado, o número de pontos e o tamanho
//! exato conferem-se **antes** de reservar memória, e um ficheiro estragado dá erro.

pub const MARCA: &[u8; 5] = b"LMEXT";
pub const VERSAO: u8 = 1;
/// Ficheiro comprimido maior do que isto não se lê (é o limite do bucket).
pub const MAX_COMPRIMIDO: usize = 524_288;
/// O maior ficheiro possível, descomprimido: 6001 e 1501 pontos, todos os canais e 4 rivais.
pub const MAX_DESCOMPRIMIDO: usize = 349_627;
pub const MAX_COMPRIMENTO_M: u16 = 30_000;
/// Pontos por coluna, no máximo: canais rápidos (e rivais) e lentos.
pub const MAX_RAPIDOS: usize = 6_001;
pub const MAX_LENTOS: usize = 1_501;
pub const MAX_RIVAIS: usize = 4;
/// Os passos que a app escreve (m).
pub const PASSO_RAPIDO_M: u8 = 5;
pub const PASSO_LENTO_M: u8 = 20;
/// Um tempo de volta acima de uma hora lê-se como "não se sabe".
pub const MAX_TEMPO_MS: u32 = 3_600_000;

const CABECALHO: usize = 18;
const CABECALHO_RIVAL: usize = 8;
const PONTO_RIVAL: usize = 9;
/// O mesmo nível do `lapfile`: um ficheiro por volta, numa thread à parte.
const NIVEL: i32 = 9;

/// Papéis de um rival (somam-se).
pub const PAPEL_FRENTE: u8 = 1;
pub const PAPEL_TRAS: u8 = 2;
pub const PAPEL_LIDER: u8 = 4;
pub const PAPEL_RAPIDA: u8 = 8;
/// Estado da volta de um rival (soma-se).
pub const ESTADO_ANULADA: u8 = 1;
pub const ESTADO_BOXES: u8 = 2;

/// Um valor de uma coluna, na unidade da tabela.
pub trait Valor: Copy + PartialEq {
    /// "Não se sabe".
    const AUSENTE: Self;
    const BYTES: usize;
    fn para_i64(self) -> i64;
    /// O inteiro mais próximo; NaN, infinito ou fora do tipo = ausente.
    fn de_f64(v: f64) -> Self;
    /// Junta `self` à coluna (os de 2 e 4 bytes como diferença para o anterior).
    fn escrever(self, anterior: &mut Self, out: &mut Vec<u8>);
    /// Lê um valor de `b`, que tem exatamente [`Self::BYTES`] bytes.
    fn ler(anterior: &mut Self, b: &[u8]) -> Self;
    fn ausente(self) -> bool {
        self == Self::AUSENTE
    }
    fn valor(self) -> Option<Self> {
        (!self.ausente()).then_some(self)
    }
}

macro_rules! valor {
    ($t:ty, $ausente:expr, $bytes:expr, $com_diferenca:expr) => {
        impl Valor for $t {
            const AUSENTE: Self = $ausente;
            const BYTES: usize = $bytes;
            fn para_i64(self) -> i64 {
                i64::from(self)
            }
            fn de_f64(v: f64) -> Self {
                let v = v.round();
                if v.is_finite() && v >= f64::from(<$t>::MIN) && v <= f64::from(<$t>::MAX) {
                    v as $t
                } else {
                    Self::AUSENTE
                }
            }
            fn escrever(self, anterior: &mut Self, out: &mut Vec<u8>) {
                if $com_diferenca {
                    out.extend_from_slice(&self.wrapping_sub(*anterior).to_le_bytes());
                    *anterior = self;
                } else {
                    out.extend_from_slice(&self.to_le_bytes());
                }
            }
            fn ler(anterior: &mut Self, b: &[u8]) -> Self {
                let mut a = [0u8; $bytes];
                a.copy_from_slice(b);
                let v = <$t>::from_le_bytes(a);
                if $com_diferenca {
                    *anterior = anterior.wrapping_add(v);
                    *anterior
                } else {
                    v
                }
            }
        }
    };
}
valor!(u8, u8::MAX, 1, false);
valor!(i8, i8::MIN, 1, false);
valor!(u16, u16::MAX, 2, true);
valor!(i16, i16::MIN, 2, true);
valor!(u32, u32::MAX, 4, true);

/// Os canais do carro do piloto, por distância, já na unidade da tabela. Coluna vazia = o canal
/// não vem. Rodas: trás-esquerda, trás-direita, frente-esquerda, frente-direita.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Canais {
    pub rpm: Vec<u16>,
    /// Centésimas de g.
    pub g_lat: Vec<i16>,
    pub g_long: Vec<i16>,
    pub ers_kj: Vec<u16>,
    pub ers_modo: Vec<u8>,
    /// Décimas de kW.
    pub ice_kw: Vec<i16>,
    pub mguk_kw: Vec<i16>,
    pub drs: Vec<u8>,
    pub aero: Vec<u8>,
    pub ultrapassagem: Vec<u8>,
    pub motor_c: Vec<u8>,
    pub pneu_sup_c: [Vec<u8>; 4],
    pub pneu_int_c: [Vec<u8>; 4],
    pub travao_c: [Vec<u16>; 4],
    /// Centésimas de psi.
    pub pressao_psi: [Vec<u16>; 4],
}

/// Todos os canais, por ordem: bit, nome, passo e limites (depois de converter). Quem escreve,
/// quem lê e quem reserva a memória usa esta lista, para nunca discordarem.
macro_rules! por_cada_canal {
    ($uma:ident, $rodas:ident) => {
        $uma!(0, rpm, rapido, 1, 25_000);
        $uma!(1, g_lat, rapido, -5_000, 5_000);
        $uma!(2, g_long, rapido, -5_000, 5_000);
        $uma!(3, ers_kj, rapido, 0, 10_000);
        $uma!(4, ers_modo, rapido, 0, 3);
        $uma!(5, ice_kw, rapido, -20_000, 20_000);
        $uma!(6, mguk_kw, rapido, -20_000, 20_000);
        $uma!(7, drs, rapido, 0, 1);
        $uma!(8, aero, rapido, 0, 1);
        $uma!(9, ultrapassagem, rapido, 0, 1);
        $uma!(10, motor_c, lento, 1, 250);
        $rodas!(11, pneu_sup_c, lento, 1, 250);
        $rodas!(12, pneu_int_c, lento, 1, 200);
        $rodas!(13, travao_c, lento, 1, 2_000);
        $rodas!(14, pressao_psi, lento, 100, 10_000);
    };
}

/// O traçado de um rival numa volta dele.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rival {
    /// Índice do carro nos pacotes do jogo (0 a 23).
    pub carro: u8,
    /// O número da volta **dele**.
    pub volta: u8,
    /// Soma dos `PAPEL_*`.
    pub papeis: u8,
    /// Soma dos `ESTADO_*`.
    pub estado: u8,
    pub tempo_ms: Option<u32>,
    /// Tempo desde o início da volta dele (ms).
    pub t: Vec<u32>,
    /// km/h.
    pub v: Vec<u16>,
    /// Acelerador e travão, em 0,5 %.
    pub a: Vec<u8>,
    pub b: Vec<u8>,
    /// −1 marcha-atrás, 0 ponto-morto, 1 a 8.
    pub m: Vec<i8>,
}

/// O conteúdo de um ficheiro de extras.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ficheiro {
    pub volta: u8,
    /// O tempo oficial da volta (o mesmo de `laps.tempo_ms`); `None` = não se sabe.
    pub tempo_ms: Option<u32>,
    pub comprimento_m: u16,
    pub passo_rapido_m: u8,
    pub passo_lento_m: u8,
    pub canais: Canais,
    pub rivais: Vec<Rival>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erro {
    Grande(usize),
    Compressao(String),
    SemTamanho,
    Marca,
    Versao(u8),
    /// Comprimento, passos ou número de pontos fora dos limites.
    Pontos,
    Mascara(u16),
    Rivais(usize),
    /// Um rival com campos impossíveis, repetido ou fora de ordem.
    Rival,
    /// Nem canais nem rivais.
    Vazio,
    Tamanho {
        esperado: usize,
        veio: usize,
    },
    /// Ao escrever: uma coluna sem o número de pontos da volta.
    Coluna(&'static str),
}

impl std::fmt::Display for Erro {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Grande(n) => write!(f, "ficheiro de extras grande demais ({n} bytes)"),
            Self::Compressao(e) => write!(f, "ficheiro de extras ilegível: {e}"),
            Self::SemTamanho => write!(f, "ficheiro de extras sem o tamanho declarado"),
            Self::Marca => write!(f, "não é um ficheiro de extras"),
            Self::Versao(v) => write!(f, "versão {v} do ficheiro de extras desconhecida"),
            Self::Pontos => write!(f, "pista ou passos impossíveis no ficheiro de extras"),
            Self::Mascara(m) => write!(f, "canais desconhecidos no ficheiro de extras ({m:#06x})"),
            Self::Rivais(n) => write!(f, "{n} rivais é demais"),
            Self::Rival => write!(f, "rival impossível no ficheiro de extras"),
            Self::Vazio => write!(f, "ficheiro de extras sem canais nem rivais"),
            Self::Tamanho { esperado, veio } => {
                write!(
                    f,
                    "ficheiro de extras com {veio} bytes, esperado {esperado}"
                )
            }
            Self::Coluna(c) => write!(f, "canal {c} com o número de pontos errado"),
        }
    }
}

impl std::error::Error for Erro {}

/// Pontos dos canais rápidos e lentos, ou `None` se saírem dos limites.
pub fn pontos(comprimento_m: u16, rapido_m: u8, lento_m: u8) -> Option<(usize, usize)> {
    if !(1..=MAX_COMPRIMENTO_M).contains(&comprimento_m)
        || !(1..=100).contains(&rapido_m)
        || !(1..=100).contains(&lento_m)
    {
        return None;
    }
    let nr = usize::from(comprimento_m) / usize::from(rapido_m) + 1;
    let nl = usize::from(comprimento_m) / usize::from(lento_m) + 1;
    (nr <= MAX_RAPIDOS && nl <= MAX_LENTOS).then_some((nr, nl))
}

/// `v` se estiver nos limites do canal; senão, ausente.
fn no_limite<T: Valor>(v: T, min: i64, max: i64) -> T {
    if (min..=max).contains(&v.para_i64()) {
        v
    } else {
        T::AUSENTE
    }
}

fn tem_valores<T: Valor>(coluna: &[T], min: i64, max: i64) -> bool {
    coluna.iter().any(|&v| !no_limite(v, min, max).ausente())
}

fn por_coluna<T: Valor>(coluna: &[T], min: i64, max: i64, out: &mut Vec<u8>) {
    // O primeiro valor é a diferença para 0.
    let mut anterior = T::de_f64(0.0);
    for &v in coluna {
        no_limite(v, min, max).escrever(&mut anterior, out);
    }
}

impl Canais {
    /// Todos os canais reservados com ausente em todos os pontos.
    pub fn reservados(nr: usize, nl: usize) -> Self {
        fn cheia<T: Valor>(n: usize) -> Vec<T> {
            vec![T::AUSENTE; n]
        }
        let mut c = Self::default();
        let n = |rapido: bool| if rapido { nr } else { nl };
        macro_rules! passo {
            (rapido) => {
                n(true)
            };
            (lento) => {
                n(false)
            };
        }
        macro_rules! uma {
            ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
                c.$nome = cheia(passo!($passo));
            };
        }
        macro_rules! rodas {
            ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
                for r in &mut c.$nome {
                    *r = cheia(passo!($passo));
                }
            };
        }
        por_cada_canal!(uma, rodas);
        c
    }

    /// Uma cópia só com os canais que têm algum valor.
    pub fn com_valores(&self) -> Self {
        let mut c = Self::default();
        macro_rules! uma {
            ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
                if tem_valores(&self.$nome, $min, $max) {
                    c.$nome = self.$nome.clone();
                }
            };
        }
        macro_rules! rodas {
            ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
                if self.$nome.iter().any(|r| tem_valores(r, $min, $max)) {
                    c.$nome = self.$nome.clone();
                }
            };
        }
        por_cada_canal!(uma, rodas);
        c
    }

    /// Bytes reservados (para medir a memória).
    pub fn bytes(&self) -> usize {
        let mut n = 0;
        macro_rules! uma {
            ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
                n += std::mem::size_of_val(self.$nome.as_slice());
            };
        }
        macro_rules! rodas {
            ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
                n += self
                    .$nome
                    .iter()
                    .map(|r| std::mem::size_of_val(r.as_slice()))
                    .sum::<usize>();
            };
        }
        por_cada_canal!(uma, rodas);
        n
    }

    /// Nenhum canal.
    pub fn vazios(&self) -> bool {
        self.bytes() == 0
    }
}

fn rival_ok(r: &Rival) -> bool {
    r.carro < 24 && (1..=15).contains(&r.papeis) && r.estado <= 3
}

/// O conteúdo do ficheiro, por comprimir. Um valor fora dos limites escreve-se ausente; um canal
/// sem um único valor não vai.
pub fn escrever(f: &Ficheiro) -> Result<Vec<u8>, Erro> {
    let (nr, nl) =
        pontos(f.comprimento_m, f.passo_rapido_m, f.passo_lento_m).ok_or(Erro::Pontos)?;
    if f.rivais.len() > MAX_RIVAIS {
        return Err(Erro::Rivais(f.rivais.len()));
    }
    let mut corpo: Vec<u8> = Vec::new();
    let mut mascara = 0u16;
    macro_rules! passo {
        (rapido) => {
            nr
        };
        (lento) => {
            nl
        };
    }
    macro_rules! uma {
        ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
            let coluna = &f.canais.$nome;
            if !coluna.is_empty() && coluna.len() != passo!($passo) {
                return Err(Erro::Coluna(stringify!($nome)));
            }
            if tem_valores(coluna, $min, $max) {
                mascara |= 1 << $bit;
                por_coluna(coluna, $min, $max, &mut corpo);
            }
        };
    }
    macro_rules! rodas {
        ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
            let rodas = &f.canais.$nome;
            let vazias = rodas.iter().all(Vec::is_empty);
            if !vazias && rodas.iter().any(|r| r.len() != passo!($passo)) {
                return Err(Erro::Coluna(stringify!($nome)));
            }
            if rodas.iter().any(|r| tem_valores(r, $min, $max)) {
                mascara |= 1 << $bit;
                for r in rodas {
                    por_coluna(r, $min, $max, &mut corpo);
                }
            }
        };
    }
    por_cada_canal!(uma, rodas);
    let mut rivais: Vec<&Rival> = f.rivais.iter().collect();
    rivais.sort_by_key(|r| (r.carro, r.volta));
    if rivais.iter().any(|r| !rival_ok(r))
        || rivais
            .windows(2)
            .any(|w| (w[0].carro, w[0].volta) == (w[1].carro, w[1].volta))
    {
        return Err(Erro::Rival);
    }
    if mascara == 0 && rivais.is_empty() {
        return Err(Erro::Vazio);
    }
    for r in &rivais {
        if [r.t.len(), r.v.len(), r.a.len(), r.b.len(), r.m.len()] != [nr; 5] {
            return Err(Erro::Coluna("rival"));
        }
        corpo.extend_from_slice(&[r.carro, r.volta, r.papeis, r.estado]);
        corpo.extend_from_slice(&tempo_para_u32(r.tempo_ms).to_le_bytes());
        por_coluna(&r.t, 0, i64::from(MAX_TEMPO_MS), &mut corpo);
        por_coluna(&r.v, 0, 500, &mut corpo);
        por_coluna(&r.a, 0, 200, &mut corpo);
        por_coluna(&r.b, 0, 200, &mut corpo);
        por_coluna(&r.m, -1, 8, &mut corpo);
    }
    let mut out = Vec::with_capacity(CABECALHO + corpo.len());
    out.extend_from_slice(MARCA);
    out.push(VERSAO);
    out.push(f.volta);
    out.extend_from_slice(&tempo_para_u32(f.tempo_ms).to_le_bytes());
    out.extend_from_slice(&f.comprimento_m.to_le_bytes());
    out.push(f.passo_rapido_m);
    out.push(f.passo_lento_m);
    out.extend_from_slice(&mascara.to_le_bytes());
    out.push(rivais.len() as u8);
    out.append(&mut corpo);
    Ok(out)
}

/// 0 = não se sabe.
fn tempo_para_u32(t: Option<u32>) -> u32 {
    t.filter(|&t| t <= MAX_TEMPO_MS).unwrap_or(0)
}

fn tempo_de_u32(t: u32) -> Option<u32> {
    (1..=MAX_TEMPO_MS).contains(&t).then_some(t)
}

/// Escreve e comprime, pronto para enviar.
pub fn comprimir(f: &Ficheiro) -> Result<Vec<u8>, Erro> {
    // `bulk` declara sempre o tamanho descomprimido, como o contrato pede.
    let z =
        zstd::bulk::compress(&escrever(f)?, NIVEL).map_err(|e| Erro::Compressao(e.to_string()))?;
    if z.len() > MAX_COMPRIMIDO {
        return Err(Erro::Grande(z.len()));
    }
    Ok(z)
}

/// Lê um ficheiro como veio do servidor (comprimido).
pub fn ler(ficheiro: &[u8]) -> Result<Ficheiro, Erro> {
    if ficheiro.len() > MAX_COMPRIMIDO {
        return Err(Erro::Grande(ficheiro.len()));
    }
    let declarado = zstd::zstd_safe::get_frame_content_size(ficheiro)
        .map_err(|_| Erro::Compressao("não é zstd".into()))?
        .ok_or(Erro::SemTamanho)?;
    let declarado = usize::try_from(declarado).unwrap_or(usize::MAX);
    if declarado > MAX_DESCOMPRIMIDO {
        return Err(Erro::Grande(declarado));
    }
    // Só se reserva o que o ficheiro declarou (já limitado): se tiver mais, é um erro.
    let bruto =
        zstd::bulk::decompress(ficheiro, declarado).map_err(|e| Erro::Compressao(e.to_string()))?;
    ler_descomprimido(&bruto)
}

/// Lê uma coluna de `n` pontos a partir de `i` (o tamanho total já se conferiu).
fn coluna<T: Valor>(b: &[u8], i: &mut usize, n: usize, min: i64, max: i64) -> Vec<T> {
    let fim = *i + n * T::BYTES;
    let mut anterior = T::de_f64(0.0);
    let c = b[*i..fim]
        .chunks_exact(T::BYTES)
        .map(|v| no_limite(T::ler(&mut anterior, v), min, max))
        .collect();
    *i = fim;
    c
}

/// Lê o conteúdo já descomprimido.
pub fn ler_descomprimido(b: &[u8]) -> Result<Ficheiro, Erro> {
    if b.len() < CABECALHO {
        return Err(Erro::Tamanho {
            esperado: CABECALHO,
            veio: b.len(),
        });
    }
    if &b[..5] != MARCA {
        return Err(Erro::Marca);
    }
    if b[5] != VERSAO {
        return Err(Erro::Versao(b[5]));
    }
    let comprimento_m = u16::from_le_bytes([b[11], b[12]]);
    let (rapido, lento) = (b[13], b[14]);
    let (nr, nl) = pontos(comprimento_m, rapido, lento).ok_or(Erro::Pontos)?;
    let mascara = u16::from_le_bytes([b[15], b[16]]);
    if mascara & 0x8000 != 0 {
        return Err(Erro::Mascara(mascara));
    }
    let n_rivais = usize::from(b[17]);
    if n_rivais > MAX_RIVAIS {
        return Err(Erro::Rivais(n_rivais));
    }
    if mascara == 0 && n_rivais == 0 {
        return Err(Erro::Vazio);
    }
    let mut f = Ficheiro {
        volta: b[6],
        tempo_ms: tempo_de_u32(u32::from_le_bytes([b[7], b[8], b[9], b[10]])),
        comprimento_m,
        passo_rapido_m: rapido,
        passo_lento_m: lento,
        ..Default::default()
    };
    macro_rules! passo {
        (rapido) => {
            nr
        };
        (lento) => {
            nl
        };
    }
    // O tamanho certo, antes de reservar seja o que for.
    let mut esperado = CABECALHO + n_rivais * (CABECALHO_RIVAL + PONTO_RIVAL * nr);
    fn bytes_de<T: Valor>(_: &[T]) -> usize {
        T::BYTES
    }
    macro_rules! uma {
        ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
            if mascara & (1 << $bit) != 0 {
                esperado += passo!($passo) * bytes_de(&f.canais.$nome);
            }
        };
    }
    macro_rules! rodas {
        ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
            if mascara & (1 << $bit) != 0 {
                esperado += 4 * passo!($passo) * bytes_de(&f.canais.$nome[0]);
            }
        };
    }
    por_cada_canal!(uma, rodas);
    if b.len() != esperado {
        return Err(Erro::Tamanho {
            esperado,
            veio: b.len(),
        });
    }
    let mut i = CABECALHO;
    macro_rules! uma {
        ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
            if mascara & (1 << $bit) != 0 {
                f.canais.$nome = coluna(b, &mut i, passo!($passo), $min, $max);
            }
        };
    }
    macro_rules! rodas {
        ($bit:expr, $nome:ident, $passo:ident, $min:expr, $max:expr) => {
            if mascara & (1 << $bit) != 0 {
                for r in &mut f.canais.$nome {
                    *r = coluna(b, &mut i, passo!($passo), $min, $max);
                }
            }
        };
    }
    por_cada_canal!(uma, rodas);
    for _ in 0..n_rivais {
        let c = &b[i..i + CABECALHO_RIVAL];
        i += CABECALHO_RIVAL;
        let r = Rival {
            carro: c[0],
            volta: c[1],
            papeis: c[2],
            estado: c[3],
            tempo_ms: tempo_de_u32(u32::from_le_bytes([c[4], c[5], c[6], c[7]])),
            t: coluna(b, &mut i, nr, 0, i64::from(MAX_TEMPO_MS)),
            v: coluna(b, &mut i, nr, 0, 500),
            a: coluna(b, &mut i, nr, 0, 200),
            b: coluna(b, &mut i, nr, 0, 200),
            m: coluna(b, &mut i, nr, -1, 8),
        };
        let fora_de_ordem = f
            .rivais
            .last()
            .is_some_and(|a| (a.carro, a.volta) >= (r.carro, r.volta));
        if !rival_ok(&r) || fora_de_ordem {
            return Err(Erro::Rival);
        }
        f.rivais.push(r);
    }
    Ok(f)
}
