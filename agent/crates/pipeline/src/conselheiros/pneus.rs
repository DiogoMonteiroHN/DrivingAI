//! Pneus e combustível ao longo do stint: a volta de saída, onde levantar o pé quando o combustível não
//! chega, e dizer que já chega ([`drivingai_engineer::fuel_lift`]). As leituras dos pneus, e "Poupa
//! combustível", continuam em [`crate::especialistas`].
//!
//! Conta também o que o resumo precisa para saber se se levou combustível a mais, e mede na sombra o que
//! se poupou em cada volta com a ordem em vigor.

use drivingai_core::Lap;
use drivingai_engineer::arbiter::{BEFORE_BRAKE_MS, CORNER_KEY, HURRIED_MS};
use drivingai_engineer::car_health::{FuelState, SAVE_FUEL, asks_to_save_fuel, fuel_too_close};
use drivingai_engineer::fuel_lift::lifted_before;
use drivingai_engineer::priorities::say_slot;
use drivingai_engineer::speech::corrida::{LEVANTA_O_PE, PNEUS_BEM, POUPA_MAIS, com_numero};
use drivingai_engineer::stint::fuel_laps_said;
use drivingai_engineer::tyres::{OUT_LAP, OutLap};
use drivingai_engineer::{
    Detail, FuelRace, LiftPlan, Message, Priority, ShadowLine, StintCall, StintView, Topic,
    fuel_too_much,
};
use drivingai_telemetry_f1::Packet;

use super::Conselheiro;
use crate::especialistas::{COMBUSTIVEL, STINT};
use crate::pedidos::e_resposta;
use crate::{HEALTH_TTL_MS, Pipeline, TYRES_TTL_MS, lap_before};

/// "Volta de saída, aquece os pneus."
pub(crate) const SAIDA: &str = "pneus.saida";
/// "Levanta o pé antes da curva N."
pub(crate) const LEVANTAR: &str = "combustivel.levantar";
/// "Tens combustível para mais N voltas.", quando passou a chegar.
pub(crate) const CHEGA: &str = "combustivel.chega";
/// Regra em sombra: o que se poupou numa volta com a ordem do combustível em vigor.
pub(crate) const LEVANTOU: &str = "combustivel.levantou";

/// Quem o tira da fila é a janela.
const LEVANTAR_TTL_MS: u64 = 20_000;
/// Na última volta já não há onde poupar.
const LEVANTAR_MIN_VOLTAS: u8 = 2;
/// Tantas voltas depois de deixar de poupar, o consumo medido já não tem nenhuma a poupar.
const VOLTAS_DA_MEDIA: u8 = 3;
/// A asa ativa fecha-se poucas vezes por volta.
const MAX_FECHOS: usize = 64;

#[derive(Debug, Default)]
pub(crate) struct Pneus {
    plano: LiftPlan,
    /// A volta de referência com que se fez o plano: número e tempo.
    referencia: Option<(u8, u32)>,
    /// A última volta em que se ouviu falar de combustível.
    falou: Option<u8>,
    /// As curvas que já se tentaram dizer nesta volta, e a que está à espera.
    tentadas: (u8, Vec<u8>),
    a_dizer: Option<u8>,
    /// A volta em que se ouviu "levanta o pé", e a curva.
    levantou: Option<(u8, u8)>,
    /// O piloto ouviu "poupa combustível", e ainda não ouviu que já chega. E a volta em que o ouviu.
    mandou_poupar: bool,
    mandou_na: Option<u8>,
    /// A última vez que se entregou "já chega": a volta, e para quantas voltas. E a volta em que se ouviu, com
    /// o que se gastava em cada uma (kg) antes de poupar.
    chega: Option<(u8, u8)>,
    gastava: Option<(u8, f32)>,
    saida: OutLap,
    /// Neste momento "Volta de saída" é verdade.
    de_saida: bool,
    /// Pacotes desta volta, e quantos com um carro logo à frente. Depois, as voltas passadas quase todas
    /// assim.
    nesta: (u8, u32, u32),
    atras_de_outro: Vec<u8>,
    /// Onde a asa ativa se fechou (m) nesta volta e na anterior, e se está aberta.
    fechos: (u8, Vec<f32>),
    fechos_antes: (u8, Vec<f32>),
    asa_aberta: bool,
    /// A última volta que se mediu na sombra.
    medida: Option<u8>,
}

impl Pneus {
    /// Pode-se pedir agora para levantar o pé?
    fn pode_levantar(p: &Pipeline) -> bool {
        let volta = p.corrida.lap;
        p.em_corrida()
            && p.prefs.detail != Detail::Minimal
            && !p.prefs.is_muted(Topic::Fuel)
            // Na volta em que ele disse que para já não se poupa nada numa curva.
            && !p.conselheiros.pedidos.para_em(volta)
            && p.conselheiros.ordens.fuel
            && p.car_health.fuel_state() == Some(FuelState::Short)
            && p.faltam(volta).is_some_and(|n| n >= LEVANTAR_MIN_VOLTAS)
            && !p.a_andar_devagar(volta)
            && !p.spotter.track_is_yellow()
            && !p.com_carros()
    }

    /// Nesta volta ou na anterior, o piloto ouviu que nesta curva devia levar mais velocidade ou travar mais
    /// tarde? Levantar o pé era o contrário.
    fn pediu_se_mais(p: &Pipeline, curva: u8) -> bool {
        let volta = p.corrida.lap;
        let agora = |lap: u8| volta.wrapping_sub(lap) <= 1;
        let aqui = |k: &str| k.strip_prefix(CORNER_KEY).and_then(|n| n.parse().ok()) == Some(curva);
        // (Uma frase repetida a pedido não traz o tema.)
        let mais = |t: Option<Topic>| t.is_none_or(|t| t == Topic::CornerSpeed);
        let ditas = p.said.iter().rev().take_while(|s| agora(s.lap));
        ditas
            .filter(|s| aqui(&s.key))
            .any(|s| s.later_m.is_some() || mais(s.topic))
    }

    /// Nas voltas em que não se diz a frase geral, a curva a seguir se for uma das do plano.
    fn levanta(&mut self, p: &mut Pipeline, now_ms: u64) {
        if !p.conselheiros.ordens.fuel {
            self.plano.over();
            return;
        }
        let volta = p.corrida.lap;
        let ja_se_fala = [LEVANTAR, COMBUSTIVEL, CHEGA]
            .iter()
            .any(|k| p.arbiter.waiting(k));
        if self.falou == Some(volta) || ja_se_fala || !Self::pode_levantar(p) {
            return;
        }
        let Some(r) = p.coach.reference() else {
            return;
        };
        if self.referencia != Some((r.number, r.time_ms)) {
            self.referencia = Some((r.number, r.time_ms));
            self.plano
                .set(r, p.coach.braking_zones(), p.coach.corners());
        }
        if self.tentadas.0 != volta {
            self.tentadas = (volta, Vec::new());
        }
        let Some(d) = p.tracker.current_samples().last().map(|s| s.distance_m) else {
            return;
        };
        let cabe = |n: u8, brake_m: f32| {
            let texto = com_numero(LEVANTA_O_PE, n);
            let ms = p.gravadas.ms(&texto);
            let precisa = ms + BEFORE_BRAKE_MS + HURRIED_MS;
            (p.gravadas.can_say(&texto) && p.coach.ms_until(d, brake_m)? >= precisa)
                .then_some((texto, ms))
        };
        let escolha = self
            .plano
            .next()
            .filter(|c| !self.tentadas.1.contains(&c.number))
            .filter(|c| !Self::pediu_se_mais(p, c.number))
            .find_map(|c| {
                let (texto, ms) = cabe(c.number, c.brake_m)?;
                let (janela, a_seguir) = say_slot(&p.coach, c, ms)?;
                (a_seguir && janela.contains(d, r.track_length_m))
                    .then_some((c.number, texto, janela))
            });
        if let Some((n, texto, janela)) = escolha {
            self.tentadas.1.push(n);
            self.a_dizer = Some(n);
            let m = Message::new(
                LEVANTAR,
                Topic::Fuel,
                Priority::Normal,
                texto,
                now_ms,
                LEVANTAR_TTL_MS,
            );
            p.arbiter.push(m.within(janela), &p.prefs);
        }
    }

    /// Está a poupar por ordem do engenheiro, e já não precisa.
    fn por_dizer_que_chega(&self, p: &Pipeline) -> bool {
        self.mandou_poupar && p.car_health.fuel_state() == Some(FuelState::Enough)
    }

    /// Para quantas voltas se lhe pode dizer agora que chega, mesmo que deixe de poupar. `None`: não se sabe, é
    /// à justa (se ele perguntasse a seguir, era o que ouvia), ou já vai longe na volta e só se podia dizer um
    /// número menor do que as que faltam; espera-se pela meta.
    fn chega_para(p: &Pipeline) -> Option<u8> {
        let volta = p.corrida.lap;
        let n = p.car_health.fuel_laps_now(volta)?;
        let faltam = f32::from(p.faltam(volta).filter(|&f| f > 0)?);
        let justo = fuel_too_close(n, faltam - p.andou());
        (n.floor() >= faltam && !justo).then_some(n as u8)
    }

    /// O combustível passou a chegar: di-lo com o número deste momento, até o piloto o ouvir.
    fn ja_chega(&mut self, p: &mut Pipeline, now_ms: u64) {
        if !self.mandou_poupar
            && p.car_health.fuel_state() != Some(FuelState::Short)
            && !p.arbiter.waiting(COMBUSTIVEL)
        {
            // Nunca soube que faltava, nem o vai ouvir.
            p.car_health.enough_told();
        }
        if !p.em_corrida() || !self.por_dizer_que_chega(p) {
            return;
        }
        let texto = |n: u8| StintCall::FuelLaps(n).text();
        let Some(n) = Self::chega_para(p) else {
            return;
        };
        let isto = Some((p.corrida.lap, n));
        if p.arbiter.waiting(CHEGA) && self.chega == isto {
            return;
        }
        self.chega = isto;
        let m = Message::new(
            CHEGA,
            Topic::Fuel,
            Priority::Normal,
            texto(n),
            now_ms,
            HEALTH_TTL_MS,
        );
        p.arbiter.push(m, &p.prefs);
        if !p.arbiter.waiting(CHEGA) {
            // Não entrou (o tema está calado, ou não há gravação): não se entrega outra vez a cada pacote.
            self.sabe_que_chega(p);
        }
    }

    /// O piloto ouviu "poupa combustível" nesta volta.
    fn manda_poupar(&mut self, volta: u8) {
        if !std::mem::replace(&mut self.mandou_poupar, true) {
            self.mandou_na = Some(volta);
        }
    }

    fn sabe_que_chega(&mut self, p: &mut Pipeline) {
        self.mandou_poupar = false;
        let volta = p.corrida.lap;
        self.gastava = p.car_health.enough_told().map(|kg| (volta, kg));
    }

    /// Acabou de sair das boxes, em corrida, com os pneus frios. (Não gasta a vez do tema: o combustível pode
    /// já a ter gasto na meta, e na volta seguinte já não serve.)
    fn volta_de_saida(&mut self, p: &mut Pipeline, inner_c: [u8; 4], now_ms: u64) {
        let frios = self.saida.on_telemetry(inner_c, p.corrida.in_pits, now_ms);
        self.de_saida = frios
            && p.em_corrida()
            // A saída da garagem para a grelha não é uma paragem.
            && p.corrida.lap >= 2
            && !p.corrida_parada()
            && !p.pneus_sem_limites();
        if self.de_saida
            && !p.spotter.alongside()
            && !p.arbiter.waiting(SAIDA)
            && !p.arbiter.saying(SAIDA)
        {
            let m = Message::new(
                SAIDA,
                Topic::Tyres,
                Priority::Normal,
                OUT_LAP,
                now_ms,
                TYRES_TTL_MS,
            );
            p.arbiter.push(m.off_budget(), &p.prefs);
            if !p.arbiter.waiting(SAIDA) {
                // Não entrou (o tema está calado, ou não há gravação): não se entrega outra vez a cada pacote.
                self.saida.heard();
            }
        }
    }

    /// Conta quanto desta volta se anda logo atrás de outro carro.
    fn conta_transito(&mut self, p: &Pipeline) {
        let volta = p.corrida.lap;
        if self.nesta.0 != volta {
            if self.quase_toda_atras() && !self.atras_de_outro.contains(&self.nesta.0) {
                self.atras_de_outro.push(self.nesta.0);
            }
            self.nesta = (volta, 0, 0);
        }
        self.nesta.1 += 1;
        self.nesta.2 += u32::from(p.logo_atras);
    }

    fn quase_toda_atras(&self) -> bool {
        self.nesta.2 * 2 > self.nesta.1
    }

    /// Onde a asa ativa se fecha: levantar o pé pode fechá-la (⚠️ por medir no jogo).
    fn asa(&mut self, volta: u8, d: f32, aberta: bool) {
        if self.fechos.0 != volta {
            self.fechos_antes = std::mem::replace(&mut self.fechos, (volta, Vec::new()));
        }
        if std::mem::replace(&mut self.asa_aberta, aberta)
            && !aberta
            && self.fechos.1.len() < MAX_FECHOS
        {
            self.fechos.1.push(d);
        }
    }

    /// Na sombra, o que se poupou na volta que acabou, se ela começou já com a ordem do combustível em vigor.
    fn mede(&mut self, p: &mut Pipeline) {
        let n = p.corrida.lap.wrapping_sub(1);
        let a_poupar =
            p.conselheiros.ordens.fuel && self.mandou_na.is_some_and(|v| lap_before(v, n));
        if self.medida == Some(n) || !a_poupar || !p.em_corrida() {
            return;
        }
        let conta = p.car_health.fuel_before().zip(p.car_health.fuel_used_in(n));
        let voltas = p.tracker.laps().laps().iter().rev();
        let lap = voltas.take(2).find(|l| l.number == n).cloned();
        let (Some((antes, gastou)), Some(lap)) = (conta, lap) else {
            return;
        };
        self.medida = Some(n);
        p.para_sombra(self.linha(p, &lap, antes - gastou));
    }

    fn linha(&self, p: &Pipeline, lap: &Lap, poupou_kg: f32) -> ShadowLine {
        let n = lap.number;
        let mut linha = ShadowLine::new(n, LEVANTOU, "").value("poupou_g", poupou_kg * 1_000.0);
        if let Some(r) = p.coach.reference().filter(|_| !lap.time_estimated) {
            linha = linha.value("custou_ms", lap.time_ms as f32 - r.time_ms as f32);
        }
        let curva = self.levantou.filter(|l| l.0 == n).map(|l| l.1);
        let curva = curva.and_then(|k| self.plano.corners().iter().find(|c| c.number == k));
        if let Some(c) = curva {
            let onde = lifted_before(lap.samples(), c.brake_m);
            linha = linha
                .at_corner(c.number)
                .value("levantou_m", onde.map_or(0.0, |(de, ate)| ate - de));
            // Só com um carro que tenha asa ativa, e se ela se fechou alguma vez nesta volta.
            let fechos = [&self.fechos, &self.fechos_antes]
                .into_iter()
                .find(|f| f.0 == n && !f.1.is_empty());
            if let Some(((de, ate), f)) = onde.zip(fechos) {
                let fechou = f.1.iter().any(|d| (de..ate).contains(d));
                linha = linha.value("asa_fechou", f32::from(u8::from(fechou)));
            }
        }
        linha
    }
}

impl Conselheiro for Pneus {
    fn pacote(&mut self, p: &mut Pipeline, pacote: &Packet, now_ms: u64) {
        match pacote {
            Packet::CarStatus(_) => {
                self.mede(p);
                self.ja_chega(p, now_ms);
            }
            Packet::CarTelemetry(t) => {
                if let Some(i) = t.header.player_index() {
                    self.volta_de_saida(p, t.cars[i].tyres_inner_temperature, now_ms);
                }
            }
            Packet::CarTelemetry2(t) => {
                if let Some(c) = t.header.player_index().map(|i| t.cars[i])
                    && c.regulations_2026
                {
                    self.asa(p.corrida.lap, p.distancia_volta, c.active_aero_mode == 1);
                }
            }
            _ => {}
        }
    }

    fn progresso(&mut self, p: &mut Pipeline, now_ms: u64) {
        self.conta_transito(p);
        // Um furo enquanto a leitura esperava pela vez. (A resposta a quem perguntou refaz-se.)
        if p.arbiter.waiting(STINT) && p.pneus_por_ver() {
            p.arbiter
                .withdraw(|m| m.key == STINT && m.text == PNEUS_BEM);
        }
        self.levanta(p, now_ms);
    }

    fn ouvida(&mut self, p: &mut Pipeline, m: &Message, _now_ms: u64) {
        let volta = p.corrida.lap;
        match m.key.as_str() {
            COMBUSTIVEL => {
                self.falou = Some(volta);
                if asks_to_save_fuel(&m.text) {
                    self.manda_poupar(volta);
                } else if p.em_corrida() {
                    p.car_health.fuel_told(volta);
                }
            }
            LEVANTAR => {
                self.falou = Some(volta);
                if let Some(n) = self.a_dizer.take() {
                    self.levantou = Some((volta, n));
                    self.plano.heard(n);
                    let lift = &mut p.conselheiros.ordens.lift;
                    if !lift.contains(&n) {
                        lift.push(n);
                    }
                }
            }
            CHEGA => {
                self.falou = Some(volta);
                self.sabe_que_chega(p);
                p.especialistas.combustivel_dito(volta);
            }
            SAIDA => self.saida.heard(),
            // Perguntou quanto combustível tem, e ouviu a ordem: está em vigor, como se a ouvisse na meta.
            k if e_resposta(k) && p.em_corrida() && asks_to_save_fuel(&m.text) => {
                self.falou = Some(volta);
                self.manda_poupar(volta);
                p.conselheiros.ordens.fuel = true;
                p.car_health.fuel_told(volta);
            }
            // Perguntou quanto combustível tem, e ouviu que dá para as voltas que faltam: já o sabe.
            k if e_resposta(k)
                && p.em_corrida()
                && self.por_dizer_que_chega(p)
                && fuel_laps_said(&m.text)
                    .zip(p.faltam(volta))
                    .is_some_and(|(n, faltam)| n >= faltam) =>
            {
                p.ja_ouvida(CHEGA);
                self.sabe_que_chega(p);
                p.especialistas.combustivel_dito(volta);
            }
            _ => {}
        }
    }

    fn por_ouvir(&mut self, p: &mut Pipeline, m: &Message) {
        // Foi cortada a meio e já não se diz outra vez: afinal não o soube.
        if m.key == CHEGA {
            self.mandou_poupar = true;
            p.car_health
                .enough_unheard(self.gastava.take().map(|g| g.1));
        }
    }

    fn ainda_serve(&self, p: &Pipeline, chave: &str) -> Option<bool> {
        let volta = p.corrida.lap;
        match chave {
            LEVANTAR => Some(
                Self::pode_levantar(p) && self.a_dizer.is_none_or(|n| !Self::pediu_se_mais(p, n)),
            ),
            CHEGA => {
                // A que já se ouviu, cortada ou pedida outra vez, vale até à meta.
                let ouvida = !self.mandou_poupar;
                let numero = |c: (u8, u8)| ouvida || Self::chega_para(p) == Some(c.1);
                Some(
                    p.car_health.fuel_state() == Some(FuelState::Enough)
                        && self.chega.is_some_and(|c| c.0 == volta && numero(c)),
                )
            }
            // Atrás do Safety Car não se gastam. O resto não é daqui.
            STINT if p.em_corrida() && p.pista_neutra() => Some(false),
            SAIDA => Some(self.de_saida && !p.corrida.in_pits && !p.spotter.alongside()),
            _ => None,
        }
    }

    fn flashback(&mut self, _p: &mut Pipeline, volta: u8, _d: f32) {
        // Uma volta desfeita conta-se outra vez.
        let depois = |n: u8| n >= volta;
        self.atras_de_outro.retain(|&n| !depois(n));
        self.nesta = (volta, 0, 0);
        self.falou = self.falou.filter(|&n| n <= volta);
        self.mandou_na = self.mandou_na.map(|n| n.min(volta));
        self.levantou = self.levantou.filter(|l| l.0 < volta);
        self.tentadas = Default::default();
        // O que se ouviu continua ouvido: se está a poupar e já chega, falta dizer-lho.
        self.chega = None;
        self.saida.on_flashback();
        self.de_saida = false;
        (self.fechos, self.fechos_antes) = Default::default();
        self.medida = self.medida.filter(|&n| n < volta);
    }
}

/// Os pneus e o combustível de agora, para a janela da app. Só o que se mediu.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarroNaJanela {
    pub pneus: Option<StintView>,
    /// Voltas que o depósito dá, ao que se gasta agora, e as que faltam (se o jogo as diz).
    pub combustivel: Option<(f32, Option<u8>)>,
    /// Não chega ao fim: a mesma conta da voz, com o mesmo erro da medida.
    pub nao_chega: bool,
    /// Só dá tantas porque o piloto está a poupar, como o engenheiro pediu.
    pub a_poupar: bool,
    /// Dá tantas a poupar, e com a pista assim ainda não se mediu quantas dá sem poupar.
    pub sem_medida: bool,
}

impl Pipeline {
    /// O piloto ouviu "poupa combustível" e ainda não ouviu que já chega.
    pub(crate) fn mandou_poupar_combustivel(&self) -> bool {
        self.conselheiros.pneus.mandou_poupar
    }

    /// Como se lhe pede para poupar. A quem já o ouviu e continua a não chegar diz-se isso mesmo: a frase da
    /// primeira vez, outra vez, parecia que o engenheiro não tinha visto nada. Só se é verdade ao que ele gastou
    /// depois de o ouvir: a média ainda pode levar voltas de antes.
    pub(crate) fn pede_combustivel(&self) -> &'static str {
        let ouviu = self.conselheiros.pneus.mandou_na;
        let ouviu = ouviu.filter(|_| self.em_corrida() && self.mandou_poupar_combustivel());
        let nao_chega = ouviu
            .zip(self.faltam(self.corrida.lap))
            .is_some_and(|(v, faltam)| self.car_health.short_since(v, faltam.into()));
        if nao_chega && self.gravadas.can_say(POUPA_MAIS) {
            POUPA_MAIS
        } else {
            SAVE_FUEL
        }
    }

    /// O piloto está a poupar combustível por ordem do engenheiro, e assim chega: quantas voltas o depósito
    /// dá só se diz quando puder deixar de poupar, e aí é "já chega".
    pub(crate) fn combustivel_sem_leitura(&self) -> bool {
        self.mandou_poupar_combustivel()
            && self
                .car_health
                .fuel_state()
                .is_some_and(|f| f != FuelState::Short)
    }

    /// Está a poupar por ordem do engenheiro, e se deixasse voltava a faltar.
    pub(crate) fn so_chega_a_poupar(&self) -> bool {
        self.mandou_poupar_combustivel() && self.car_health.fuel_state() == Some(FuelState::Saving)
    }

    /// Quantas voltas o depósito dá daqui em diante, se o piloto está a poupar por ordem do engenheiro e já
    /// chega, ou se deixou de poupar há pouco: ao que ele gastava antes. `None`: não é o caso.
    pub(crate) fn voltas_sem_poupar(&self) -> Option<f32> {
        let volta = self.corrida.lap;
        if self.combustivel_sem_leitura() {
            return self.car_health.fuel_laps_now(volta);
        }
        let (ouviu, kg) = self.conselheiros.pneus.gastava?;
        (volta < ouviu.saturating_add(VOLTAS_DA_MEDIA))
            .then(|| self.car_health.fuel_laps_using(volta, Some(kg)))?
    }

    /// O que a janela da app mostra do carro. Só em corrida: fora dela não há stint nem voltas por fazer.
    pub fn carro_na_janela(&self) -> CarroNaJanela {
        if !self.is_race() {
            return CarroNaJanela::default();
        }
        let volta = self.corrida.lap;
        let (poupa, sem_medida) = (self.so_chega_a_poupar(), self.car_health.unsaved_unknown());
        CarroNaJanela {
            pneus: self.especialistas.pneus(),
            combustivel: self
                .car_health
                .fuel_laps(volta)
                .map(|n| (n, self.faltam(volta))),
            nao_chega: self.car_health.fuel_state() == Some(FuelState::Short),
            a_poupar: poupa && !sem_medida,
            sem_medida: poupa && sem_medida,
        }
    }

    /// Acabou a corrida inteira e sobrou combustível a mais: as voltas que sobraram, e quantas menos se
    /// podem levar.
    pub(crate) fn combustivel_a_mais(&self) -> Option<(f32, u8)> {
        let total = self.corrida.total_laps;
        let voltas = self.tracker.laps().laps();
        // Sem a ter visto do princípio ao fim não se sabe se foi normal.
        let inteira = total > 0
            && voltas.first().is_some_and(|l| l.number == 1)
            && voltas.last().is_some_and(|l| l.number == total);
        if !self.is_race() || !inteira || !self.source.game.sees_overtakes() {
            return None;
        }
        let c = &self.conselheiros.pneus;
        let atras = c.atras_de_outro.len() + usize::from(c.quase_toda_atras());
        let corrida = FuelRace {
            rain: !self.mistas.is_empty() || self.lap_condition.iter().any(|(_, c)| c.is_wet()),
            safety_car: !self.neutras.is_empty(),
            red_flag: self.vermelha.is_some(),
            laps_behind: u8::try_from(atras).unwrap_or(u8::MAX),
            laps: total,
        };
        fuel_too_much(self.car_health.fuel_left(total)?, &corrida)
    }
}
