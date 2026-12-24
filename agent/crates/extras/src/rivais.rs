//! O traçado dos outros carros (F1 25): por carro, a volta que vai a meio e a última completa, e
//! uma cópia da volta mais rápida da sessão. Tudo em grelhas reservadas uma vez.

use drivingai_telemetry_f1::MAX_CARS;

use crate::formato::{ESTADO_ANULADA, ESTADO_BOXES, MAX_TEMPO_MS, PASSO_RAPIDO_M, Rival, Valor};
use crate::piloto::{MAX_BURACO_M, PASSO_MIN_M, PONTAS_M, entre, na_pista, troco};

/// Uma volta é completa se tiver amostras a isto (m) das duas pontas, como as do piloto.
const PONTAS_COMPLETA_M: f32 = 60.0;
const PASSO: f32 = PASSO_RAPIDO_M as f32;

/// Um rival num ponto da pista, já na unidade do ficheiro; NaN = não se sabe.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ponto {
    pub d: f32,
    pub t: f32,
    pub v: f32,
    pub a: f32,
    pub b: f32,
    pub m: f32,
}

#[derive(Debug, Clone)]
struct Traco {
    volta: Option<u8>,
    /// Instante da sessão (ms) em que a volta começou.
    inicio_ms: f64,
    /// Instante da sessão (ms) em que acabou (só nas completas).
    fim_ms: f64,
    anulada: bool,
    /// Tempo de volta (ms) a que se viu primeiro nas boxes.
    boxes_ms: Option<f64>,
    /// O tempo oficial, quando o jogo o dá.
    tempo_ms: Option<u32>,
    ant: Option<Ponto>,
    t: Vec<u32>,
    v: Vec<u16>,
    a: Vec<u8>,
    b: Vec<u8>,
    m: Vec<i8>,
}

impl Traco {
    fn reservado(nr: usize) -> Self {
        Self {
            volta: None,
            inicio_ms: 0.0,
            fim_ms: 0.0,
            anulada: false,
            boxes_ms: None,
            tempo_ms: None,
            ant: None,
            t: vec![u32::AUSENTE; nr],
            v: vec![u16::AUSENTE; nr],
            a: vec![u8::AUSENTE; nr],
            b: vec![u8::AUSENTE; nr],
            m: vec![i8::AUSENTE; nr],
        }
    }

    fn bytes(&self) -> usize {
        self.t.len() * 9
    }

    /// Esquece tudo sem largar a memória.
    fn recomecar(&mut self, volta: Option<u8>, inicio_ms: f64) {
        self.apagar_desde(0);
        self.volta = volta;
        self.inicio_ms = inicio_ms;
        self.fim_ms = 0.0;
        self.anulada = false;
        self.boxes_ms = None;
        self.tempo_ms = None;
        self.ant = None;
    }

    /// Copia `de` para a memória que já se tem.
    fn copiar(&mut self, de: &Self) {
        self.volta = de.volta;
        self.inicio_ms = de.inicio_ms;
        self.fim_ms = de.fim_ms;
        self.anulada = de.anulada;
        self.boxes_ms = de.boxes_ms;
        self.tempo_ms = de.tempo_ms;
        self.ant = de.ant;
        self.t.copy_from_slice(&de.t);
        self.v.copy_from_slice(&de.v);
        self.a.copy_from_slice(&de.a);
        self.b.copy_from_slice(&de.b);
        self.m.copy_from_slice(&de.m);
    }

    fn apagar_desde(&mut self, k: usize) {
        let k = k.min(self.t.len());
        self.t[k..].fill(u32::AUSENTE);
        self.v[k..].fill(u16::AUSENTE);
        self.a[k..].fill(u8::AUSENTE);
        self.b[k..].fill(u8::AUSENTE);
        self.m[k..].fill(i8::AUSENTE);
    }

    fn por(&mut self, k: usize, p: &Ponto) {
        if k >= self.t.len() {
            return;
        }
        self.t[k] = u32::de_f64(f64::from(p.t));
        self.v[k] = u16::de_f64(f64::from(p.v));
        self.a[k] = u8::de_f64(f64::from(p.a));
        self.b[k] = u8::de_f64(f64::from(p.b));
        self.m[k] = i8::de_f64(f64::from(p.m));
    }

    fn ler(&self, k: usize) -> Option<Ponto> {
        fn f<T: Valor>(v: T) -> f32 {
            v.valor().map_or(f32::NAN, |v| v.para_i64() as f32)
        }
        self.t.get(k)?.valor().map(|t| Ponto {
            d: k as f32 * PASSO,
            t: t as f32,
            v: f(self.v[k]),
            a: f(self.a[k]),
            b: f(self.b[k]),
            m: f(self.m[k]),
        })
    }

    fn amostra(&mut self, p: Ponto) {
        match self.ant {
            Some(a) if p.d < a.d + PASSO_MIN_M => return,
            Some(a) if p.d - a.d <= MAX_BURACO_M => {
                let mut k = troco(a.d, PASSO) + 1;
                while k < self.t.len() && k as f32 * PASSO <= p.d {
                    let d = k as f32 * PASSO;
                    let f = (d - a.d) / (p.d - a.d);
                    self.por(
                        k,
                        &Ponto {
                            d,
                            t: entre(a.t, p.t, f, false),
                            v: entre(a.v, p.v, f, false),
                            a: entre(a.a, p.a, f, false),
                            b: entre(a.b, p.b, f, false),
                            m: entre(a.m, p.m, f, true),
                        },
                    );
                    k += 1;
                }
            }
            Some(_) => {}
            None => {
                let de = (p.d - PONTAS_M).max(0.0);
                let mut k = troco(de, PASSO);
                if (k as f32) * PASSO < de {
                    k += 1;
                }
                while k < self.t.len() && k as f32 * PASSO <= p.d {
                    self.por(k, &p);
                    k += 1;
                }
            }
        }
        self.ant = Some(p);
    }

    /// A volta acabou: a última amostra vale até 5 m para a frente dela.
    fn acabar(&mut self, fim_ms: f64) {
        self.fim_ms = fim_ms;
        let Some(a) = self.ant else { return };
        let mut k = troco(a.d, PASSO) + 1;
        while k < self.t.len() && k as f32 * PASSO <= a.d + PONTAS_M {
            self.por(k, &a);
            k += 1;
        }
    }

    /// Amostras ao pé das duas pontas e nenhum buraco pelo meio (um buraco de mais de 20 m deixa
    /// sempre pontos ausentes; um menor, nunca).
    fn completa(&self, pista_m: f32) -> bool {
        let tem = |v: &u32| !v.ausente();
        let (Some(p), Some(u)) = (self.t.iter().position(tem), self.t.iter().rposition(tem)) else {
            return false;
        };
        p as f32 * PASSO <= PONTAS_COMPLETA_M
            && u as f32 * PASSO >= pista_m - PONTAS_COMPLETA_M
            && self.t[p..=u].iter().all(tem)
    }

    /// O flashback voltou a `ms` (instante da sessão), a meio desta volta: apaga o que se seguiu.
    fn recuar(&mut self, ms: f64) {
        let corte = ms - self.inicio_ms;
        let k = self
            .t
            .iter()
            .position(|&t| !t.ausente() && f64::from(t) > corte)
            .unwrap_or(self.t.len());
        self.apagar_desde(k);
        self.boxes_ms = self.boxes_ms.filter(|&b| b <= corte);
        self.anulada = false;
        // Continua a partir do último ponto que ficou.
        let ate = self.t.iter().rposition(|t| !t.ausente());
        self.ant = ate.and_then(|k| self.ler(k));
    }

    fn rival(&self, carro: usize, papeis: u8, anulada: bool, tempo_ms: Option<u32>) -> Rival {
        /// Uma coluna toda a zero numa volta inteira: o jogo não deu este valor.
        fn sem_zeros<T: Valor>(c: &[T]) -> Vec<T> {
            if c.iter().all(|v| v.ausente() || v.para_i64() == 0) {
                vec![T::AUSENTE; c.len()]
            } else {
                c.to_vec()
            }
        }
        let mut estado = 0;
        if self.anulada || anulada {
            estado |= ESTADO_ANULADA;
        }
        if self.boxes_ms.is_some() {
            estado |= ESTADO_BOXES;
        }
        Rival {
            carro: carro as u8,
            volta: self.volta.unwrap_or(0),
            papeis,
            estado,
            tempo_ms: tempo_ms.or(self.tempo_ms),
            t: self.t.clone(),
            v: sem_zeros(&self.v),
            a: sem_zeros(&self.a),
            b: sem_zeros(&self.b),
            m: self.m.clone(),
        }
    }
}

/// O que o LapData diz de um rival num instante.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Passagem {
    pub volta: u8,
    /// Tempo da volta em curso (ms).
    pub tempo_ms: u32,
    /// "Última volta" do jogo.
    pub ultima_ms: u32,
    pub anulada: bool,
    pub boxes: bool,
}

#[derive(Debug, Clone)]
struct CarroPista {
    atual: Traco,
    /// A última volta completa (`volta` a `None` = ainda não há).
    ultima: Traco,
    /// O tempo que o jogo dava como "última volta" antes de `ultima` acabar.
    antiga_ms: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct Pista {
    pista_m: f32,
    carros: Vec<CarroPista>,
    /// A volta mais rápida da sessão, se for de um rival e houver o traçado dela.
    rapida: Traco,
    rapida_de: usize,
}

impl Pista {
    pub fn reservada(pista_m: u16, nr: usize) -> Self {
        Self {
            pista_m: f32::from(pista_m),
            carros: (0..MAX_CARS)
                .map(|_| CarroPista {
                    atual: Traco::reservado(nr),
                    ultima: Traco::reservado(nr),
                    antiga_ms: 0,
                })
                .collect(),
            rapida: Traco::reservado(nr),
            rapida_de: 0,
        }
    }

    pub fn bytes(&self) -> usize {
        self.rapida.bytes()
            + self
                .carros
                .iter()
                .map(|c| c.atual.bytes() + c.ultima.bytes())
                .sum::<usize>()
    }

    /// O carro `i` em `agora_ms` (instante da sessão). Fecha a volta dele quando muda; devolve
    /// se acabou agora uma volta completa.
    pub fn passou(&mut self, i: usize, p: &Passagem, agora_ms: f64) -> bool {
        let pista_m = self.pista_m;
        let Some(c) = self.carros.get_mut(i) else {
            return false;
        };
        let mut completou = false;
        let inicio_ms = agora_ms - f64::from(p.tempo_ms);
        match c.atual.volta {
            // Na grelha o relógio da sessão já anda e o da volta ainda não: o princípio da volta 1 só
            // se sabe depois de os carros partirem.
            Some(n) if n == p.volta => c.atual.inicio_ms = inicio_ms,
            Some(n) if p.volta == n.wrapping_add(1) => {
                c.atual.acabar(inicio_ms);
                if c.atual.completa(pista_m) {
                    std::mem::swap(&mut c.atual, &mut c.ultima);
                    completou = true;
                }
                c.atual.recomecar(Some(p.volta), inicio_ms);
            }
            // A primeira vez que se vê, ou um salto: a volta fica sem princípio.
            _ => c.atual.recomecar(Some(p.volta), inicio_ms),
        }
        // O tempo oficial da última completa: o primeiro diferente do que o jogo já dava.
        if c.ultima.volta == Some(p.volta.wrapping_sub(1))
            && c.ultima.tempo_ms.is_none()
            && p.ultima_ms != c.antiga_ms
            && p.ultima_ms <= MAX_TEMPO_MS
            && c.ultima
                .ant
                .is_some_and(|a| f64::from(p.ultima_ms) >= f64::from(a.t))
        {
            c.ultima.tempo_ms = Some(p.ultima_ms);
        }
        if c.ultima.volta != Some(p.volta.wrapping_sub(1)) || c.ultima.tempo_ms.is_some() {
            c.antiga_ms = p.ultima_ms;
        }
        c.atual.anulada = p.anulada;
        if p.boxes && c.atual.boxes_ms.is_none() {
            c.atual.boxes_ms = Some(f64::from(p.tempo_ms));
        }
        completou
    }

    pub fn amostra(&mut self, i: usize, p: Ponto) {
        if let Some(c) = self.carros.get_mut(i)
            && c.atual.volta.is_some()
            && na_pista(p.d, c.atual.t.len())
        {
            c.atual.amostra(p);
        }
    }

    /// A última volta completa do carro `i`, se houver.
    pub fn ultima_volta(&self, i: usize) -> Option<u8> {
        self.carros.get(i)?.ultima.volta
    }

    /// A volta mais rápida da sessão é a `n` do carro `i`: guarda-se o traçado dela, se ainda cá
    /// estiver. Senão fica o que havia (quem o usa confere de quem é: [`Self::rapida_de`]).
    pub fn rapida(&mut self, i: usize, n: u8) {
        if self.rapida_de() != Some((i, n))
            && let Some(c) = self.carros.get(i)
            && c.ultima.volta == Some(n)
        {
            self.rapida.copiar(&c.ultima);
            self.rapida_de = i;
        }
    }

    /// O traçado para o ficheiro. `anulada` e `tempo` são o que o histórico do jogo diz da volta.
    pub fn bloco(
        &self,
        i: usize,
        da_rapida: bool,
        papeis: u8,
        historico: impl Fn(u8) -> (bool, Option<u32>),
    ) -> Option<Rival> {
        let t = if da_rapida {
            (self.rapida_de == i).then_some(&self.rapida)?
        } else {
            &self.carros.get(i)?.ultima
        };
        let n = t.volta?;
        let (anulada, tempo) = historico(n);
        // Um tempo menor do que a última amostra não pode ser desta volta.
        let tempo = tempo.filter(|&x| t.ant.is_none_or(|a| f64::from(x) >= f64::from(a.t)));
        Some(t.rival(i, papeis, anulada, tempo))
    }

    pub fn rapida_de(&self) -> Option<(usize, u8)> {
        self.rapida.volta.map(|n| (self.rapida_de, n))
    }

    /// O jogo voltou ao instante `ms` da sessão: o que se passou depois não aconteceu.
    pub fn recuar(&mut self, ms: f64) {
        for c in &mut self.carros {
            if c.ultima.volta.is_some() && c.ultima.fim_ms > ms {
                c.ultima.volta = None;
            }
            if c.atual.volta.is_some() {
                if c.atual.inicio_ms > ms {
                    c.atual.recomecar(None, 0.0);
                } else {
                    c.atual.recuar(ms);
                }
            }
        }
        if self.rapida.volta.is_some() && self.rapida.fim_ms > ms {
            self.rapida.volta = None;
        }
    }
}
