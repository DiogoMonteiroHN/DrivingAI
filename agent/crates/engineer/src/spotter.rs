//! Spotter (passo 3.5, parte 2): carros ao lado, carro parado ou lento à frente e bandeiras.
//!
//! Carros ao lado: avisa sempre, a tempo, quem chega a um lado que estava livre, e cala-se no
//! resto (o mesmo carro que sai e volta, "Livre." depois de uma passagem rápida). Um
//! simulador de pelotão nos testes (`tests/pelotao.rs`) conta as frases por volta e confirma
//! que nenhum aviso se perde nem se atrasa.
//!
//! Só usa telemetria publicada pelo jogo (no F1 25: posições e direções de todos os carros no
//! pacote de movimento, distância na volta de cada carro no pacote das voltas, zonas dos
//! comissários no pacote de sessão e os eventos de bandeira vermelha e de xadrez). Diz só
//! frases já gravadas nas 4 línguas (`spot.*`, `flag.*`; ver [`crate::speech`]).
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: o comprimento usado para "ao lado"
//! ([`CAR_LENGTH_M`]), as larguras ([`SIDE_MIN_M`], [`SIDE_MAX_M`]), o sentido de
//! `right_dir` (assume-se que aponta para a direita do carro, como diz a especificação da EA) e
//! se os tempos de "Livre." e "Ainda lá está." ([`CLEAR_AFTER_MS`], [`STILL_THERE_MS`]) sabem
//! bem em corrida.

use crate::arbiter::Priority;

/// Comprimento de um carro (m): dois carros "estão ao lado" se a distância entre eles na
/// direção do carro do piloto for menor do que isto. F1 2026: ~5,6 m (⚠️ por confirmar).
pub const CAR_LENGTH_M: f32 = 5.6;
/// Distância lateral mínima (m) para ser "ao lado" (menos do que isto é à frente ou atrás,
/// ou um toque, e não se diz).
pub const SIDE_MIN_M: f32 = 0.5;
/// Distância lateral máxima (m): mais longe do que isto não é o carro do lado.
pub const SIDE_MAX_M: f32 = 5.0;
/// Diferença de altura máxima (m): pontes e pistas que se cruzam não contam.
pub const HEIGHT_MAX_M: f32 = 4.0;
/// Velocidade mínima do piloto (m/s, ~40 km/h): parado ou nas boxes não há spotter.
pub const MIN_SPEED_MS: f32 = 11.0;
/// Um carro ao lado tem de estar lá este tempo (ms) antes de se dizer.
pub const SIDE_HOLD_MS: u64 = 100;
/// Um lado só conta como livre depois deste tempo (ms) sem ninguém, para não dizer livre/ao
/// lado em ciclo.
pub const CLEAR_HOLD_MS: u64 = 400;
/// "Livre." só se diz depois de uma luta com este tempo (ms) lado a lado, e só se o carro
/// ficou para trás do piloto, onde ele não o vê. Uma passagem rápida ou um carro que seguiu
/// em frente veem-se: não se diz nada.
pub const CLEAR_AFTER_MS: u64 = 3_000;
/// Para dizer "Livre." o carro tem de estar mais longe do que isto (m) na direção do carro do
/// piloto: a meio metro do para-choques ainda não há lugar para mudar de linha.
pub const CLEAR_LENGTH_M: f32 = 7.0;
/// O mesmo carro que sai e volta ao mesmo lado antes deste tempo (ms) não se repete: o piloto
/// foi avisado e não ouviu "Livre.". Outro carro diz-se sempre.
pub const SAME_CAR_BACK_MS: u64 = 3_000;
/// "Livre." espera este tempo (ms) depois de um aviso, para nunca ficar no lugar dele.
pub const CLEAR_GAP_MS: u64 = 1_500;
/// "Ainda lá está." depois deste tempo (ms) lado a lado sem sair (uma vez por cada aviso).
pub const STILL_THERE_MS: u64 = 10_000;
/// Validade de "Livre." e de "Ainda lá está." (ms): ditos tarde já não servem.
pub const SIDE_TTL_MS: u64 = 1_500;
/// Validade de um aviso de carro ao lado (ms). Pode esperar por outra frase de segurança; se o
/// carro sair entretanto, o aviso é retirado ([`SpotCall::withdraw`]).
pub const WARNING_TTL_MS: u64 = 4_000;

/// Chave das frases de lado (a nova toma o lugar da que espera ou da que está a ser dita).
pub const SIDE_KEY: &str = "spotter.lado";

/// Carro parado: abaixo desta velocidade (m/s, ~15 km/h).
pub const STOPPED_MS: f32 = 4.2;
/// Carro parado ou lento: só se está à frente entre estas distâncias na volta (m).
pub const AHEAD_MIN_M: f32 = 30.0;
pub const AHEAD_MAX_M: f32 = 400.0;
/// Carro lento: o piloto vai a mais do que isto (m/s, ~120 km/h)…
pub const SLOW_PLAYER_MIN_MS: f32 = 33.3;
/// … e o outro vai a menos do que esta fração da velocidade da volta de referência do
/// piloto **no ponto onde o outro está** (uma curva lenta não é um carro lento).
pub const SLOW_RATIO: f32 = 0.5;
/// Entre dois avisos de carro parado (ms), mesmo que sejam carros diferentes (acidente
/// com vários carros: diz-se uma vez).
pub const STOPPED_GAP_MS: u64 = 10_000;
/// O mesmo carro parado ou lento não se repete antes deste tempo (ms).
pub const SAME_CAR_MS: u64 = 30_000;
/// A mesma bandeira amarela no mesmo setor não se repete antes deste tempo (ms).
pub const YELLOW_REPEAT_MS: u64 = 20_000;
/// A bandeira azul só se repete depois deste tempo (ms), se ainda (ou outra vez) lá estiver.
pub const BLUE_REPEAT_MS: u64 = 30_000;

/// Frases (iguais ao catálogo PT-PT, `agent/voice/catalog/pt-PT.yaml`).
pub const LEFT: &str = "Carro do lado esquerdo.";
pub const RIGHT: &str = "Carro do lado direito.";
pub const THREE_WIDE: &str = "Três lado a lado.";
pub const STILL_THERE: &str = "Ainda lá está.";
pub const CLEAR: &str = "Livre.";
pub const CLEAR_LEFT: &str = "Livre à esquerda.";
pub const CLEAR_RIGHT: &str = "Livre à direita.";
pub const CAR_STOPPED: &str = "Carro parado na pista, cuidado.";
pub const SLOW_CAR: &str = "Carro lento à frente.";
pub const YELLOW: [&str; 3] = [
    "Bandeira amarela no setor um.",
    "Bandeira amarela no setor dois.",
    "Bandeira amarela no setor três.",
];
pub const TRACK_CLEAR: &str = "Pista livre.";
pub const RED_FLAG: &str = "Bandeira vermelha, volta às boxes.";
pub const CHEQUERED: &str = "Bandeira de xadrez.";
pub const BLUE: &str = "Bandeira azul, deixa passar.";
pub const SAFETY_CAR_IN: &str = "Safety Car a recolher nesta volta.";
pub const VSC_ENDING: &str = "Virtual Safety Car a terminar.";

/// Todas as frases do spotter e o pedaço gravado de cada uma.
pub const PHRASES: [(&str, &str); 18] = [
    (LEFT, "spot.left"),
    (RIGHT, "spot.right"),
    (THREE_WIDE, "spot.three_wide"),
    (STILL_THERE, "spot.still_there"),
    (CLEAR, "spot.clear"),
    (CLEAR_LEFT, "spot.clear_left"),
    (CLEAR_RIGHT, "spot.clear_right"),
    (CAR_STOPPED, "spot.car_stopped"),
    (SLOW_CAR, "spot.slow_car"),
    (YELLOW[0], "flag.yellow.1"),
    (YELLOW[1], "flag.yellow.2"),
    (YELLOW[2], "flag.yellow.3"),
    (TRACK_CLEAR, "flag.track_clear"),
    (RED_FLAG, "flag.red"),
    (CHEQUERED, "flag.chequered"),
    (BLUE, "flag.blue"),
    (SAFETY_CAR_IN, "flag.safety_car_in"),
    (VSC_ENDING, "flag.vsc_ending"),
];

/// O que o spotter tem a dizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotCall {
    /// Chave da mensagem (a mais nova com a mesma chave substitui a que está à espera).
    pub key: &'static str,
    pub text: &'static str,
    pub priority: Priority,
    pub ttl_ms: u64,
    /// Qualquer frase de segurança nova a pode cortar a meio (só "Livre.").
    pub yields: bool,
}

impl SpotCall {
    /// Aviso de carro ao lado.
    fn warning(text: &'static str) -> Self {
        SpotCall {
            key: SIDE_KEY,
            text,
            priority: Priority::Critical,
            ttl_ms: WARNING_TTL_MS,
            yields: false,
        }
    }

    /// "Livre.": nunca atrasa um aviso novo.
    fn clear(text: &'static str) -> Self {
        SpotCall {
            ttl_ms: SIDE_TTL_MS,
            yields: true,
            ..Self::warning(text)
        }
    }

    /// Sem texto: o aviso de lado que ainda espera já não vale (o carro saiu).
    pub fn withdraw() -> Self {
        Self::warning("")
    }
}

/// Um carro no pacote de movimento (coordenadas do mundo do jogo, metros).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarPose {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
}

/// Um carro no pacote das voltas.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarLap {
    /// Em pista e a contar (no F1 25: `m_resultStatus` 2 = ativo).
    pub active: bool,
    /// Nas boxes ou na via das boxes.
    pub in_pits: bool,
    /// Distância na volta (m).
    pub lap_distance_m: f32,
    /// Setor em que está (0, 1, 2).
    pub sector: u8,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn speed(v: [f32; 3]) -> f32 {
    dot(v, v).sqrt()
}

fn finite(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Um dos lados do piloto.
///
/// A regra que segura tudo: o piloto só muda de ideia com o que ouve. Depois de "Carro do lado
/// esquerdo." o silêncio quer dizer "continua lá"; por isso não é preciso repetir o mesmo
/// carro, nem dizer "Livre." quando se vê que ele se foi.
#[derive(Debug, Default)]
struct Side {
    /// Desde quando há alguém sem falhas (para [`SIDE_HOLD_MS`]).
    since_ms: Option<u64>,
    /// Conta como ocupado, e quando se viu lá alguém pela última vez.
    taken: bool,
    last_ms: u64,
    /// O mesmo, mas ainda perto demais para se dizer "Livre." ([`CLEAR_LENGTH_M`]).
    last_near_ms: u64,
    /// Algum dos últimos que lá estiveram ia atrás do piloto.
    was_behind: bool,
    /// O piloto foi avisado e não ouviu "Livre.": desde quando.
    told_ms: Option<u64>,
    /// Quem lá esteve há pouco e quando.
    cars: Vec<(usize, u64)>,
}

/// Quem está de um lado neste momento.
#[derive(Debug, Default)]
struct SideNow {
    cars: Vec<usize>,
    /// Há alguém ao lado ou quase ([`CLEAR_LENGTH_M`]).
    near: bool,
    /// Algum vai atrás do piloto.
    behind: bool,
}

impl Side {
    /// Lê quem está deste lado; `true` se é preciso avisar o piloto.
    fn read(&mut self, now: &SideNow, now_ms: u64) -> bool {
        let mut warn = false;
        if now.cars.is_empty() {
            self.since_ms = None;
            if self.taken && now_ms.saturating_sub(self.last_ms) >= CLEAR_HOLD_MS {
                self.taken = false;
            }
        } else {
            let since = *self.since_ms.get_or_insert(now_ms);
            if !self.taken && now_ms.saturating_sub(since) >= SIDE_HOLD_MS {
                self.taken = true;
                self.cars
                    .retain(|&(_, t)| now_ms.saturating_sub(t) <= SAME_CAR_BACK_MS);
                let known = self.told_ms.is_some()
                    && now.cars.iter().all(|c| self.cars.iter().any(|k| k.0 == *c));
                if !known {
                    self.told_ms = Some(now_ms);
                    warn = true;
                }
            }
            if self.taken {
                self.last_ms = now_ms;
                self.was_behind = now.behind;
                for &c in &now.cars {
                    match self.cars.iter_mut().find(|k| k.0 == c) {
                        Some(k) => k.1 = now_ms,
                        None => self.cars.push((c, now_ms)),
                    }
                }
            }
        }
        if now.near {
            self.last_near_ms = now_ms;
        }
        warn
    }

    /// Está livre e vale a pena dizê-lo: houve luta, e o carro já se afastou.
    fn clear_due(&self, now_ms: u64) -> bool {
        let Some(told) = self.told_ms.filter(|_| !self.taken) else {
            return false;
        };
        self.was_behind
            && self.last_ms.saturating_sub(told) >= CLEAR_AFTER_MS
            && (now_ms.saturating_sub(self.last_near_ms) >= CLEAR_HOLD_MS
                || now_ms.saturating_sub(self.last_ms) >= SAME_CAR_BACK_MS)
    }

    /// Está lá alguém há muito tempo, sem sair ([`STILL_THERE_MS`]).
    fn still_there(&self, now_ms: u64) -> bool {
        self.taken
            && self
                .since_ms
                .is_some_and(|t| now_ms.saturating_sub(t) >= STILL_THERE_MS)
    }

    /// O piloto já não conta com este lado ocupado.
    fn forget(&mut self) {
        self.told_ms = None;
        self.cars.clear();
    }
}

#[derive(Debug, Default)]
pub struct Spotter {
    /// Esquerda e direita.
    sides: [Side; 2],
    /// O último aviso: quando, que lados cobria, e se já se disse "Ainda lá está.".
    warned_ms: Option<u64>,
    warned_sides: [bool; 2],
    still_said: bool,
    /// O último aviso ainda espera por outra frase de segurança (ver [`Self::set_waiting`]).
    waiting: bool,
    /// Velocidade (m/s) de cada carro, do último pacote de movimento.
    speeds: Vec<f32>,
    /// Último aviso de carro parado ou lento por carro.
    car_said_ms: Vec<(usize, u64)>,
    /// Onde começam os setores 2 e 3 (m), aprendido com o carro do piloto.
    sector_start_m: [Option<f32>; 2],
    last_sector: Option<u8>,
    /// Setores com amarela e quando foi dita cada uma.
    yellow: [bool; 3],
    yellow_said_ms: [Option<u64>; 3],
    /// Disse-se uma amarela desde o último "Pista livre." (sem ela, não há "Pista livre.").
    yellow_announced: bool,
    last_stopped_ms: Option<u64>,
    /// Quando se disse a bandeira azul.
    blue_said_ms: Option<u64>,
    safety_car: bool,
    /// Volta de formação, grelha antes da partida ou contrarrelógio (fantasmas): só as
    /// bandeiras; nada de carros ao lado, parados ou lentos.
    quiet_cars: bool,
    last_ms: Option<u64>,
}

impl Spotter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Esquece tudo (sessão nova).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Safety Car ou VSC em pista: não há avisos de carro lento (vão todos devagar) nem
    /// de amarelas (o Safety Car já foi dito).
    pub fn set_safety_car(&mut self, on: bool) {
        self.safety_car = on;
    }

    /// Volta de formação, grelha ou contrarrelógio: sem avisos de outros carros.
    pub fn set_quiet_cars(&mut self, on: bool) {
        self.quiet_cars = on;
    }

    /// Flashback: o que estava a contar era de uma linha do tempo apagada. Guarda só onde
    /// começam os setores e o modo (Safety Car, carros calados).
    pub fn on_flashback(&mut self) {
        let keep = (
            self.sector_start_m,
            self.speeds.clone(),
            self.safety_car,
            self.quiet_cars,
        );
        self.reset();
        (
            self.sector_start_m,
            self.speeds,
            self.safety_car,
            self.quiet_cars,
        ) = keep;
    }

    /// Se o relógio de quem chama voltar atrás (gravações), é como um flashback.
    fn clock(&mut self, now_ms: u64) {
        if self.last_ms.is_some_and(|t| now_ms < t) {
            self.on_flashback();
        }
        self.last_ms = Some(now_ms);
    }

    /// Pacote de movimento: carros ao lado. `laps`: o último pacote das voltas (quem está
    /// em pista e quem está nas boxes).
    pub fn on_motion(
        &mut self,
        player: usize,
        cars: &[CarPose],
        laps: &[CarLap],
        now_ms: u64,
    ) -> Vec<SpotCall> {
        self.clock(now_ms);
        self.speeds = cars
            .iter()
            .map(|c| if finite(c.vel) { speed(c.vel) } else { 0.0 })
            .collect();
        let Some(me) = cars.get(player).copied() else {
            return Vec::new();
        };
        let me_lap = laps.get(player).copied().unwrap_or_default();
        let ok = finite(me.pos)
            && finite(me.forward)
            && finite(me.right)
            && self.speeds[player] >= MIN_SPEED_MS
            && !me_lap.in_pits
            && !self.quiet_cars;
        if !ok {
            // Parado, nas boxes ou calado: não se diz "Livre." (não se sabe se está). Se
            // continuar lá alguém quando o piloto voltar a andar, avisa-se de novo.
            return self.forget_sides();
        }
        let mut now = [SideNow::default(), SideNow::default()];
        for (i, c) in cars.iter().enumerate() {
            if i == player || !finite(c.pos) {
                continue;
            }
            // Só carros em pista (fora das boxes) e a correr.
            match laps.get(i) {
                Some(l) if l.active && !l.in_pits => {}
                _ => continue,
            }
            let r = [
                c.pos[0] - me.pos[0],
                c.pos[1] - me.pos[1],
                c.pos[2] - me.pos[2],
            ];
            if r[1].abs() > HEIGHT_MAX_M {
                continue;
            }
            let along = dot(r, me.forward);
            let lateral = dot(r, me.right);
            if along.abs() < CLEAR_LENGTH_M && (SIDE_MIN_M..=SIDE_MAX_M).contains(&lateral.abs()) {
                let side = &mut now[usize::from(lateral > 0.0)];
                side.near = true;
                if along.abs() < CAR_LENGTH_M {
                    side.cars.push(i);
                    side.behind |= along <= 0.0;
                }
            }
        }
        self.update_sides(&now, now_ms)
    }

    /// O último aviso de lado ainda está na fila do engenheiro (outra frase de segurança a ser
    /// dita). Diz-se antes de cada [`Self::on_motion`]: um aviso que o piloto não ouviu não
    /// conta como dado, e se o carro sair antes de ser dito é retirado.
    pub fn set_waiting(&mut self, on: bool) {
        self.waiting = on;
    }

    fn forget_sides(&mut self) -> Vec<SpotCall> {
        self.sides = Default::default();
        self.warned_ms = None;
        if std::mem::take(&mut self.waiting) {
            return vec![SpotCall::withdraw()];
        }
        Vec::new()
    }

    /// O aviso para quem está ao lado agora.
    fn warning_now(&mut self, now_ms: u64) -> SpotCall {
        self.warned_sides = [self.sides[0].taken, self.sides[1].taken];
        self.warned_ms = Some(now_ms);
        self.still_said = false;
        SpotCall::warning(match self.warned_sides {
            [true, true] => THREE_WIDE,
            [true, false] => LEFT,
            _ => RIGHT,
        })
    }

    fn update_sides(&mut self, now: &[SideNow; 2], now_ms: u64) -> Vec<SpotCall> {
        let warn = [0, 1].map(|k| self.sides[k].read(&now[k], now_ms));
        // Um aviso que ainda não se disse e o carro já saiu: o piloto não foi avisado dele.
        let mut lost = false;
        if self.waiting {
            for k in 0..2 {
                if self.warned_sides[k] && !self.sides[k].taken {
                    self.sides[k].forget();
                    self.warned_sides[k] = false;
                    lost = true;
                }
            }
        }
        if warn[0] || warn[1] || (lost && self.warned_sides != [false, false]) {
            return vec![self.warning_now(now_ms)];
        }
        if lost {
            self.warned_ms = None;
            return vec![SpotCall::withdraw()];
        }
        let since_warning = self.warned_ms.map(|t| now_ms.saturating_sub(t));
        if !self.waiting && since_warning.is_none_or(|t| t >= CLEAR_GAP_MS) {
            for k in 0..2 {
                if !self.sides[k].clear_due(now_ms) {
                    continue;
                }
                self.sides[k].forget();
                self.warned_sides[k] = false;
                let other = &mut self.sides[1 - k];
                if other.taken || now[1 - k].near {
                    return vec![SpotCall::clear([CLEAR_LEFT, CLEAR_RIGHT][k])];
                }
                other.forget();
                self.warned_sides = [false, false];
                return vec![SpotCall::clear(CLEAR)];
            }
        }
        // Não é perigo novo: importante, mas não interrompe. Uma vez por cada aviso.
        if since_warning.is_some_and(|t| t >= STILL_THERE_MS)
            && !self.still_said
            && self.sides.iter().any(|s| s.still_there(now_ms))
        {
            self.still_said = true;
            return vec![SpotCall {
                priority: Priority::High,
                ttl_ms: SIDE_TTL_MS,
                ..SpotCall::warning(STILL_THERE)
            }];
        }
        Vec::new()
    }

    /// Pacote das voltas: carro parado ou lento à frente; aprende onde começam os setores.
    /// `ref_speed`: velocidade (m/s) da volta de referência do piloto a uma distância da
    /// volta; sem referência não há avisos de carro lento.
    pub fn on_lap_data(
        &mut self,
        player: usize,
        laps: &[CarLap],
        track_length_m: f32,
        ref_speed: &dyn Fn(f32) -> Option<f32>,
        now_ms: u64,
    ) -> Vec<SpotCall> {
        self.clock(now_ms);
        let mut out = Vec::new();
        let Some(me) = laps.get(player).copied() else {
            return out;
        };
        // Onde muda de setor (só para a frente na volta; um flashback não estraga).
        if let Some(s) = self.last_sector
            && s.checked_add(1) == Some(me.sector)
            && (1..=2).contains(&me.sector)
            && me.lap_distance_m.is_finite()
            && me.lap_distance_m > 0.0
        {
            self.sector_start_m[usize::from(me.sector) - 1] = Some(me.lap_distance_m);
        }
        self.last_sector = Some(me.sector);

        let my_speed = self.speeds.get(player).copied().unwrap_or(0.0);
        if me.in_pits
            || self.quiet_cars
            || !me.active
            || my_speed < MIN_SPEED_MS
            || !(track_length_m.is_finite() && track_length_m > 0.0)
            || !me.lap_distance_m.is_finite()
        {
            return out;
        }
        self.car_said_ms
            .retain(|&(_, t)| now_ms.saturating_sub(t) < SAME_CAR_MS);
        // O mais perto primeiro; um aviso de cada vez.
        let mut best: Option<(f32, usize, &'static str)> = None;
        for (i, l) in laps.iter().enumerate() {
            if i == player || !l.active || l.in_pits || !l.lap_distance_m.is_finite() {
                continue;
            }
            let Some(&v) = self.speeds.get(i) else {
                continue;
            };
            let ahead = (l.lap_distance_m - me.lap_distance_m).rem_euclid(track_length_m);
            if !(AHEAD_MIN_M..=AHEAD_MAX_M).contains(&ahead) {
                continue;
            }
            let text = if v < STOPPED_MS {
                if self
                    .last_stopped_ms
                    .is_some_and(|t| now_ms.saturating_sub(t) < STOPPED_GAP_MS)
                {
                    continue;
                }
                CAR_STOPPED
            } else if !self.safety_car
                && my_speed >= SLOW_PLAYER_MIN_MS
                && ref_speed(l.lap_distance_m).is_some_and(|r| v < r * SLOW_RATIO)
            {
                SLOW_CAR
            } else {
                continue;
            };
            if self.car_said_ms.iter().any(|&(c, _)| c == i) {
                continue;
            }
            if best.is_none_or(|(d, _, _)| ahead < d) {
                best = Some((ahead, i, text));
            }
        }
        if let Some((_, i, text)) = best {
            self.car_said_ms.push((i, now_ms));
            if text == CAR_STOPPED {
                self.last_stopped_ms = Some(now_ms);
            }
            out.push(if text == CAR_STOPPED {
                SpotCall {
                    key: "spotter.parado",
                    text,
                    priority: Priority::Critical,
                    ttl_ms: 4_000,
                    yields: false,
                }
            } else {
                SpotCall {
                    key: "spotter.lento",
                    text,
                    priority: Priority::High,
                    ttl_ms: 3_000,
                    yields: false,
                }
            });
        }
        out
    }

    /// Zonas dos comissários (início da zona em fração da volta, bandeira: 3 = amarela).
    /// Sem saber ainda onde começam os setores (primeira volta), não diz nada.
    pub fn on_marshal_zones(
        &mut self,
        zones: &[(f32, i8)],
        track_length_m: f32,
        now_ms: u64,
    ) -> Vec<SpotCall> {
        self.clock(now_ms);
        let mut out = Vec::new();
        let (Some(s2), Some(s3)) = (self.sector_start_m[0], self.sector_start_m[1]) else {
            return out;
        };
        if !(track_length_m.is_finite() && track_length_m > 0.0) {
            return out;
        }
        let mut now = [false; 3];
        for &(start, flag) in zones {
            if flag != 3 || !start.is_finite() {
                continue;
            }
            let d = start.clamp(0.0, 1.0) * track_length_m;
            let sector = if d < s2 {
                0
            } else if d < s3 {
                1
            } else {
                2
            };
            now[sector] = true;
        }
        for s in 0..3 {
            if now[s]
                && !self.safety_car
                && !self.yellow[s]
                && self.yellow_said_ms[s]
                    .is_none_or(|t| now_ms.saturating_sub(t) >= YELLOW_REPEAT_MS)
            {
                self.yellow_said_ms[s] = Some(now_ms);
                self.yellow_announced = true;
                out.push(SpotCall {
                    key: [
                        "spotter.amarela.1",
                        "spotter.amarela.2",
                        "spotter.amarela.3",
                    ][s],
                    text: YELLOW[s],
                    priority: Priority::Critical,
                    ttl_ms: 5_000,
                    yields: false,
                });
            }
        }
        self.yellow = now;
        // As amarelas ditas acabaram (sem Safety Car, que tem o seu "Bandeira verde.").
        if self.yellow_announced && !now.iter().any(|&y| y) && !self.safety_car {
            self.yellow_announced = false;
            out.push(SpotCall {
                key: "spotter.pista_livre",
                text: TRACK_CLEAR,
                priority: Priority::High,
                ttl_ms: 5_000,
                yields: false,
            });
        }
        out
    }

    /// Bandeira vermelha (evento do jogo).
    pub fn red_flag(&self) -> SpotCall {
        SpotCall {
            key: "spotter.vermelha",
            text: RED_FLAG,
            priority: Priority::Critical,
            ttl_ms: 10_000,
            yields: false,
        }
    }

    /// Bandeira que o jogo mostra ao carro do piloto (F1 25: `m_vehicleFiaFlags`; 2 = azul).
    pub fn own_flag(&mut self, flag: i8, now_ms: u64) -> Option<SpotCall> {
        self.clock(now_ms);
        if flag != 2
            || self.safety_car
            || self.quiet_cars
            || self
                .blue_said_ms
                .is_some_and(|t| now_ms.saturating_sub(t) < BLUE_REPEAT_MS)
        {
            return None;
        }
        self.blue_said_ms = Some(now_ms);
        Some(SpotCall {
            key: "spotter.azul",
            text: BLUE,
            priority: Priority::High,
            ttl_ms: 5_000,
            yields: false,
        })
    }

    /// Evento do Safety Car. A especificação do F1 25 diz: tipo 1 = Safety Car, 2 = virtual,
    /// 3 = volta de formação; acontecimento 1 = a recolher. A entrada e a bandeira verde já
    /// se dizem pelo estado da sessão ([`crate::conditions`]).
    pub fn safety_car_event(&self, kind: u8, event: u8) -> Option<SpotCall> {
        let text = match (kind, event) {
            (1, 1) => SAFETY_CAR_IN,
            (2, 1) => VSC_ENDING,
            _ => return None,
        };
        Some(SpotCall {
            key: "spotter.recolhe",
            text,
            priority: Priority::High,
            ttl_ms: 6_000,
            yields: false,
        })
    }

    /// Bandeira de xadrez (evento do jogo).
    pub fn chequered(&self) -> SpotCall {
        SpotCall {
            key: "spotter.xadrez",
            text: CHEQUERED,
            priority: Priority::High,
            ttl_ms: 10_000,
            yields: false,
        }
    }
}

#[cfg(test)]
mod tests;
