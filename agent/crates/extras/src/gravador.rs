//! O gravador dos extras: lê os pacotes à medida que chegam e, quando uma volta do piloto sai
//! para a app, entrega os extras dela.
//!
//! Corre no caminho da telemetria. A memória reserva-se quando se sabe o comprimento da pista, numa
//! sessão normal uma só vez (e nunca mais de `MAX_RESERVAS`); por pacote só se escrevem números em
//! grelhas que já existem.

use std::collections::VecDeque;

use drivingai_telemetry_f1::{
    CarDamage, CarStatus, CarTelemetry, Formula, Header, LapData, MAX_CARS, Packet, PacketLapData,
    PacketSession, SessionKind,
};

use crate::carro::{Danos, EnergiaVolta, Estado, LinhaCarro};
use crate::formato::{
    Ficheiro, MAX_COMPRIMENTO_M, PAPEL_FRENTE, PAPEL_LIDER, PAPEL_RAPIDA, PAPEL_TRAS,
    PASSO_LENTO_M, PASSO_RAPIDO_M, Rival, pontos,
};
use crate::piloto::{Amostra, LENTOS, RAPIDOS, Volta};
use crate::quadro::Quadro;
use crate::rivais::{Passagem, Pista, Ponto};

/// Um valor de outro pacote serve até esta idade (s de tempo de sessão).
const MAX_IDADE_S: f32 = 1.0;
/// Voltas do piloto já fechadas que se guardam: a que está à espera de sair e a que saiu há
/// pouco (um flashback pode reabri-la).
const FECHADAS: usize = 2;
/// Vezes que se reservam as grelhas numa sessão. Só mudam com o tipo dela ou com a pista: um jogo
/// (ou outro programa a mandar pacotes) que os mude sem parar não põe a app a reservar memória a
/// cada pacote; a sessão fica sem extras.
const MAX_RESERVAS: u8 = 8;
/// Na meta, a distância, o relógio e o número da volta não mudam sempre no mesmo pacote: durante
/// estes pacotes, no máximo, a distância pode ser ainda a do fim da volta anterior.
const PACOTES_NA_META: u8 = 60;
/// A isto (m) do fim da pista, uma distância que cai para a primeira metade é a passagem da meta.
const PERTO_DA_META_M: f32 = 100.0;
/// O relógio de uma volta não pode ter começado mais do que isto (ms) antes de se ver o fim da
/// anterior: se começou, ainda é o da anterior.
const FOLGA_DO_RELOGIO_MS: f64 = 2_000.0;

/// Os extras de uma volta do piloto, ainda por comprimir.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtrasVolta {
    pub numero: u8,
    /// `None` = sem canais nem rivais, ou não se sabe o comprimento da pista.
    pub ficheiro: Option<Ficheiro>,
    pub carro: LinhaCarro,
}

/// O que se leu e o instante da sessão (s) em que se leu.
type Lido<T> = Option<(f32, T)>;

impl ExtrasVolta {
    /// Tira os rivais desta volta (os dados dos outros carros foram desligados). O resto fica.
    pub fn sem_rivais(&mut self) {
        if let Some(f) = &mut self.ficheiro {
            f.rivais.clear();
        }
        if self.ficheiro.as_ref().is_some_and(|f| f.canais.vazios()) {
            self.ficheiro = None;
        }
    }
}

/// Um carro no último LapData.
#[derive(Debug, Clone, Copy, Default)]
struct NaVolta {
    em_pista: bool,
    /// NaN = o que o pacote diz não é um sítio desta volta (ver [`NaMeta`]).
    d: f32,
    /// O relógio da volta; `None` = é o de outra volta (ver [`NaMeta`]).
    t_ms: Option<u32>,
}

/// Onde um carro vai na volta dele, para nunca prender à volta errada o que se passa na meta: o
/// número novo pode vir ainda com a distância ou com o relógio do fim da volta, e o antigo já com os
/// do princípio da seguinte.
#[derive(Debug, Clone, Copy, Default)]
struct NaMeta {
    volta: Option<u8>,
    /// A última distância que era desta volta.
    d: Option<f32>,
    /// Pacotes que ainda podem trazer a distância da volta anterior.
    espera: u8,
    /// Já passou a meta e o número ainda não mudou: há quantos pacotes.
    passou: Option<u8>,
    /// O último relógio (ms) que era desta volta, e o instante da sessão (ms) em que se leu.
    t_ms: u32,
    visto_ms: f64,
    /// Até o relógio desta volta começar: o último instante em que se viu a anterior.
    anterior_ms: Option<f64>,
}

impl NaMeta {
    /// Passar para `d` metros da volta `n` é só passar a meta, com o número por mudar?
    fn e_a_meta(&self, n: u8, d: f32, pista_m: f32) -> bool {
        self.volta == Some(n)
            && d < pista_m / 2.0
            && self.d.is_some_and(|x| x > pista_m - PERTO_DA_META_M)
    }

    /// Onde o carro vai na volta dele em `agora_ms` (instante da sessão), só com o que é dela.
    fn ler(&mut self, l: &LapData, agora_ms: f64, pista_m: f32) -> NaVolta {
        let n = l.current_lap_num;
        if self.volta != Some(n) {
            let seguinte = self.volta.is_some_and(|v| v.checked_add(1) == Some(n));
            *self = Self {
                volta: Some(n),
                espera: if seguinte { PACOTES_NA_META } else { 0 },
                anterior_ms: seguinte.then_some(self.visto_ms),
                ..Self::default()
            };
        }
        NaVolta {
            em_pista: (2..=7).contains(&l.result_status),
            d: self.distancia(n, l.lap_distance_m, pista_m),
            t_ms: self.relogio(l.current_lap_time_ms, agora_ms, pista_m),
        }
    }

    /// O relógio `t_ms` recomeçou ao pé da meta: já é o da volta seguinte, com o resto por mudar.
    fn recomecou(&self, t_ms: u32, pista_m: f32) -> bool {
        self.d.is_some_and(|x| x > pista_m - PERTO_DA_META_M) && t_ms < self.t_ms
    }

    /// O relógio `t_ms`, se for o desta volta.
    fn relogio(&mut self, t_ms: u32, agora_ms: f64, pista_m: f32) -> Option<u32> {
        if self.passou.is_some() {
            return None;
        }
        let comecou = agora_ms - f64::from(t_ms);
        if self
            .anterior_ms
            .is_some_and(|a| comecou < a - FOLGA_DO_RELOGIO_MS)
        {
            return None;
        }
        if self.recomecou(t_ms, pista_m) {
            return None;
        }
        (self.anterior_ms, self.t_ms, self.visto_ms) = (None, t_ms, agora_ms);
        Some(t_ms)
    }

    /// A distância `d` da volta `n` numa pista de `pista_m`, ou NaN se não for dela.
    fn distancia(&mut self, n: u8, d: f32, pista_m: f32) -> f32 {
        if pista_m <= 0.0 || !d.is_finite() {
            return d;
        }
        if let Some(pacotes) = &mut self.passou {
            *pacotes = pacotes.saturating_add(1);
            return f32::NAN;
        }
        if self.espera > 0 && d > pista_m / 2.0 {
            self.espera -= 1;
            return f32::NAN;
        }
        if self.e_a_meta(n, d, pista_m) {
            self.passou = Some(0);
            return f32::NAN;
        }
        // Antes da meta (na grelha) a distância é negativa: ainda pode vir a antiga.
        if d >= 0.0 {
            self.espera = 0;
            self.d = Some(d);
        }
        d
    }
}

/// O que se usa da telemetria de um rival.
#[derive(Debug, Clone, Copy, Default)]
struct Pedais {
    v: u16,
    a: f32,
    b: f32,
    m: i8,
}

/// Valores que o jogo pode nunca dar: enquanto forem 0 a sessão inteira, não se sabem.
#[derive(Debug, Clone, Copy, Default)]
struct Vistos {
    ers: bool,
    mguh: bool,
    ice: bool,
    mguk: bool,
    drs: bool,
    desgaste: bool,
}

/// As grelhas de uma sessão, do tamanho da pista.
#[derive(Debug)]
struct Grelhas {
    pista_m: u16,
    /// Sem comprimento de pista possível não há pontos (nem ficheiro).
    com_pontos: bool,
    atual: Volta,
    /// Já se está a gravar `atual`.
    a_gravar: bool,
    /// Da mais antiga para a mais nova.
    fechadas: VecDeque<Volta>,
    livres: Vec<Volta>,
    /// Só com os dados dos outros carros ligados, no F1 25, e nunca no contrarrelógio.
    rivais: Option<Pista>,
}

/// Ver o topo do ficheiro.
#[derive(Debug, Default)]
pub struct Gravador {
    /// Guarda também os dados dos outros carros: o traçado dos rivais e o quadro (ver
    /// [`Gravador::com_concorrentes`]).
    concorrentes: bool,
    /// É o F1 25? Dos outros jogos só se sabe a rotação.
    f1: bool,
    uid: u64,
    tipo: Option<SessionKind>,
    /// O carro é de F1: tem ERS.
    com_ers: bool,
    a_assistir: bool,
    eu: Option<usize>,
    vistos: Vistos,
    grelhas: Option<Box<Grelhas>>,
    /// Quantas vezes já se reservaram nesta sessão.
    reservas: u8,
    quadro: Option<Box<Quadro>>,
    quadro_mudou: bool,
    /// Último LapData: instante (s) e os dois contadores do jogo.
    relogio: Option<(f32, u32, u32)>,
    /// Pacotes anteriores a este (contador que nunca recua) são de antes de um flashback.
    desde: Option<u32>,
    na_volta: [NaVolta; MAX_CARS],
    na_meta: [NaMeta; MAX_CARS],
    /// O relógio da volta do piloto voltou a zero ao passar a meta, sem o número mudar.
    recomecou: bool,
    /// O LapData e a telemetria do mesmo instante juntam-se uma vez só.
    volta_nova: bool,
    pedais: [Pedais; MAX_CARS],
    telemetria: Option<CarTelemetry>,
    telemetria_quadro: u32,
    telemetria_nova: bool,
    g: Lido<(f32, f32)>,
    estado: Lido<CarStatus>,
    /// (asa ativa, modo de ultrapassagem); só nos carros de 2026.
    aero: Lido<(u8, u8)>,
}

/// `v` se for possível; senão, "não se sabe".
fn lim(v: f32, min: f32, max: f32) -> f32 {
    if v.is_finite() && (min..=max).contains(&v) {
        v
    } else {
        f32::NAN
    }
}

pub(crate) fn nas_boxes(l: &LapData) -> bool {
    l.pit_status != 0 || l.pit_lane_timer_active || l.driver_status == 0
}

impl Grelhas {
    fn reservar(pista_m: u16, com_rivais: bool) -> Self {
        let n = pontos(pista_m, PASSO_RAPIDO_M, PASSO_LENTO_M);
        let (nr, nl) = n.unwrap_or((0, 0));
        let mut g = Self {
            pista_m,
            com_pontos: n.is_some(),
            atual: Volta::reservada(nr, nl),
            a_gravar: false,
            fechadas: VecDeque::with_capacity(FECHADAS + 1),
            livres: (0..FECHADAS).map(|_| Volta::reservada(nr, nl)).collect(),
            rivais: None,
        };
        if com_rivais {
            g.abrir_rivais();
        }
        g
    }

    fn abrir_rivais(&mut self) {
        let n = pontos(self.pista_m, PASSO_RAPIDO_M, PASSO_LENTO_M);
        self.rivais = n.map(|(nr, _)| Pista::reservada(self.pista_m, nr));
    }

    fn comecar(&mut self, numero: u8) {
        self.atual.recomecar(numero);
        self.a_gravar = true;
    }

    /// O piloto passou da volta `atual` para a seguinte.
    fn fechar(&mut self, seguinte: u8, eu: usize, posicoes: [u8; MAX_CARS]) {
        self.atual.acabar();
        self.atual.eu = eu;
        self.atual.posicoes = posicoes;
        // Há sempre lugar: são tantas as reservadas como as que se guardam, mais a atual.
        let nova = self.livres.pop().or_else(|| self.fechadas.pop_front());
        let Some(nova) = nova else { return };
        self.fechadas
            .push_back(std::mem::replace(&mut self.atual, nova));
        self.comecar(seguinte);
    }

    /// Flashback para `d` metros da volta `numero`.
    fn recuar(&mut self, numero: u8, d: f32) {
        if self.a_gravar && self.atual.numero == numero {
            self.atual.recuar(d);
            return;
        }
        // As voltas depois dessa não aconteceram; ela, se ainda cá estiver, reabre.
        let mut reaberta = None;
        while let Some(v) = self.fechadas.pop_back() {
            if v.numero == numero && reaberta.is_none() {
                reaberta = Some(v);
                break;
            }
            // Um número menor é de uma volta anterior: fica.
            if v.numero < numero {
                self.fechadas.push_back(v);
                break;
            }
            self.livres.push(v);
        }
        match reaberta {
            Some(mut v) => {
                v.recuar(d);
                self.livres.push(std::mem::replace(&mut self.atual, v));
                self.a_gravar = true;
            }
            None => self.comecar(numero),
        }
    }

    fn bytes(&self) -> usize {
        self.atual.bytes()
            + self.fechadas.iter().map(Volta::bytes).sum::<usize>()
            + self.livres.iter().map(Volta::bytes).sum::<usize>()
            + self.rivais.as_ref().map_or(0, Pista::bytes)
    }
}

impl Gravador {
    pub fn novo() -> Self {
        Self::default()
    }

    /// Sessão nova: esquece tudo. Sem isto, os pacotes de outra sessão ignoram-se.
    pub fn limpar(&mut self) {
        *self = Self {
            concorrentes: self.concorrentes,
            ..Self::default()
        };
    }

    /// Liga ou desliga os dados dos **outros** carros. Desligado por omissão: nem se reserva
    /// memória para eles. Os canais e a linha do carro do piloto não dependem disto.
    ///
    /// Desligar deita fora logo o que já havia; ligar a meio de uma sessão conta a partir daí,
    /// como abrir a app a meio dela.
    pub fn com_concorrentes(&mut self, ligado: bool) {
        if std::mem::replace(&mut self.concorrentes, ligado) == ligado {
            return;
        }
        if ligado {
            self.abrir_concorrentes();
        } else {
            self.quadro = None;
            self.quadro_mudou = false;
            if let Some(g) = &mut self.grelhas {
                g.rivais = None;
            }
        }
    }

    /// Esta sessão tem adversários de que se guarde alguma coisa? Só no F1 25, e nunca no
    /// contrarrelógio.
    fn com_adversarios(&self) -> bool {
        self.concorrentes
            && self.f1
            && !matches!(
                self.tipo,
                None | Some(SessionKind::TimeTrial | SessionKind::Unknown)
            )
    }

    fn abrir_concorrentes(&mut self) {
        if !self.com_adversarios() {
            return;
        }
        // Sem grelhas, a sessão ficou sem extras (ver [`MAX_RESERVAS`]).
        let Some(g) = &mut self.grelhas else { return };
        g.abrir_rivais();
        self.quadro = Some(Box::new(Quadro::novo(self.tipo == Some(SessionKind::Race))));
        self.quadro_mudou = false;
    }

    /// Bytes reservados nas grelhas e no quadro.
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.grelhas.as_ref().map_or(0, |g| g.bytes())
            + self.quadro.as_ref().map_or(0, |q| q.bytes())
    }

    /// Lê um pacote. `f1`: vem do F1 25 (e não de um jogo traduzido). `flashback`: a volta e a
    /// distância (m) para onde o jogo voltou, se foi este pacote que o mostrou.
    pub fn ler(&mut self, f1: bool, packet: &Packet, flashback: Option<(u8, f32)>) {
        let header = match packet {
            Packet::Motion(p) => &p.header,
            Packet::Session(p) => &p.header,
            Packet::LapData(p) => &p.header,
            Packet::Participants(p) => &p.header,
            Packet::CarTelemetry(p) => &p.header,
            Packet::CarStatus(p) => &p.header,
            Packet::FinalClassification(p) => &p.header,
            Packet::CarDamage(p) => &p.header,
            Packet::SessionHistory(p) => &p.header,
            Packet::LapPositions(p) => &p.header,
            Packet::CarTelemetry2(p) => &p.header,
            _ => return,
        };
        // Com o id a 0 os campos podem vir a 0 (bug do F1 25): não é uma sessão.
        if header.session_uid == 0 || !header.session_time.is_finite() {
            return;
        }
        if self.uid == 0 {
            self.uid = header.session_uid;
            self.f1 = f1;
        }
        // Outra sessão: espera por quem manda ([`Self::limpar`]), que antes ainda vem buscar a
        // última volta desta.
        if (self.uid, self.f1) != (header.session_uid, f1) {
            return;
        }
        // Chegou tarde: é de antes do flashback.
        if self
            .desde
            .is_some_and(|d| header.overall_frame_identifier < d)
        {
            return;
        }
        match packet {
            Packet::Session(p) => self.sessao(p),
            Packet::LapData(p) => self.voltas(p, flashback),
            Packet::CarTelemetry(p) => {
                for (x, c) in self.pedais.iter_mut().zip(&p.cars) {
                    *x = Pedais {
                        v: c.speed_kmh,
                        a: c.throttle,
                        b: c.brake,
                        m: c.gear,
                    };
                }
                self.telemetria = header.player_index().map(|i| p.cars[i]);
                self.telemetria_quadro = header.frame_identifier;
                self.telemetria_nova = true;
                self.juntar();
            }
            Packet::Motion(p) if f1 => {
                if let Some(i) = self.meu(header) {
                    let c = &p.cars[i];
                    self.g = Some((header.session_time, (c.g_lateral, c.g_longitudinal)));
                }
            }
            Packet::CarStatus(p) if f1 => {
                if let Some(q) = &mut self.quadro {
                    for (i, c) in p.cars.iter().enumerate() {
                        // Depois da meta e com o número por mudar, os pneus já têm mais uma volta do
                        // que a que acabou.
                        if self.na_volta[i].t_ms.is_some() {
                            q.idade(i, c.tyres_age_laps);
                        }
                    }
                }
                if let Some(i) = self.meu(header) {
                    self.meu_estado(header.session_time, &p.cars[i]);
                }
            }
            Packet::CarDamage(p) if f1 => {
                if let Some(i) = self.meu(header) {
                    self.meus_danos(&p.cars[i]);
                }
            }
            Packet::CarTelemetry2(p) if f1 => {
                if let Some(i) = self.meu(header) {
                    let c = &p.cars[i];
                    self.aero = c
                        .regulations_2026
                        .then_some((header.session_time, (c.active_aero_mode, c.overtake_active)));
                }
            }
            Packet::Participants(p) => {
                self.no_quadro(|q| q.participantes(p));
            }
            Packet::LapPositions(p) => {
                self.no_quadro(|q| q.posicoes(p));
            }
            Packet::FinalClassification(p) => {
                self.no_quadro(|q| q.classificacao(p));
            }
            Packet::SessionHistory(p) => {
                let mudou = self.no_quadro(|q| q.historia(p));
                if mudou {
                    self.guardar_mais_rapida();
                }
            }
            _ => {}
        }
    }

    /// O índice do piloto, se for ele a conduzir.
    fn meu(&self, header: &Header) -> Option<usize> {
        header
            .player_index()
            .filter(|&i| !self.a_assistir && self.eu.is_none_or(|eu| eu == i))
    }

    fn no_quadro(&mut self, f: impl FnOnce(&mut Quadro) -> bool) -> bool {
        let mudou = self.quadro.as_deref_mut().is_some_and(f);
        self.quadro_mudou |= mudou;
        mudou
    }

    fn sessao(&mut self, s: &PacketSession) {
        let tipo = SessionKind::from_f1(s.session_type);
        self.com_ers = Formula(s.formula).f1_tyres();
        if s.is_spectating && !self.a_assistir {
            self.estragar();
        }
        self.a_assistir = s.is_spectating;
        let mudou_tipo = self.tipo.replace(tipo) != Some(tipo);
        let com_quadro = self.com_adversarios();
        let pista_m = if s.track_length_m <= MAX_COMPRIMENTO_M {
            s.track_length_m
        } else {
            0
        };
        if !mudou_tipo && self.grelhas.as_ref().is_some_and(|g| g.pista_m == pista_m) {
            return;
        }
        // Largam-se as de antes primeiro: nunca há duas ao mesmo tempo.
        self.grelhas = None;
        if self.reservas == MAX_RESERVAS {
            self.quadro = None;
            self.quadro_mudou = false;
            return;
        }
        self.reservas += 1;
        self.grelhas = Some(Box::new(Grelhas::reservar(pista_m, com_quadro)));
        if mudou_tipo {
            self.quadro = com_quadro.then(|| Box::new(Quadro::novo(tipo == SessionKind::Race)));
            self.quadro_mudou = false;
        }
    }

    /// A volta em curso deixa de ter extras: a partir daqui os pacotes podem ser de outro carro.
    fn estragar(&mut self) {
        if let Some(g) = &mut self.grelhas
            && g.a_gravar
        {
            g.atual.estragada = true;
        }
    }

    fn voltas(&mut self, p: &PacketLapData, flashback: Option<(u8, f32)>) {
        let h = &p.header;
        let (agora, quadro, geral) = (
            h.session_time,
            h.frame_identifier,
            h.overall_frame_identifier,
        );
        // Um pacote fora de ordem não anda para trás no tempo de ninguém.
        if self.relogio.is_some_and(|(_, _, g)| geral < g) {
            return;
        }
        // O contador que nunca recua avançou, e o relógio da sessão recuou: é um flashback, mesmo
        // que o carro do piloto estivesse parado.
        let recuou = self.f1 && self.relogio.is_some_and(|(t, _, g)| geral > g && agora < t);
        let pista_m = self.grelhas.as_ref().map_or(0.0, |g| f32::from(g.pista_m));
        let na_linha = |(n, d): (u8, f32)| {
            self.eu.is_some_and(|i| {
                let m = &self.na_meta[i];
                m.e_a_meta(n, d, pista_m)
                    || (m.volta == Some(n)
                        && d > pista_m / 2.0
                        && m.recomecou(p.cars[i].current_lap_time_ms, pista_m))
            })
        };
        // O relógio da volta a zero, com o da sessão a andar: é a meta, não é um flashback.
        if !recuou && flashback.is_some_and(na_linha) {
            self.recomecou = true;
        } else if flashback.is_some() || recuou {
            self.recuar(p, flashback);
        }
        self.relogio = Some((agora, quadro, geral));

        let agora_ms = f64::from(agora) * 1_000.0;
        for ((x, m), l) in self.na_volta.iter_mut().zip(&mut self.na_meta).zip(&p.cars) {
            *x = m.ler(l, agora_ms, pista_m);
        }
        self.volta_nova = true;

        if let Some(i) = h.player_index()
            && !self.a_assistir
        {
            if self.eu.is_some_and(|eu| eu != i) {
                self.estragar();
            }
            self.eu = Some(i);
            self.no_quadro(|q| q.piloto(i));
            self.minha_volta(i, p);
        }
        let relogios = self.na_volta.map(|x| x.t_ms);
        self.no_quadro(|q| q.passagem(p, &relogios));
        self.passagem_dos_rivais(p);
        self.juntar();
    }

    fn minha_volta(&mut self, eu: usize, p: &PacketLapData) {
        let Some(g) = &mut self.grelhas else { return };
        let l = &p.cars[eu];
        let n = l.current_lap_num;
        let meta = &mut self.na_meta[eu];
        if let Some(pacotes) = meta.passou {
            // O que se segue à meta já não é desta volta. Mas se o relógio voltou a zero e o
            // número não muda, afinal o piloto recomeçou-a.
            if self.recomecou && pacotes >= PACOTES_NA_META {
                g.comecar(n);
                *meta = NaMeta::default();
                self.recomecou = false;
            }
            return;
        }
        self.recomecou = false;
        if !g.a_gravar {
            g.comecar(n);
        } else if g.atual.numero.checked_add(1) == Some(n) {
            let posicoes = std::array::from_fn(|i| {
                let c = &p.cars[i];
                if (2..=7).contains(&c.result_status) {
                    c.car_position
                } else {
                    0
                }
            });
            g.fechar(n, eu, posicoes);
        } else if g.atual.numero != n {
            // Um salto: não se viu esta volta começar.
            g.comecar(n);
        }
        // Sem um sítio desta volta, é porque ela está mesmo a começar.
        g.atual.boxes(nas_boxes(l), self.na_volta[eu].d.max(0.0));
    }

    fn passagem_dos_rivais(&mut self, p: &PacketLapData) {
        let eu = self.eu;
        let Some(pista) = self.grelhas.as_mut().and_then(|g| g.rivais.as_mut()) else {
            return;
        };
        let agora_ms = f64::from(p.header.session_time) * 1_000.0;
        let mut acabou = false;
        for (i, l) in p.cars.iter().enumerate() {
            // Sem o relógio da volta (na meta, um pacote que mistura duas) não se sabe quando ela
            // começou, nem quando acabou a anterior: espera-se pelo pacote que o traz.
            let NaVolta { em_pista, t_ms, .. } = self.na_volta[i];
            let Some(tempo_ms) = t_ms.filter(|_| em_pista && Some(i) != eu) else {
                continue;
            };
            let passagem = Passagem {
                volta: l.current_lap_num,
                tempo_ms,
                ultima_ms: l.last_lap_time_ms,
                anulada: l.current_lap_invalid,
                boxes: nas_boxes(l),
            };
            acabou |= pista.passou(i, &passagem, agora_ms);
        }
        if acabou {
            self.guardar_mais_rapida();
        }
    }

    /// Guarda o traçado da volta mais rápida da sessão enquanto ainda cá está.
    fn guardar_mais_rapida(&mut self) {
        if let Some((i, n)) = self.quadro.as_ref().and_then(|q| q.mais_rapida())
            && Some(i) != self.eu
            && let Some(pista) = self.grelhas.as_mut().and_then(|g| g.rivais.as_mut())
        {
            pista.rapida(i, n);
        }
    }

    fn recuar(&mut self, p: &PacketLapData, flashback: Option<(u8, f32)>) {
        let t = p.header.session_time;
        let ms = f64::from(t) * 1_000.0;
        self.desde = Some(p.header.overall_frame_identifier);
        self.na_meta = Default::default();
        self.recomecou = false;
        if let Some(g) = &mut self.grelhas {
            if let Some((numero, d)) = flashback
                && d.is_finite()
            {
                g.recuar(numero, d.max(0.0));
            }
            if let Some(r) = &mut g.rivais {
                r.recuar(ms);
            }
        }
        if let Some(q) = &mut self.quadro {
            q.recuar(ms, p);
            self.quadro_mudou = true;
        }
        // O que se leu "no futuro" já não é deste instante.
        fn cortar<T>(l: &mut Lido<T>, t: f32) {
            if l.as_ref().is_some_and(|x| x.0 > t) {
                *l = None;
            }
        }
        cortar(&mut self.g, t);
        cortar(&mut self.estado, t);
        cortar(&mut self.aero, t);
        self.telemetria_nova &= self.telemetria_quadro == p.header.frame_identifier;
    }

    fn meu_estado(&mut self, agora: f32, s: &CarStatus) {
        let v = &mut self.vistos;
        v.ers |= self.com_ers && s.ers_store_energy > 0.0;
        v.mguh |= s.ers_harvested_this_lap_mguh > 0.0;
        v.ice |= s.engine_power_ice != 0.0 && s.engine_power_ice.is_finite();
        v.mguk |= s.engine_power_mguk != 0.0 && s.engine_power_mguk.is_finite();
        v.drs |= s.drs_allowed;
        let (ers, mguh) = (v.ers && self.com_ers, v.mguh);
        self.estado = Some((agora, *s));
        // No contrarrelógio o jogo não conta combustível.
        let combustivel = self.tipo != Some(SessionKind::TimeTrial);
        let energia = ers.then(|| {
            let mut e = EnergiaVolta::ler(s);
            e.mguh = e.mguh.filter(|_| mguh);
            e
        });
        if let Some((d, volta)) = self.onde_estou() {
            volta.estado(d, Estado::ler(s, combustivel, ers), energia);
        }
    }

    fn meus_danos(&mut self, x: &CarDamage) {
        // No contrarrelógio o jogo não conta desgaste nem danos.
        if self.tipo == Some(SessionKind::TimeTrial) {
            return;
        }
        self.vistos.desgaste |= x.tyres_wear.iter().any(|w| w.is_finite() && *w > 0.0);
        let visto = self.vistos.desgaste;
        if let Some((d, volta)) = self.onde_estou() {
            volta.danos(d, Danos::ler(x, visto));
        }
    }

    /// A volta em curso do piloto e a distância a que ele vai.
    fn onde_estou(&mut self) -> Option<(f32, &mut Volta)> {
        let d = self.na_volta[self.eu?].d;
        let g = self.grelhas.as_mut().filter(|g| g.a_gravar)?;
        Some((d, &mut g.atual))
    }

    /// Junta a distância e os valores do mesmo instante do jogo, quando já há os dois.
    fn juntar(&mut self) {
        let Some((agora, quadro, _)) = self.relogio else {
            return;
        };
        if !(self.volta_nova && self.telemetria_nova && self.telemetria_quadro == quadro) {
            return;
        }
        self.volta_nova = false;
        self.telemetria_nova = false;
        if let Some(i) = self.eu
            && !self.a_assistir
            && let Some(t) = self.telemetria
        {
            self.vistos.drs |= t.drs;
            let s = self.amostra(self.na_volta[i].d, agora, &t);
            if let Some(g) = self.grelhas.as_mut().filter(|g| g.a_gravar) {
                g.atual.amostra(s);
            }
        }
        let Some(pista) = self.grelhas.as_mut().and_then(|g| g.rivais.as_mut()) else {
            return;
        };
        for (i, (l, x)) in self.na_volta.iter().zip(&self.pedais).enumerate() {
            let Some(t_ms) = l.t_ms.filter(|_| l.em_pista && Some(i) != self.eu) else {
                continue;
            };
            pista.amostra(
                i,
                Ponto {
                    d: l.d,
                    t: t_ms as f32,
                    v: lim(f32::from(x.v), 0.0, 500.0),
                    a: lim(x.a, 0.0, 1.0) * 200.0,
                    b: lim(x.b, 0.0, 1.0) * 200.0,
                    m: lim(f32::from(x.m), -1.0, 8.0),
                },
            );
        }
    }

    fn amostra(&self, d: f32, agora: f32, t: &CarTelemetry) -> Amostra {
        let mut rapidos = [f32::NAN; RAPIDOS];
        let mut lentos = [f32::NAN; LENTOS];
        // Um valor a 0 é "o jogo ainda não o escreveu": fica fora dos limites.
        rapidos[0] = lim(f32::from(t.engine_rpm), 1.0, 25_000.0);
        // Dos outros jogos não se sabe mais nada: os campos vêm a zero.
        if self.f1 {
            fn recente<T: Copy>(l: &Lido<T>, agora: f32) -> Option<T> {
                l.filter(|(t, _)| (agora - t).abs() <= MAX_IDADE_S)
                    .map(|(_, v)| v)
            }
            let v = &self.vistos;
            if let Some((lat, long)) = recente(&self.g, agora) {
                rapidos[1] = lim(lat, -50.0, 50.0) * 100.0;
                rapidos[2] = lim(long, -50.0, 50.0) * 100.0;
            }
            if let Some(s) = recente(&self.estado, agora) {
                if v.ers && self.com_ers {
                    rapidos[3] = lim(s.ers_store_energy / 1_000.0, 0.0, 10_000.0);
                    rapidos[6] = lim(f32::from(s.ers_deploy_mode), 0.0, 3.0);
                }
                if v.ice {
                    rapidos[4] = lim(s.engine_power_ice / 100.0, -20_000.0, 20_000.0);
                }
                if v.mguk {
                    rapidos[5] = lim(s.engine_power_mguk / 100.0, -20_000.0, 20_000.0);
                }
            }
            if v.drs {
                rapidos[7] = f32::from(u8::from(t.drs));
            }
            if let Some((asa, modo)) = recente(&self.aero, agora) {
                rapidos[8] = lim(f32::from(asa), 0.0, 1.0);
                rapidos[9] = lim(f32::from(modo), 0.0, 1.0);
            }
            lentos[0] = lim(f32::from(t.engine_temperature), 1.0, 250.0);
            for r in 0..4 {
                lentos[1 + r] = lim(f32::from(t.tyres_surface_temperature[r]), 1.0, 250.0);
                lentos[5 + r] = lim(f32::from(t.tyres_inner_temperature[r]), 1.0, 200.0);
                lentos[9 + r] = lim(f32::from(t.brakes_temperature[r]), 1.0, 2_000.0);
                lentos[13 + r] = lim(t.tyres_pressure_psi[r], 1.0, 100.0) * 100.0;
            }
        }
        Amostra { d, rapidos, lentos }
    }

    /// Os extras da volta `numero`, que saiu agora para a app com o tempo oficial `tempo_ms`.
    /// Cada volta só se entrega uma vez (outra vez só depois de um flashback a reabrir).
    pub fn volta(&mut self, numero: u8, tempo_ms: Option<u32>) -> Option<ExtrasVolta> {
        let g = self.grelhas.as_deref_mut()?;
        let v = g
            .fechadas
            .iter_mut()
            .rev()
            .find(|v| v.numero == numero && !v.emitida)?;
        v.emitida = true;
        if v.estragada {
            return None;
        }
        let (canais, carro, eu, posicoes) = (v.canais(), v.linha(), v.eu, v.posicoes);
        let (com_pontos, comprimento_m) = (g.com_pontos, g.pista_m);
        let ficheiro = com_pontos.then(|| Ficheiro {
            volta: numero,
            tempo_ms,
            comprimento_m,
            passo_rapido_m: PASSO_RAPIDO_M,
            passo_lento_m: PASSO_LENTO_M,
            canais,
            rivais: self.rivais(eu, &posicoes),
        });
        let ficheiro = ficheiro.filter(|f| !f.canais.vazios() || !f.rivais.is_empty());
        let extras = ExtrasVolta {
            numero,
            ficheiro,
            carro,
        };
        (extras.ficheiro.is_some() || extras.carro.json().is_some()).then_some(extras)
    }

    /// Os rivais que interessam, com a classificação do momento em que o piloto cruzou a meta.
    fn rivais(&self, eu: usize, posicoes: &[u8; MAX_CARS]) -> Vec<Rival> {
        let (Some(quadro), Some(pista)) = (
            &self.quadro,
            self.grelhas.as_ref().and_then(|g| g.rivais.as_ref()),
        ) else {
            return Vec::new();
        };
        // (carro, volta, é a cópia da mais rápida, papéis)
        let mut escolhidos: Vec<(usize, u8, bool, u8)> = Vec::with_capacity(4);
        let mut juntar = |carro: usize, volta: u8, copia: bool, papel: u8| match escolhidos
            .iter_mut()
            .find(|e| (e.0, e.1) == (carro, volta))
        {
            Some(e) => e.3 |= papel,
            None => escolhidos.push((carro, volta, copia, papel)),
        };
        let minha = posicoes[eu];
        if self.tipo == Some(SessionKind::Race) && minha > 0 {
            for (papel, posicao) in [
                (PAPEL_FRENTE, minha - 1),
                (PAPEL_TRAS, minha.saturating_add(1)),
                (PAPEL_LIDER, 1),
            ] {
                let carro = (0..MAX_CARS).find(|&i| i != eu && posicoes[i] == posicao);
                if let Some(i) = carro.filter(|_| posicao > 0)
                    && let Some(n) = pista.ultima_volta(i)
                {
                    juntar(i, n, false, papel);
                }
            }
        }
        if let Some((i, n)) = quadro.mais_rapida()
            && i != eu
            && pista.rapida_de() == Some((i, n))
        {
            juntar(i, n, true, PAPEL_RAPIDA);
        }
        escolhidos.sort_unstable_by_key(|e| (e.0, e.1));
        escolhidos
            .iter()
            .filter_map(|&(i, _, copia, papeis)| {
                pista.bloco(i, copia, papeis, |n| quadro.volta(i, n))
            })
            .collect()
    }

    /// O quadro dos concorrentes, se mudou desde a última vez que se pediu.
    pub fn quadro(&mut self) -> Option<Box<Quadro>> {
        std::mem::take(&mut self.quadro_mudou)
            .then(|| self.quadro.clone())
            .flatten()
    }

    /// O quadro mudou desde a última vez que se pediu.
    pub fn quadro_mudou(&self) -> bool {
        self.quadro_mudou
    }

    /// Já veio a classificação final desta sessão.
    pub fn acabou(&self) -> bool {
        self.quadro.as_ref().is_some_and(|q| q.acabou())
    }
}
