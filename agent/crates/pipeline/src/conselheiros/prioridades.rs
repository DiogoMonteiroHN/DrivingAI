//! As prioridades do stint: em corrida, em vez de um conselho por cada curva que corre mal, uma ou duas
//! curvas onde o piloto perde tempo de forma repetida. As regras estão em
//! [`drivingai_engineer::priorities`]; aqui diz-se-lhes o que se passa em pista, e o que elas dão vai
//! para o árbitro.

use drivingai_core::Lap;
use drivingai_engineer::answers::Losses;
use drivingai_engineer::arbiter::{CORNER_KEY, CORNER_TIP_TTL_MS};
use drivingai_engineer::car_health::{CarChange, CarForm};
use drivingai_engineer::priorities::{
    ANNOUNCE_KEY, CONFIRM_KEY, SLIP_KEY, SLIP_LAST_M, SLIP_WAIT_MS, Slip, Why, slip_text,
};
use drivingai_engineer::speech::Recorded;
use drivingai_engineer::speech::corrida::{
    BOA_TRAVAGEM, BOA_VOLTA_MAS, IGUAL_A_REFERENCIA, ISSO_MESMO, PERDESTE_MAIS, com_numero,
};
use drivingai_engineer::spotter::{AHEAD_MAX_M, close_ahead_in_time};
use drivingai_engineer::{
    Condition, Here, LapEnd, Message, Orders, Priorities, Priority, PriorityCall, Topic, praise,
};
use drivingai_telemetry_f1::{Event, Packet};

use super::Conselheiro;
use crate::pedidos::e_resposta;
use crate::{Pipeline, curvas_da_sessao, forma_do_carro};

/// Validade (ms) do que se diz na meta sobre a volta que acabou.
const ANUNCIO_TTL_MS: u64 = 12_000;
/// Quanto (ms) espera o anúncio pelo estado do carro na volta nova.
const ESPERA_ESTADO_MS: u64 = 500;
/// O conselho espera na reta pela vez dele; quem o tira da fila é a janela.
const CONSELHO_TTL_MS: u64 = 20_000;

#[derive(Debug, Default)]
pub(crate) struct Prioridades {
    regras: Priorities,
    gravadas: Recorded,
    /// A última condição da pista.
    pista: Option<Condition>,
    nas_boxes: bool,
    /// Vai um carro à frente a menos de um segundo, contado no tempo? `None`: ainda não há volta com que o
    /// contar.
    a_frente: Option<bool>,
    /// A passagem que acabou de custar tempo, a da última frase dessas que se pôs na fila (cortada a meio, a
    /// frase volta para lá).
    passagem: Option<Slip>,
    /// A de uma das últimas curvas da volta, que espera pela meta: ainda se pode ir às boxes.
    na_meta: Option<Slip>,
    /// A volta dela já fechou bem: espera pelos primeiros metros da nova. Sem eles não se sabe quanto falta
    /// para travar.
    na_volta_nova: Option<Slip>,
    /// O anúncio da volta que fechou, e quando. As ordens para poupar da volta nova só vêm com o estado do
    /// carro, um instante depois: espera por ele.
    anuncio: Option<(PriorityCall, u64)>,
    /// Onde se viu por último um carro parado ou lento mais à frente (volta e metros).
    lento: Option<(u8, f32)>,
}

impl Prioridades {
    pub(super) fn set_recorded(&mut self, gravadas: Recorded) {
        self.regras.set_recorded(gravadas.clone());
        self.gravadas = gravadas;
    }

    /// `aqui`: a volta e os metros a que ele vai.
    pub(super) fn larga(&mut self, topic: Topic, corner: Option<u8>, aqui: (u8, f32)) -> bool {
        let custou = self.regras.drop_slip(corner, topic, aqui.0, aqui.1);
        self.regras.drop_corner(corner, topic) || custou
    }

    /// Há amarela na curva da prioridade? Lá abranda-se: não é altura de falar dela. (Conta o sítio: o
    /// treinador pode dar-lhe outro número.)
    fn com_amarela(&self, p: &Pipeline) -> bool {
        let onde = self.regras.current_apex_m();
        onde.is_some_and(|a| p.spotter.yellow_at(a))
    }

    /// Põe na fila o que há a dizer.
    fn diz(&mut self, p: &mut Pipeline, call: PriorityCall, now_ms: u64) {
        let msg = match call {
            PriorityCall::Tip { call, window } => {
                if self.com_amarela(p) {
                    self.regras.unheard(&format!("{CORNER_KEY}{}", call.corner));
                    return;
                }
                let mut m = Message::from_call(call, now_ms);
                if let Some(w) = window {
                    m.expires_ms = now_ms + CONSELHO_TTL_MS;
                    m = m.within(w);
                }
                m
            }
            PriorityCall::Announce { corner, topic } => {
                if p.spotter.track_is_yellow() {
                    return;
                }
                let texto = com_numero(PERDESTE_MAIS, corner);
                nova(ANNOUNCE_KEY, topic, texto, now_ms, ANUNCIO_TTL_MS)
            }
            PriorityCall::Equal { corner, topic } => {
                let texto = com_numero(IGUAL_A_REFERENCIA, corner);
                nova(CONFIRM_KEY, topic, texto, now_ms, CORNER_TIP_TTL_MS)
            }
            PriorityCall::Better { braking, topic } => {
                // Não diz de que curva é: depois da próxima travagem parecia ser dessa.
                let d = p.tracker.current_samples().last().map(|s| s.distance_m);
                let ate = d.and_then(|d| p.coach.ms_to_next_brake(d));
                let ttl = ate.map_or(CORNER_TIP_TTL_MS, u64::from);
                let texto = if braking { BOA_TRAVAGEM } else { ISSO_MESMO };
                nova(CONFIRM_KEY, topic, texto.into(), now_ms, ttl)
            }
        };
        p.arbiter.push(msg, &p.prefs);
    }

    /// O anúncio que esperava pelas ordens da volta nova, se ainda leva a um conselho.
    fn diz_o_anuncio(&mut self, p: &mut Pipeline, now_ms: u64) {
        let serve = self
            .regras
            .announce_serves(&p.ordens_e_na_fila(), p.prefs.mode);
        if let Some((call, _)) = self.anuncio.take().filter(|_| serve) {
            self.diz(p, call, now_ms);
        }
    }

    /// Põe na fila "Curva N: mais três décimas. Travaste tarde." Cede a tudo o resto.
    fn diz_a_passagem(&mut self, p: &mut Pipeline, s: Slip, now_ms: u64) {
        self.passagem = Some(s);
        let mut m = nova(SLIP_KEY, s.topic(), slip_text(&s), now_ms, SLIP_WAIT_MS);
        m.priority = Priority::Low;
        p.arbiter.push(m, &p.prefs);
    }

    /// Já há metros da volta nova: a de uma das últimas curvas da anterior vai para a fila, se ainda servir.
    fn diz_a_da_meta(&mut self, p: &mut Pipeline, volta: u8, d: f32, now_ms: u64) {
        let minha = |s: &Slip| volta == s.lap.wrapping_add(1) && !p.spotter.track_is_yellow();
        let Some(s) = self.na_volta_nova.take().filter(minha) else {
            return;
        };
        let ordens = p.ordens_e_na_fila();
        let aqui = Self::aqui(p, &ordens, volta, d);
        if self.regras.slip_can_go(&s, &aqui, &p.coach, &p.prefs) {
            self.diz_a_passagem(p, s, now_ms);
        }
    }

    /// Tinha um carro parado ou lento à frente nesta curva, ou pouco antes dela? Abrandou por ele, talvez
    /// porque o engenheiro o avisou: não errou.
    fn abrandou(&self, p: &Pipeline, s: &Slip) -> bool {
        let comprimento = p.tracker.track_length_m().unwrap_or(0.0);
        self.lento.is_some_and(|(volta, d)| {
            let d = match s.lap.wrapping_sub(volta) {
                0 => d,
                1 => d - comprimento,
                _ => return false,
            };
            d >= s.from_m - AHEAD_MAX_M
        })
    }

    /// O carro saiu de uma curva que custou tempo? E a que espera pela vez, ainda se pode dizer?
    fn ve_a_passagem(&mut self, p: &mut Pipeline, volta: u8, d: f32, tem_vez: bool, now_ms: u64) {
        let ordens = p.ordens_e_na_fila();
        let aqui = Self::aqui(p, &ordens, volta, d);
        let amarela = p.spotter.track_is_yellow();
        let espera = self.passagem.filter(|_| p.arbiter.waiting(SLIP_KEY));
        let serve = |s: &Slip| self.regras.slip_serves(s, &aqui, &p.coach, &p.prefs);
        let velha = espera.is_some_and(|s| amarela || !serve(&s));
        // (Mesmo sem ter vez, porque as prioridades falaram agora mesmo, conta-se o que a curva custou.)
        let amostras = p.tracker.current_samples();
        let agora = self.regras.slip(amostras, &aqui, &p.coach, &p.prefs);
        if velha {
            p.arbiter.withdraw(|m| m.key == SLIP_KEY);
        }
        // Na volta em que o Safety Car recolhe os pneus e os travões ainda estão frios.
        let pode = tem_vez && !amarela && !p.volta_a_parte(volta);
        let Some(s) = agora.filter(|s| pode && !self.abrandou(p, s)) else {
            return;
        };
        let comprimento = p.tracker.track_length_m();
        if comprimento.is_some_and(|m| s.end_m <= m - SLIP_LAST_M) {
            self.diz_a_passagem(p, s, now_ms);
        } else {
            self.na_meta = Some(s);
        }
    }

    /// O que se passa com o piloto, a `d` metros da volta `volta`.
    fn aqui<'a>(p: &Pipeline, ordens: &'a Orders, volta: u8, d: f32) -> Here<'a> {
        Here {
            d,
            lap: volta,
            car: p.carro_agora(),
            car_near: p.colado_atras.map(|_| p.carro_perto()),
            // Atrás do Safety Car e nas boxes não se fala de curvas.
            laps_left: if p.a_andar_devagar(volta) {
                Some(0)
            } else {
                p.faltam(volta)
            },
            box_now: p.para_nesta_volta(),
            orders: ordens,
        }
    }

    /// Pode-se pedir agora o que a prioridade em curso pede, a meio de uma frase que não é o conselho?
    fn pode_pedir(&self, p: &Pipeline) -> bool {
        let ordens = p.ordens_e_na_fila();
        let aqui = Self::aqui(p, &ordens, p.corrida.lap, p.distancia_volta);
        !p.spotter.track_is_yellow() && self.regras.could_ask(&aqui, &p.coach, &p.prefs)
    }

    /// Onde o piloto perde tempo, para lhe responder. `None`: ainda não há voltas que cheguem.
    pub(super) fn onde_perde(&self) -> Option<Losses> {
        Losses::of(&self.regras.losses())
    }

    /// A curva que ele ouviu há pouco que lhe custou tempo, e quanto (ms).
    pub(super) fn acabou_de_perder(&self, p: &Pipeline) -> Option<(u8, f32)> {
        self.regras.just_lost(p.corrida.lap, p.distancia_volta)
    }

    /// O que a prioridade em curso pede (PT-PT), se se lhe puder pedir agora.
    pub(super) fn o_que_fazer(&self, p: &Pipeline) -> Option<String> {
        let ordens = p.ordens_e_na_fila();
        let aqui = Self::aqui(p, &ordens, p.corrida.lap, p.distancia_volta);
        self.regras.what_to_do(&aqui, &p.coach, &p.prefs)
    }

    /// "Boa volta! Mas ainda há tempo na travagem da curva N." está à espera (ou o piloto pediu para a
    /// repetir) e entretanto já não se pode pedir: fica só "Boa volta!".
    fn so_o_elogio(&self, p: &mut Pipeline) {
        let espera = p.arbiter.pending().iter().find(|m| com_mas(&m.text));
        if let Some(mut m) = espera.filter(|_| !self.pode_pedir(p)).cloned() {
            m.text = praise::GOOD_LAP.into();
            p.arbiter.push(m, &p.prefs);
        }
    }

    /// A prioridade era `antes`. Se já não é essa, o conselho que esperava pela vez não se diz.
    fn mudou(&self, p: &mut Pipeline, antes: Option<u32>) {
        if antes.is_some() && self.regras.current_id() != antes {
            p.arbiter.withdraw(|m| m.key.starts_with(CORNER_KEY));
        }
    }

    fn sombra(&mut self, p: &mut Pipeline) {
        for linha in self.regras.take_shadow() {
            p.para_sombra(linha);
        }
    }
}

/// É o elogio que também diz o que falta ([`BOA_VOLTA_MAS`])?
fn com_mas(texto: &str) -> bool {
    texto.starts_with(praise::GOOD_LAP) && texto != praise::GOOD_LAP
}

fn nova(chave: &str, tema: Topic, texto: String, now_ms: u64, ttl_ms: u64) -> Message {
    Message::new(chave, tema, Priority::Normal, texto, now_ms, ttl_ms)
}

impl Conselheiro for Prioridades {
    fn pacote(&mut self, p: &mut Pipeline, pacote: &Packet, now_ms: u64) {
        match pacote {
            Packet::CarStatus(_) => self.diz_o_anuncio(p, now_ms),
            Packet::Session(_) => {
                let agora = p.coach.condition();
                if self
                    .pista
                    .replace(agora)
                    .is_some_and(|a| !a.same_grip(agora))
                {
                    let antes = self.regras.current_id();
                    self.regras.new_condition();
                    self.mudou(p, antes);
                }
            }
            Packet::LapData(l) => {
                let eu = l.header.player_index();
                self.a_frente = eu.and_then(|i| {
                    close_ahead_in_time(i, &p.spot_laps, |de, ate| p.coach.ms_until(de, ate))
                });
                if eu.is_some_and(|i| l.cars[i].current_lap_invalid) {
                    self.regras.void_lap(p.corrida.lap, p.distancia_volta);
                }
            }
            Packet::Event(e) if matches!(e.event, Event::SessionEnded) => {
                self.regras.finish();
                self.sombra(p);
            }
            _ => {}
        }
    }

    fn progresso(&mut self, p: &mut Pipeline, now_ms: u64) {
        let antes = self.regras.current_id();
        let volta = p.corrida.lap;
        if std::mem::replace(&mut self.nas_boxes, p.corrida.in_pits) && !p.corrida.in_pits {
            self.regras.new_stint(volta, p.distancia_volta);
            self.sombra(p);
        }
        let amostras = p.tracker.current_samples();
        let Some(d) = amostras.last().map(|s| s.distance_m) else {
            return;
        };
        if !p.em_corrida() {
            return;
        }
        if self
            .anuncio
            .as_ref()
            .is_some_and(|a| now_ms >= a.1.saturating_add(ESPERA_ESTADO_MS))
        {
            self.diz_o_anuncio(p, now_ms);
        }
        // Já se ouviu "poupa", ou é o que se vai ouvir a seguir: o que esperava pela vez e gastava mais não se
        // diz, nem o anúncio de uma curva que ficava sem conselho.
        let ordens = p.ordens_e_na_fila();
        if self.regras.contradicts(&ordens, p.prefs.mode) || self.com_amarela(p) {
            p.arbiter.withdraw(|m| m.key.starts_with(CORNER_KEY));
        }
        if !self.regras.announce_serves(&ordens, p.prefs.mode) {
            p.arbiter.withdraw(|m| m.key == ANNOUNCE_KEY);
        }
        self.so_o_elogio(p);
        if p.a_andar_devagar(volta) || p.spotter.yellow_at(d) {
            self.regras.dirty(volta, d);
        }
        for porque in p.carros_perto(self.a_frente.unwrap_or(p.logo_atras)) {
            self.regras.dirty_by(volta, d, porque);
        }
        if p.spotter.slow_ahead() {
            self.lento = Some((volta, d));
        }
        self.diz_a_da_meta(p, volta, d, now_ms);
        let amostras = p.tracker.current_samples();
        let ordens = p.ordens_e_na_fila();
        let aqui = Self::aqui(p, &ordens, volta, d);
        let call = self.regras.on_progress(amostras, &aqui, &p.coach, &p.prefs);
        self.mudou(p, antes);
        self.ve_a_passagem(p, volta, d, call.is_none(), now_ms);
        if let Some(c) = call {
            self.diz(p, c, now_ms);
        }
    }

    fn volta(&mut self, p: &mut Pipeline, volta: &Lap, now_ms: u64) {
        if !p.em_corrida() {
            return;
        }
        self.regras.set_rhythm(p.em_ritmo);
        let n = volta.number;
        let da_volta = |v: &[(u8, CarForm)]| v.iter().find(|(v, _)| *v == n).map(|(_, c)| *c);
        let carro = da_volta(&p.carro_no_fim);
        // Um toque a meio dela: nem mede as outras, nem se compara com elas.
        let bateu = carro
            .zip(da_volta(&p.carro_no_inicio))
            .is_some_and(|(fim, inicio)| fim.change_since(&inicio) >= CarChange::Worse);
        let limpa = volta.usable()
            && n > 1
            && !bateu
            && !p.volta_a_parte(n)
            && !p.volta_das_boxes(n)
            && !p.coach.changing_in(n);
        let curvas = curvas_da_sessao(&p.coach, &mut p.session_corners);
        let perto = p.carro_perto();
        let devagar = p.pista_neutra() || p.corrida.in_pits;
        let ordens = p.ordens_e_na_fila();
        let fim = LapEnd {
            lap: volta,
            corners: &curvas,
            clean: limpa,
            laps_left: if devagar {
                Some(0)
            } else {
                p.faltam(n.wrapping_add(1))
            },
            car: carro,
            car_near: p.colado_atras.map(|_| perto),
            orders: &ordens,
        };
        let antes = self.regras.current_id();
        let call = self.regras.on_lap(&fim, &p.coach, &p.prefs);
        let sujas = self.regras.uncounted(&fim);
        self.mudou(p, antes);
        self.sombra(p);
        p.para_sombra(sujas);
        let na_meta = self.na_meta.take();
        let na_meta = na_meta.filter(|s| s.lap == n && limpa && !devagar);
        self.na_volta_nova = na_meta.filter(|_| call.is_none());
        match call {
            Some(c @ PriorityCall::Announce { .. }) => self.anuncio = Some((c, now_ms)),
            Some(c) => self.diz(p, c, now_ms),
            None => {}
        }
    }

    fn ouvida(&mut self, p: &mut Pipeline, m: &Message, _now_ms: u64) {
        // Sem amostras é o princípio da volta: o jogo ainda não deu os metros dela.
        let d = p.tracker.current_samples().last().map(|s| s.distance_m);
        if let Some(volta) = p.tracker.current_lap() {
            let d = d.unwrap_or(0.0);
            self.regras.heard(&m.key, volta, d);
            if let Some(s) = self.passagem.filter(|_| m.key == SLIP_KEY) {
                self.regras.slip_heard(&s, volta, d);
            }
        }
        // Perguntou onde perde tempo: o anúncio da mesma curva era repetir-lho.
        let pior = self.regras.losses().first().and_then(|z| z.0);
        if let Some(n) =
            pior.filter(|&n| e_resposta(&m.key) && m.text == com_numero(PERDESTE_MAIS, n))
        {
            self.regras.answered(n);
        }
    }

    fn por_ouvir(&mut self, _p: &mut Pipeline, m: &Message) {
        self.regras.unheard(&m.key);
        // Já lá vai a curva: não se tenta outra vez.
        if let Some(s) = self.passagem.take_if(|_| m.key == SLIP_KEY) {
            self.regras.slip_unheard(&s);
        }
    }

    fn ainda_serve(&self, p: &Pipeline, chave: &str) -> Option<bool> {
        // Se passou ao modo Qualificação, já nem espera pelo sítio onde acabe antes da travagem.
        let pode = p.em_corrida() && !p.pista_neutra() && !p.corrida.in_pits;
        match chave {
            ANNOUNCE_KEY | SLIP_KEY => Some(pode && !p.spotter.track_is_yellow()),
            CONFIRM_KEY => Some(pode),
            _ => None,
        }
    }

    fn flashback(&mut self, p: &mut Pipeline, volta: u8, d: f32) {
        // Voltou para antes de entrar nas boxes: não foi uma saída. (Se ainda lá está, o próximo pacote
        // di-lo.)
        self.nas_boxes = false;
        self.regras.on_flashback(volta, d);
        // A passagem de que ela fala pode já não ter acontecido.
        (self.passagem, self.na_meta, self.na_volta_nova) = (None, None, None);
        self.anuncio = None;
        self.lento.take_if(|l| *l > (volta, d));
        p.arbiter.forget(|m| m.key == SLIP_KEY);
    }

    /// O que se mediu da corrida que acabou ainda se escreve.
    fn sessao_nova(&mut self, p: &mut Pipeline) {
        self.regras.finish();
        self.sombra(p);
        p.arbiter.forget(|m| m.key == SLIP_KEY);
        let gravadas = std::mem::take(&mut self.gravadas);
        *self = Self::default();
        self.set_recorded(gravadas);
    }
}

impl Pipeline {
    /// O carro de agora. `None`: este jogo não diz como está.
    fn carro_agora(&self) -> Option<CarForm> {
        self.car_status()
            .map(|st| forma_do_carro(st, self.car_damage()))
    }

    /// Voltas que faltam, a contar com a volta `n`. `None`: não se sabe.
    pub(crate) fn faltam(&self, n: u8) -> Option<u8> {
        let total = self.corrida.total_laps;
        (total > 0).then(|| total.saturating_sub(n.saturating_sub(1)))
    }

    /// Já se disse que é nesta volta que se para (a última da janela, ou a que o piloto pediu)?
    pub(super) fn para_nesta_volta(&self) -> bool {
        let (c, pedidos) = (&self.corrida, &self.conselheiros.pedidos);
        c.pit_stops == 0 && c.window_ends_this_lap() && !pedidos.fica_em(c.lap)
            || pedidos.para_em(c.lap)
    }

    /// Há um carro logo à frente, logo atrás ou ao lado.
    fn carro_perto(&self) -> bool {
        self.carros_perto(self.logo_atras).next().is_some()
    }

    /// Há um carro ao lado, logo atrás ou a menos de um segundo à frente, ou não se sabe onde eles andam.
    pub(super) fn com_carros(&self) -> bool {
        let a_frente = self.conselheiros.prioridades.a_frente;
        self.colado_atras.is_none()
            || self
                .carros_perto(a_frente.unwrap_or(self.logo_atras))
                .next()
                .is_some()
    }

    /// Onde estão esses carros. `a_frente`: há um logo à frente.
    fn carros_perto(&self, a_frente: bool) -> impl Iterator<Item = Why> + use<> {
        let la = [
            (a_frente, Why::Ahead),
            (self.colado_atras == Some(true), Why::Behind),
            (self.spotter.alongside(), Why::Beside),
        ];
        la.into_iter().filter(|x| x.0).map(|x| x.1)
    }

    /// Na volta `n`: atrás do Safety Car, nas boxes, ou acabado de sair delas.
    pub(super) fn a_andar_devagar(&self, n: u8) -> bool {
        self.pista_neutra() || self.corrida.in_pits || self.volta_das_boxes(n)
    }

    /// O elogio da melhor volta. Com uma prioridade de travagem por resolver, e se nesta volta ela ainda
    /// custou tempo, diz-se também: só se agora se pode pedir isso, e não com carros perto.
    pub(crate) fn boa_volta(&mut self, texto: &'static str, n: u8) -> String {
        let perto = self.carro_perto();
        let prioridades = &self.conselheiros.prioridades;
        let falta = prioridades.regras.braking_left(n);
        let falta = falta.filter(|_| prioridades.pode_pedir(self));
        let mas = falta.map(|n| com_numero(BOA_VOLTA_MAS, n));
        match mas.filter(|t| self.gravadas.can_say(t)) {
            Some(t)
                if texto == praise::GOOD_LAP
                    && !perto
                    && self.em_corrida()
                    && !self.prefs.is_muted(Topic::Fatigue) =>
            {
                // Diz a mesma curva: o anúncio, na fila ou ainda por entregar, era dizê-lo duas vezes.
                self.conselheiros.prioridades.anuncio = None;
                self.arbiter.withdraw(|m| m.key == ANNOUNCE_KEY);
                t
            }
            _ => texto.into(),
        }
    }
}
