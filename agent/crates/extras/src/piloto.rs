//! O carro do piloto numa volta: os canais por distância, as leituras do início e do fim e os
//! máximos. Escreve em grelhas já reservadas: nada cresce com o número de pacotes.

use crate::carro::{Danos, EnergiaVolta, Estado, LinhaCarro, Momento};
use crate::formato::{Canais, PASSO_LENTO_M, PASSO_RAPIDO_M, Valor};

/// Duas amostras a mais do que isto (m) uma da outra: não se inventa o que houve no meio.
pub(crate) const MAX_BURACO_M: f32 = 20.0;
/// Antes da primeira amostra e depois da última, o valor dela serve até aqui (m).
pub(crate) const PONTAS_M: f32 = 5.0;
/// Avanço mínimo (m) entre amostras, como nas voltas normais.
pub(crate) const PASSO_MIN_M: f32 = 0.1;
/// A leitura do início da volta é a primeira até aqui (m).
const INICIO_M: f32 = 300.0;

const RAPIDO: f32 = PASSO_RAPIDO_M as f32;
const LENTO: f32 = PASSO_LENTO_M as f32;

/// Contínuos do passo rápido: rpm, g_lat, g_long, ers_kj, ice_kw, mguk_kw; e os estados:
/// ers_modo, drs, aero, ultrapassagem.
pub(crate) const RAPIDOS: usize = 10;
const CONTINUOS: usize = 6;
/// Do passo lento: motor, superfície ×4, interior ×4, travões ×4, pressões ×4.
pub(crate) const LENTOS: usize = 17;

/// O carro num ponto da pista, já na unidade do ficheiro; NaN = não se sabe.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Amostra {
    pub d: f32,
    pub rapidos: [f32; RAPIDOS],
    pub lentos: [f32; LENTOS],
}

/// Entre duas amostras (`f` de 0 a 1): em linha reta, ou, num estado, a mais próxima (empate: a de
/// trás). Sem valor numa delas, não se sabe.
pub(crate) fn entre(a: f32, b: f32, f: f32, estado: bool) -> f32 {
    if !estado {
        a + (b - a) * f
    } else if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if f <= 0.5 {
        a
    } else {
        b
    }
}

/// O número do troço de `passo` metros onde está `d` (≥ 0). Em `f64`: a divisão em `f32` podia
/// arredondar para o troço seguinte. Uma distância impossível fica depois de todas as grelhas.
pub(crate) fn troco(d: f32, passo: f32) -> usize {
    (f64::from(d) / f64::from(passo)).floor().clamp(0.0, 1.0e6) as usize
}

/// Uma distância que pode ser desta pista (o carro pode passar um pouco do comprimento dela
/// antes de a volta mudar). Uma só impossível não pode calar o resto da volta.
pub(crate) fn na_pista(d: f32, pontos: usize) -> bool {
    d >= 0.0 && d <= (pontos + 40) as f32 * PASSO_RAPIDO_M as f32
}

fn por<T: Valor>(coluna: &mut [T], k: usize, v: f32) {
    if let Some(p) = coluna.get_mut(k) {
        *p = T::de_f64(f64::from(v));
    }
}

fn ler<T: Valor>(coluna: &[T], k: usize) -> f32 {
    coluna
        .get(k)
        .and_then(|v| v.valor())
        .map_or(f32::NAN, |v| v.para_i64() as f32)
}

fn por_rapidos(c: &mut Canais, k: usize, v: &[f32; RAPIDOS]) {
    por(&mut c.rpm, k, v[0]);
    por(&mut c.g_lat, k, v[1]);
    por(&mut c.g_long, k, v[2]);
    por(&mut c.ers_kj, k, v[3]);
    por(&mut c.ice_kw, k, v[4]);
    por(&mut c.mguk_kw, k, v[5]);
    por(&mut c.ers_modo, k, v[6]);
    por(&mut c.drs, k, v[7]);
    por(&mut c.aero, k, v[8]);
    por(&mut c.ultrapassagem, k, v[9]);
}

fn ler_rapidos(c: &Canais, k: usize) -> [f32; RAPIDOS] {
    [
        ler(&c.rpm, k),
        ler(&c.g_lat, k),
        ler(&c.g_long, k),
        ler(&c.ers_kj, k),
        ler(&c.ice_kw, k),
        ler(&c.mguk_kw, k),
        ler(&c.ers_modo, k),
        ler(&c.drs, k),
        ler(&c.aero, k),
        ler(&c.ultrapassagem, k),
    ]
}

fn por_lentos(c: &mut Canais, k: usize, v: &[f32; LENTOS]) {
    por(&mut c.motor_c, k, v[0]);
    for r in 0..4 {
        por(&mut c.pneu_sup_c[r], k, v[1 + r]);
        por(&mut c.pneu_int_c[r], k, v[5 + r]);
        por(&mut c.travao_c[r], k, v[9 + r]);
        por(&mut c.pressao_psi[r], k, v[13 + r]);
    }
}

fn ler_lentos(c: &Canais, k: usize) -> [f32; LENTOS] {
    let mut v = [f32::NAN; LENTOS];
    v[0] = ler(&c.motor_c, k);
    for r in 0..4 {
        v[1 + r] = ler(&c.pneu_sup_c[r], k);
        v[5 + r] = ler(&c.pneu_int_c[r], k);
        v[9 + r] = ler(&c.travao_c[r], k);
        v[13 + r] = ler(&c.pressao_psi[r], k);
    }
    v
}

/// Os maiores valores das amostras em cada troço de um passo (0 = nenhum). Por troço, e não um só
/// número, para um flashback poder tirar os do que se desfez.
#[derive(Debug, Clone, Default)]
struct Maximos {
    rpm: Vec<u16>,
    motor: Vec<u8>,
    pneu: [Vec<u8>; 4],
    travao: [Vec<u16>; 4],
}

fn subir<T: Valor + PartialOrd>(coluna: &mut [T], k: usize, v: f32) {
    let v = T::de_f64(f64::from(v));
    if let Some(m) = coluna.get_mut(k)
        && !v.ausente()
        && v > *m
    {
        *m = v;
    }
}

fn maior<T: Valor + Ord>(coluna: &[T]) -> Option<T> {
    coluna.iter().copied().max().filter(|m| m.para_i64() > 0)
}

/// Uma leitura e a distância a que se fez.
type Lida<T> = Option<(f32, T)>;

/// Depois de um flashback para `d`: o que se leu à frente não aconteceu.
fn cortar<T>(l: &mut Lida<T>, d: f32) {
    if l.as_ref().is_some_and(|(x, _)| *x > d) {
        *l = None;
    }
}

/// Uma volta do piloto.
#[derive(Debug, Clone)]
pub(crate) struct Volta {
    pub numero: u8,
    canais: Canais,
    maximos: Maximos,
    ant: Option<Amostra>,
    ini_estado: Lida<Estado>,
    ini_danos: Lida<Danos>,
    fim_estado: Lida<Estado>,
    fim_danos: Lida<Danos>,
    energia: Lida<EnergiaVolta>,
    /// Está agora na via das boxes.
    dentro: bool,
    /// Já lá estava no primeiro instante que se viu desta volta.
    comecou_dentro: Option<bool>,
    /// Distância a que se viu primeiro na via das boxes.
    boxes_m: Option<f32>,
    /// Mudou o índice do piloto (ou passou a assistir) a meio: esta volta não tem extras.
    pub estragada: bool,
    /// Já saiu para a app (fica até o lugar ser preciso, para um flashback a poder reabrir).
    pub emitida: bool,
    /// O carro do piloto e a classificação quando ele cruzou a meta (0 = não se sabe).
    pub eu: usize,
    pub posicoes: [u8; drivingai_telemetry_f1::MAX_CARS],
}

impl Volta {
    /// Reserva as grelhas de uma volta (uma vez por sessão: ver [`Self::recomecar`]).
    pub fn reservada(nr: usize, nl: usize) -> Self {
        Self {
            numero: 0,
            canais: Canais::reservados(nr, nl),
            maximos: Maximos {
                rpm: vec![0; nr],
                motor: vec![0; nl],
                pneu: std::array::from_fn(|_| vec![0; nl]),
                travao: std::array::from_fn(|_| vec![0; nl]),
            },
            ant: None,
            ini_estado: None,
            ini_danos: None,
            fim_estado: None,
            fim_danos: None,
            energia: None,
            dentro: false,
            comecou_dentro: None,
            boxes_m: None,
            estragada: false,
            emitida: false,
            eu: 0,
            posicoes: [0; drivingai_telemetry_f1::MAX_CARS],
        }
    }

    /// Esquece tudo sem largar a memória: é a volta `numero`.
    pub fn recomecar(&mut self, numero: u8) {
        self.cortar_grelhas(None);
        self.numero = numero;
        self.ant = None;
        self.ini_estado = None;
        self.ini_danos = None;
        self.fim_estado = None;
        self.fim_danos = None;
        self.energia = None;
        self.dentro = false;
        self.comecou_dentro = None;
        self.boxes_m = None;
        self.estragada = false;
        self.emitida = false;
        self.posicoes = [0; drivingai_telemetry_f1::MAX_CARS];
    }

    pub fn bytes(&self) -> usize {
        let m = &self.maximos;
        self.canais.bytes()
            + m.rpm.len() * 2
            + m.motor.len()
            + m.pneu.iter().map(Vec::len).sum::<usize>()
            + m.travao.iter().map(|t| t.len() * 2).sum::<usize>()
    }

    /// O carro está (ou não) na via das boxes, a `d` metros da meta.
    pub fn boxes(&mut self, dentro: bool, d: f32) {
        self.comecou_dentro.get_or_insert(dentro);
        self.dentro = dentro;
        if dentro && self.boxes_m.is_none() {
            self.boxes_m = Some(d);
        }
    }

    pub fn amostra(&mut self, s: Amostra) {
        // Sem grelha (não se sabe a pista) não há nada a escrever.
        if self.canais.rpm.is_empty() || !na_pista(s.d, self.canais.rpm.len()) {
            return;
        }
        let (de, folga) = match &self.ant {
            Some(a) if s.d < a.d + PASSO_MIN_M => return,
            Some(a) => (a.d, false),
            // Antes da primeira amostra, só o que está mesmo ao pé dela.
            None => (s.d - PONTAS_M, true),
        };
        let encher = |passo: f32, n: usize, por: &mut dyn FnMut(usize, f32)| {
            // Com `folga`, o ponto exatamente a 5 m ainda conta.
            let mut k = if de < 0.0 { 0 } else { troco(de, passo) };
            if !folga || (k as f32) * passo < de {
                k += 1;
            }
            while k < n && k as f32 * passo <= s.d {
                por(k, k as f32 * passo);
                k += 1;
            }
        };
        let (nr, nl) = (self.canais.rpm.len(), self.canais.motor_c.len());
        match self.ant {
            None => {
                encher(RAPIDO, nr, &mut |k, _| {
                    por_rapidos(&mut self.canais, k, &s.rapidos);
                });
                encher(LENTO, nl, &mut |k, _| {
                    por_lentos(&mut self.canais, k, &s.lentos);
                });
            }
            Some(a) if s.d - a.d <= MAX_BURACO_M => {
                let f = |p: f32| (p - a.d) / (s.d - a.d);
                encher(RAPIDO, nr, &mut |k, p| {
                    let v = std::array::from_fn(|i| {
                        entre(a.rapidos[i], s.rapidos[i], f(p), i >= CONTINUOS)
                    });
                    por_rapidos(&mut self.canais, k, &v);
                });
                encher(LENTO, nl, &mut |k, p| {
                    let v = std::array::from_fn(|i| entre(a.lentos[i], s.lentos[i], f(p), false));
                    por_lentos(&mut self.canais, k, &v);
                });
            }
            // Um buraco: os pontos do meio ficam como estão, ausentes.
            Some(_) => {}
        }
        self.contar_maximos(&s);
        self.ant = Some(s);
    }

    fn contar_maximos(&mut self, s: &Amostra) {
        let m = &mut self.maximos;
        // Um carro pode passar uns metros do comprimento da pista antes de a volta mudar.
        let kr = troco(s.d, RAPIDO).min(m.rpm.len().saturating_sub(1));
        let kl = troco(s.d, LENTO).min(m.motor.len().saturating_sub(1));
        subir(&mut m.rpm, kr, s.rapidos[0]);
        subir(&mut m.motor, kl, s.lentos[0]);
        for r in 0..4 {
            subir(&mut m.pneu[r], kl, s.lentos[5 + r]);
            subir(&mut m.travao[r], kl, s.lentos[9 + r]);
        }
    }

    fn vale_para_inicio(&self, d: f32) -> bool {
        d <= INICIO_M || self.comecou_dentro == Some(true)
    }

    pub fn estado(&mut self, d: f32, e: Estado, energia: Option<EnergiaVolta>) {
        if d.is_nan() || d < 0.0 {
            return;
        }
        if let Some(x) = energia {
            self.energia = Some((d, x));
        }
        // Na via das boxes os pneus já podem ser outros: o fim fica no que era antes.
        if self.dentro {
            return;
        }
        if self.ini_estado.is_none() && self.vale_para_inicio(d) {
            self.ini_estado = Some((d, e));
        }
        self.fim_estado = Some((d, e));
    }

    pub fn danos(&mut self, d: f32, x: Danos) {
        if d.is_nan() || d < 0.0 || self.dentro {
            return;
        }
        if self.ini_danos.is_none() && self.vale_para_inicio(d) {
            self.ini_danos = Some((d, x));
        }
        self.fim_danos = Some((d, x));
    }

    /// A volta acabou: a última amostra vale até 5 m para a frente dela.
    pub fn acabar(&mut self) {
        let Some(a) = self.ant else { return };
        let ate = a.d + PONTAS_M;
        let mut k = troco(a.d, RAPIDO) + 1;
        while k < self.canais.rpm.len() && k as f32 * RAPIDO <= ate {
            por_rapidos(&mut self.canais, k, &a.rapidos);
            k += 1;
        }
        let mut k = troco(a.d, LENTO) + 1;
        while k < self.canais.motor_c.len() && k as f32 * LENTO <= ate {
            por_lentos(&mut self.canais, k, &a.lentos);
            k += 1;
        }
    }

    /// Flashback para `d` metros: o que está à frente deixa de existir. A volta pode continuar.
    pub fn recuar(&mut self, d: f32) {
        self.cortar_grelhas(Some(d));
        // Continua a partir do último ponto que ficou (é um valor medido, não um inventado).
        let (k, kl) = (troco(d, RAPIDO), troco(d, LENTO));
        self.ant = (0..self.canais.rpm.len().min(k + 1))
            .rev()
            .take((MAX_BURACO_M / RAPIDO) as usize + 1)
            .map(|k| (k, ler_rapidos(&self.canais, k)))
            .find(|(_, v)| v.iter().any(|x| !x.is_nan()))
            .map(|(k, rapidos)| Amostra {
                d: k as f32 * RAPIDO,
                rapidos,
                // Os lentos do último ponto lento: mudam devagar e estão a 20 m, no máximo.
                lentos: ler_lentos(&self.canais, troco(k as f32 * RAPIDO, LENTO)),
            });
        // O troço a meio perde o que lá estava à frente de `d`; fica o valor do início dele.
        let v = ler_rapidos(&self.canais, k);
        subir(&mut self.maximos.rpm, k, v[0]);
        let v = ler_lentos(&self.canais, kl);
        subir(&mut self.maximos.motor, kl, v[0]);
        for r in 0..4 {
            subir(&mut self.maximos.pneu[r], kl, v[5 + r]);
            subir(&mut self.maximos.travao[r], kl, v[9 + r]);
        }
        cortar(&mut self.ini_estado, d);
        cortar(&mut self.ini_danos, d);
        cortar(&mut self.fim_estado, d);
        cortar(&mut self.fim_danos, d);
        cortar(&mut self.energia, d);
        self.boxes_m = self.boxes_m.filter(|&b| b <= d);
        self.emitida = false;
    }

    /// Apaga os pontos depois de `d` (todos, sem `d`) e os máximos a partir do troço de `d`.
    fn cortar_grelhas(&mut self, d: Option<f32>) {
        fn apagar<T: Valor>(c: &mut [T], desde: usize) {
            let n = c.len();
            c[desde.min(n)..].fill(T::AUSENTE);
        }
        fn zeros<T: Valor>(c: &mut [T], desde: usize) {
            let n = c.len();
            c[desde.min(n)..].fill(T::de_f64(0.0));
        }
        let ponto = |passo: f32| d.map_or(0, |d| troco(d, passo) + 1);
        let bloco = |passo: f32| d.map_or(0, |d| troco(d, passo));
        let c = &mut self.canais;
        let k = ponto(RAPIDO);
        apagar(&mut c.rpm, k);
        apagar(&mut c.g_lat, k);
        apagar(&mut c.g_long, k);
        apagar(&mut c.ers_kj, k);
        apagar(&mut c.ers_modo, k);
        apagar(&mut c.ice_kw, k);
        apagar(&mut c.mguk_kw, k);
        apagar(&mut c.drs, k);
        apagar(&mut c.aero, k);
        apagar(&mut c.ultrapassagem, k);
        let kl = ponto(LENTO);
        apagar(&mut c.motor_c, kl);
        for r in 0..4 {
            apagar(&mut c.pneu_sup_c[r], kl);
            apagar(&mut c.pneu_int_c[r], kl);
            apagar(&mut c.travao_c[r], kl);
            apagar(&mut c.pressao_psi[r], kl);
        }
        let m = &mut self.maximos;
        zeros(&mut m.rpm, bloco(RAPIDO));
        zeros(&mut m.motor, bloco(LENTO));
        for r in 0..4 {
            zeros(&mut m.pneu[r], bloco(LENTO));
            zeros(&mut m.travao[r], bloco(LENTO));
        }
    }

    /// Os canais com algum valor, para o ficheiro.
    pub fn canais(&self) -> Canais {
        self.canais.com_valores()
    }

    pub fn linha(&self) -> LinhaCarro {
        let m = &self.maximos;
        let lido = |e: Lida<Estado>, d: Lida<Danos>| Momento {
            estado: e.map_or_else(Default::default, |x| x.1),
            danos: d.map_or_else(Default::default, |x| x.1),
        };
        LinhaCarro {
            boxes: self.boxes_m.is_some(),
            ini: lido(self.ini_estado, self.ini_danos),
            fim: lido(self.fim_estado, self.fim_danos),
            energia: self.energia.map_or_else(Default::default, |x| x.1),
            rpm_max: maior(&m.rpm),
            motor_max_c: maior(&m.motor),
            pneu_max_c: std::array::from_fn(|r| maior(&m.pneu[r])),
            travao_max_c: std::array::from_fn(|r| maior(&m.travao[r])),
        }
    }
}
