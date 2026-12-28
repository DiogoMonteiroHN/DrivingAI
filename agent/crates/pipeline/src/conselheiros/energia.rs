//! A bateria em corrida: Overtake, modo esquecido e retas onde ela acaba ([`drivingai_engineer::energy`]). Aqui
//! só se junta o que o jogo diz, e se entrega ao árbitro o que o motor quer dizer.
//!
//! Só no F1 25 com carros de 2026: os outros não têm Overtake, e a bateria deles não é a mesma.

use drivingai_core::Lap;
use drivingai_engineer::answers::Boost;
use drivingai_engineer::arbiter::{BEFORE_BRAKE_MS, HURRIED_MS, SayWindow};
use drivingai_engineer::energy::{
    EnergyCall, EnergyCoach, EnergyFacts, EnergyNow, MODE_KEY, OVERTAKE_KEY, Overtake, STRAIGHT_KEY,
};
use drivingai_engineer::speech::corrida::{BATERIA_CHEIA, MODO_MEDIO, OVERTAKE};
use drivingai_engineer::{DrivingMode, Gap, Message, Priority, Topic};
use drivingai_telemetry_f1::{CarTelemetry2, Event, Formula, MAX_CARS, Packet};

use super::Conselheiro;
use crate::especialistas::vizinhos;
use crate::pedidos::e_resposta;
use crate::{Game, Pipeline};

/// Quanto uma frase espera pela vez, enquanto for verdade ([`Energia::ainda_serve`]).
const VALE_MS: u64 = 15_000;
/// Sem o pacote do Overtake há tanto tempo, já não se sabe se está disponível.
const OVERTAKE_VELHO_MS: u64 = 2_000;
/// Com um carro a menos disto (ms), uma passagem numa reta não se compara com outra, e o modo forte é de propósito.
const PERTO_MS: u32 = 1_500;
/// Com o de trás a menos disto, o Overtake dele conta.
const PERSEGUE_MS: u32 = 1_000;
/// Mudanças do Overtake pela direção de prova que se guardam, para um flashback as desfazer.
const MAX_ORDENS: usize = 16;

#[derive(Debug, Default)]
pub(crate) struct Energia {
    motor: EnergyCoach,
    /// A volta de referência com que se fizeram as retas: número e tempo.
    referencia: Option<(u8, u32)>,
    /// O carro do piloto nos pacotes, e os que vão à frente e atrás dele.
    eu: usize,
    frente: Option<Gap>,
    tras: Option<Gap>,
    /// O pacote 16, e quando chegou.
    carros: Option<(Box<[CarTelemetry2; MAX_CARS]>, u64)>,
    /// A direção de prova desligou o Overtake.
    desligado: bool,
    /// Em que volta e a quantos metros isso mudou.
    ordens: Vec<(u8, f32)>,
    /// O jogo já deu potência elétrica nesta sessão: um zero é mesmo zero, e não um canal em falta.
    potencia_vista: bool,
    /// O jogo gere a bateria pelo piloto.
    ajuda: bool,
    /// A ver outro carro: nada do que chega é dele.
    a_assistir: bool,
}

impl Energia {
    /// O jogo e o carro têm esta bateria, e quem conduz é o piloto?
    fn serve(&self, p: &Pipeline) -> bool {
        p.source.game == Game::F1_25 && p.formula() == Some(Formula::F1_2026) && !self.a_assistir
    }

    /// As retas da volta de referência, se ela mudou.
    fn segue_a_pista(&mut self, p: &Pipeline) {
        let Some(r) = p.coach.reference() else {
            return;
        };
        if self.referencia != Some((r.number, r.time_ms)) {
            self.referencia = Some((r.number, r.time_ms));
            self.motor
                .set_track(p.coach.braking_zones(), p.coach.corners(), r.track_length_m);
        }
    }

    /// O de trás está a menos de um segundo, com o Overtake disponível.
    fn perseguido(&self) -> bool {
        let tras = self.tras.filter(|g| g.ms <= PERSEGUE_MS);
        tras.and_then(|g| self.de_2026(g.car))
            .is_some_and(|c| c.overtake_available)
    }

    /// O carro neste momento. `None`: falta o estado do carro, ou ainda não andou.
    fn agora(&self, p: &Pipeline) -> Option<EnergyNow> {
        let st = p.car_status()?;
        let s = p.tracker.current_samples().last()?;
        let volta = p.corrida.lap;
        let colado = |g: Option<Gap>| g.is_some_and(|g| g.ms < PERTO_MS);
        let asa = self.de_2026(self.eu);
        let se = |vista: bool, v: f32| if vista { v } else { f32::NAN };
        Some(EnergyNow {
            lap: volta,
            laps_left: p.faltam(volta),
            d: s.distance_m,
            t_ms: s.time_ms as f32,
            speed_kmh: s.speed_kmh,
            throttle: s.throttle,
            brake: s.brake,
            // O ecrã também não a mostra antes de lhe ver carga.
            store_j: se(p.painel.bateria_vista(), st.ers_store_energy),
            mode: st.ers_deploy_mode,
            deployed_j: st.ers_deployed_this_lap,
            harvested_j: st.ers_harvested_this_lap_mguk + st.ers_harvested_this_lap_mguh,
            harvest_limit_j: st.ers_harvested_limit_per_lap,
            mguk_w: se(self.potencia_vista, st.engine_power_mguk),
            wing_closed: asa.is_some_and(|c| c.active_aero_available && c.active_aero_mode == 0),
            compound: st.actual_tyre_compound,
            hold: p.spotter.alongside() || p.spotter.track_is_yellow(),
            traffic: p.com_carros() || colado(self.frente) || colado(self.tras),
            fighting: matches!(p.prefs.mode, DrivingMode::Attack | DrivingMode::Defend),
            chased: self.perseguido(),
            ers_assist: self.ajuda,
            racing: p.em_corrida()
                && !p.terminou
                && volta > 1
                && !p.a_andar_devagar(volta)
                && !p.spotter.yellow_at(s.distance_m),
        })
    }

    /// O que o pacote 16 disse do carro `i`, se ele segue as regras de 2026.
    fn de_2026(&self, i: usize) -> Option<CarTelemetry2> {
        let c = self.carros.as_ref()?.0.get(i)?;
        c.regulations_2026.then_some(*c)
    }

    fn overtake(&mut self, p: &Pipeline) {
        let o = self.de_2026(self.eu).filter(|_| self.serve(p));
        self.motor.on_overtake(o.map(|c| Overtake {
            available: c.overtake_available,
            active: c.overtake_active != 0,
            disabled: self.desligado,
            distance_m: c.overtake_distance_m,
        }));
    }

    /// A direção de prova desligou (ou ligou) o Overtake, neste sítio.
    fn ordem(&mut self, p: &Pipeline, desligado: bool) {
        if self.desligado != desligado {
            self.desligado = desligado;
            if self.ordens.len() >= MAX_ORDENS {
                self.ordens.remove(0);
            }
            self.ordens.push((p.corrida.lap, p.distancia_volta));
        }
    }

    /// Pode-se falar da bateria agora?
    fn pode(&self, p: &Pipeline) -> bool {
        let devagar = p.a_andar_devagar(p.corrida.lap);
        self.serve(p) && p.em_corrida() && !devagar && !p.spotter.track_is_yellow()
    }

    fn diz(&mut self, p: &mut Pipeline, call: EnergyCall, now_ms: u64) {
        let nova = |texto: String| {
            let (tema, normal) = (Topic::Energy, Priority::Normal);
            Message::new(call.key(), tema, normal, texto, now_ms, VALE_MS)
        };
        let m = match call {
            // Na volta em que para (pediu-o, ou é a última da janela), a reta dessa saída pode ser a das boxes.
            EnergyCall::OvertakeAvailable { exit } => exit
                .filter(|_| !p.para_nesta_volta())
                .and_then(|n| self.com_sitio(p, n, call.text()))
                .map(|(texto, onde)| nova(texto).within(onde))
                .unwrap_or_else(|| nova(EnergyCall::OvertakeAvailable { exit: None }.text())),
            EnergyCall::SaveFor { exit } => match self.com_sitio(p, exit, call.text()) {
                Some((texto, onde)) => nova(texto).within(onde),
                None => return self.motor.heard(call.key(), p.corrida.lap),
            },
            EnergyCall::ForgotMode => nova(call.text()),
        };
        p.arbiter.push(m, &p.prefs);
        if !p.arbiter.waiting(call.key()) {
            // Não entrou (o tema está calado, ou não há gravação): não se entrega outra vez a cada pacote.
            self.motor.heard(call.key(), p.corrida.lap);
        }
    }

    /// A frase com o número da curva `n`, e até onde se pode dizer: antes de ele travar para ela. `None`: não há
    /// número oficial (o piloto não sabia de que curva se fala), gravação ou tempo.
    fn com_sitio(&self, p: &Pipeline, n: u8, texto: String) -> Option<(String, SayWindow)> {
        let curva = p.coach.corners().iter().find(|c| c.number == n)?;
        let precisa = p.gravadas.ms(&texto) + BEFORE_BRAKE_MS + HURRIED_MS;
        let cabe = p.coach.ms_until(p.distancia_volta, curva.brake_m)? >= precisa;
        let onde = SayWindow {
            from_m: p.distancia_volta,
            brake_m: curva.brake_m,
        };
        (!p.coach.official().is_empty() && cabe && p.gravadas.can_say(&texto))
            .then_some((texto, onde))
    }
}

/// Esta frase é da bateria?
pub(crate) fn da_bateria(chave: &str) -> bool {
    [OVERTAKE_KEY, STRAIGHT_KEY, MODE_KEY].contains(&chave)
}

impl Conselheiro for Energia {
    fn pacote(&mut self, p: &mut Pipeline, pacote: &Packet, now_ms: u64) {
        match pacote {
            Packet::Session(s) => {
                self.ajuda = s.ers_assist;
                if s.is_spectating && !self.a_assistir {
                    self.motor.away();
                }
                self.a_assistir = s.is_spectating;
            }
            Packet::LapData(l) => {
                if let Some(i) = l.header.player_index() {
                    self.eu = i;
                    (self.frente, self.tras) = vizinhos(&l.cars, i);
                }
            }
            Packet::CarTelemetry2(t) => {
                self.carros = Some((Box::new(t.cars), now_ms));
                self.overtake(p);
            }
            Packet::Event(e) => match e.event {
                Event::OvertakeDisabled => self.ordem(p, true),
                Event::OvertakeEnabled => self.ordem(p, false),
                _ => {}
            },
            Packet::CarStatus(c) => {
                let meu = c.header.player_index().filter(|_| !self.a_assistir);
                self.potencia_vista |= meu.is_some_and(|i| c.cars[i].engine_power_mguk.abs() > 0.0);
            }
            _ => {}
        }
    }

    fn progresso(&mut self, p: &mut Pipeline, now_ms: u64) {
        if !self.serve(p) || !p.is_race() {
            return;
        }
        let velho = |(_, ms): &mut (_, u64)| now_ms.saturating_sub(*ms) > OVERTAKE_VELHO_MS;
        if self.carros.take_if(velho).is_some() {
            self.motor.on_overtake(None);
        }
        self.segue_a_pista(p);
        let Some(agora) = self.agora(p) else {
            return;
        };
        if let Some(call) = self.motor.on_now(&agora) {
            self.diz(p, call, now_ms);
        }
    }

    fn volta(&mut self, p: &mut Pipeline, volta: &Lap, _now_ms: u64) {
        if !self.serve(p) || !p.is_race() {
            return;
        }
        let n = volta.number;
        // (Uma volta anulada pelos limites da pista gasta a mesma bateria.)
        let limpa = volta.is_complete()
            && !volta.pit
            && n > 1
            && !p.volta_a_parte(n)
            && !p.volta_das_boxes(n);
        for linha in self.motor.on_lap(n, limpa) {
            p.para_sombra(linha);
        }
    }

    fn ouvida(&mut self, p: &mut Pipeline, m: &Message, _now_ms: u64) {
        let volta = p.corrida.lap;
        match m.key.as_str() {
            k @ (OVERTAKE_KEY | STRAIGHT_KEY | MODE_KEY) => self.motor.heard(k, volta),
            // Perguntou pela bateria, e a resposta foi esta: já o sabe.
            k if e_resposta(k) && m.text == MODO_MEDIO => {
                p.ja_ouvida(MODE_KEY);
                self.motor.heard(MODE_KEY, volta);
            }
            k if e_resposta(k) && m.text == OVERTAKE => {
                p.ja_ouvida(OVERTAKE_KEY);
                self.motor.heard(OVERTAKE_KEY, volta);
            }
            k if e_resposta(k) && m.text == BATERIA_CHEIA => {
                self.motor.told_to_spend(volta, p.distancia_volta);
            }
            _ => {}
        }
    }

    fn por_ouvir(&mut self, _p: &mut Pipeline, m: &Message) {
        self.motor.unheard(&m.key);
    }

    fn ainda_serve(&self, p: &Pipeline, chave: &str) -> Option<bool> {
        da_bateria(chave).then(|| {
            let desligado = self.desligado && chave == OVERTAKE_KEY;
            // Pediu para parar com o sítio à espera: sai, e diz-se só que o tem.
            let sem_sitio = || {
                let mut fila = p.arbiter.pending().iter();
                !fila.any(|m| m.key == OVERTAKE_KEY && m.text != OVERTAKE)
            };
            let para = chave == OVERTAKE_KEY && p.para_nesta_volta() && !sem_sitio();
            self.pode(p) && !desligado && !para && self.motor.still_true(chave)
        })
    }

    fn flashback(&mut self, _p: &mut Pipeline, volta: u8, d: f32) {
        // O que a direção de prova disse depois desse ponto não aconteceu.
        while self.ordens.pop_if(|o| *o > (volta, d)).is_some() {
            self.desligado = !self.desligado;
        }
        self.motor.on_flashback(volta, d);
    }
}

impl Pipeline {
    /// O que se mediu da bateria numa corrida, para o resumo do fim.
    pub(crate) fn factos_da_bateria(&self) -> Option<EnergyFacts> {
        let voltas = self.tracker.laps().laps();
        let f = self.conselheiros.energia.motor.facts();
        // Sem a ter visto desde o princípio, "N de M metas" não eram as da corrida.
        let todas =
            voltas.first().is_some_and(|l| l.number == 1) && usize::from(f.lines) == voltas.len();
        self.is_race().then_some(EnergyFacts {
            low: if todas { f.low } else { 0 },
            ..f
        })
    }

    /// O que se gastou e recuperou (MJ) na volta que acabou agora.
    pub(crate) fn bateria_da_volta(&self) -> Option<(f32, f32)> {
        let motor = &self.conselheiros.energia.motor;
        let (gasto, recuperado) = motor.last_lap(self.corrida.lap)?;
        Some((gasto / 1.0e6, recuperado / 1.0e6))
    }

    /// As fichas das retas das últimas voltas, para as comparar com os canais guardados.
    #[cfg(test)]
    pub(crate) fn fichas_das_retas(&self) -> &[drivingai_engineer::energy::StraightSheet] {
        self.conselheiros.energia.motor.sheets()
    }

    /// O Overtake neste momento, para quem pergunta. `None`: o jogo não o diz, ou deixou de o dizer.
    pub(crate) fn overtake_de_agora(&self) -> Option<Boost> {
        let e = &self.conselheiros.energia;
        let (_, ms) = e.carros.as_ref()?;
        let velho = self.clock_ms.saturating_sub(*ms) > OVERTAKE_VELHO_MS;
        let c = e.de_2026(e.eu).filter(|_| !velho && e.serve(self))?;
        Some(Boost::Overtake {
            ready: c.overtake_available && !e.desligado,
            active: c.overtake_active != 0,
            clear: e.pode(self),
        })
    }

    /// O piloto deixou o modo forte ligado sem razão?
    pub(crate) fn modo_esquecido(&self) -> bool {
        let e = &self.conselheiros.energia;
        e.pode(self) && e.motor.forgot_mode()
    }
}
