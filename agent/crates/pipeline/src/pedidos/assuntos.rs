//! O que se sabe agora para responder aos outros assuntos ([`Subject`]): danos, chuva, penalizações, setores,
//! setup… As frases fazem-se em [`drivingai_engineer::answers`]; aqui só se junta o que o jogo disse.
//!
//! **Um facto que o jogo não deu fica `None`**, e o piloto lê que não se sabe: os outros jogos traduzem-se para os
//! pacotes do F1 com zeros onde não dizem nada, por isso quase tudo é só do F1 25. O que deixou de chegar há
//! [`SEM_SINAL`] também já não se sabe, e a ver outro carro nada disto é do piloto.

use drivingai_engineer::answers::{
    Boost, CornerRef, Damage, Forecast, More, OtherStops, Penalties, TyreSet, Weather,
};
use drivingai_engineer::conditions::{chove, chove_muito};
use drivingai_engineer::race_follow::SC_PIT;
use drivingai_engineer::voice_request::{Question, Subject};
use drivingai_engineer::{Message, RaceFollow};
use drivingai_live::painel::SEM_SINAL;
use drivingai_telemetry_f1::{
    CarDamage, CarStatus, Formula, LapData, LapHistory, MAX_CARS, Packet, PacketSession,
    SessionKind,
};

use super::{Assunto, Pedidos, chave as chave_de, e_resposta};
use crate::{Game, Pipeline};

/// Um travão mais quente do que isto (°C) é um pacote estragado.
const MAX_TRAVAO_C: u16 = 1_500;

/// O que se leu de um tipo de pacote, e quando.
#[derive(Debug, Clone, Copy)]
struct Lido<T> {
    v: T,
    ms: u64,
}

/// O que interessa do pacote de sessão.
#[derive(Debug, Clone, Copy)]
struct Sessao {
    a_assistir: bool,
    safety_car: u8,
    /// O lugar em que o jogo prevê que volte à pista (0: não o diz).
    volta_em: u8,
    tempo: Weather,
}

/// O que interessa do pacote das voltas.
#[derive(Debug, Clone, Copy)]
struct Voltas {
    eu: usize,
    /// Os carros que ainda andam, ou já acabaram.
    correm: [bool; MAX_CARS],
    regras: Penalties,
    /// Os dois primeiros setores desta volta (0: ainda não os fez).
    setores: [u32; 2],
    frente: Option<Vizinho>,
    tras: Option<Vizinho>,
}

/// O carro da frente ou o de trás na classificação, mesmo que esteja nas boxes.
#[derive(Debug, Clone, Copy)]
struct Vizinho {
    paragens: OtherStops,
    ultima_ms: u32,
}

#[derive(Debug, Default)]
pub(super) struct Colhido {
    sessao: Option<Lido<Sessao>>,
    voltas: Option<Lido<Voltas>>,
    /// As penalizações e os avisos: só valem com dois pacotes seguidos iguais, como no diretor desportivo.
    regras: Option<Penalties>,
    travoes: Option<Lido<[u16; 4]>>,
    /// Quando chegaram os últimos danos, estado e setup do carro do piloto (quem os guarda é o [`Pipeline`]).
    danos_ms: Option<u64>,
    estado_ms: Option<u64>,
    setup_ms: Option<u64>,
    /// As voltas do piloto, como o jogo as conta.
    minhas: Vec<LapHistory>,
    /// A melhor volta válida de cada carro. `None`: ainda não chegou o histórico dele.
    melhores: [Option<Option<u32>>; MAX_CARS],
}

impl Colhido {
    pub(super) fn pacote(&mut self, p: &Pipeline, pacote: &Packet, ms: u64) {
        if p.source.game != Game::F1_25 {
            return;
        }
        match pacote {
            Packet::Session(s) => self.sessao = Some(Lido { v: sessao(s), ms }),
            Packet::LapData(l) => {
                let v = l.header.player_index().map(|i| voltas(&l.cars, i));
                let antes = self.voltas.map(|l| l.v.regras);
                let agora = v.map(|v| v.regras);
                if agora == antes {
                    self.regras = agora;
                }
                self.voltas = v.map(|v| Lido { v, ms });
            }
            Packet::CarTelemetry(t) => {
                let c = t.header.player_index().map(|i| t.cars[i]);
                // O jogo manda trás esquerda, trás direita, frente esquerda, frente direita.
                let graus = c.map(|c| c.brakes_temperature);
                let graus = graus.map(|[te, td, fe, fd]| [fe, fd, te, td]);
                self.travoes = graus
                    .filter(|t| t.iter().all(|c| (1..=MAX_TRAVAO_C).contains(c)))
                    .map(|v| Lido { v, ms });
            }
            Packet::CarDamage(c) => self.danos_ms = c.header.player_index().map(|_| ms),
            Packet::CarStatus(c) => self.estado_ms = c.header.player_index().map(|_| ms),
            Packet::CarSetups(c) => self.setup_ms = c.header.player_index().map(|_| ms),
            Packet::SessionHistory(h) => {
                let Some(i) = h.car() else { return };
                let n = usize::from(h.num_laps).min(h.laps.len());
                let feitas = h.laps[..n].iter().filter(|l| l.time_ms > 0);
                self.melhores[i] = Some(feitas.filter(valida).map(|l| l.time_ms).min());
                if h.header.player_index() == Some(i) {
                    self.minhas = h.laps[..n].to_vec();
                }
            }
            _ => {}
        }
    }

    /// A volta mais rápida de todos até agora, e se é a do piloto. `None`: falta ver as voltas de algum carro.
    fn mais_rapida(&self, v: &Voltas) -> Option<(u32, bool)> {
        let mut carros = self.melhores.iter().zip(v.correm);
        if carros.any(|(m, corre)| corre && m.is_none()) {
            return None;
        }
        let tempos = self.melhores.iter().enumerate();
        let (t, i) = tempos.filter_map(|(i, m)| Some(((*m)??, i))).min()?;
        Some((t, i == v.eu))
    }

    /// Os três setores da volta `n` do piloto, se já acabou.
    fn setores(&self, n: u8) -> Option<[u32; 3]> {
        let l = self.minhas.get(usize::from(n).checked_sub(1)?)?;
        tres(l)
    }

    fn melhores_setores(&self) -> Option<[u32; 3]> {
        let feitas = self.minhas.iter().filter(|l| l.time_ms > 0);
        tres(feitas.filter(valida).min_by_key(|l| l.time_ms)?)
    }
}

/// A chave da resposta a cada assunto. A de uma curva é a mesma para todas: conta a última que ele pediu.
pub(super) fn chave(s: Subject) -> &'static str {
    match s {
        Subject::Pace => "voice_reply.pace",
        Subject::Damage => "voice_reply.damage",
        Subject::Engine => "voice_reply.engine",
        Subject::Rain => "voice_reply.rain",
        Subject::Penalties => "voice_reply.penalties",
        Subject::TrackLimits => "voice_reply.track_limits",
        Subject::Rejoin => "voice_reply.rejoin",
        Subject::TrackTemp => "voice_reply.track_temp",
        Subject::Track => "voice_reply.track",
        Subject::Brakes => "voice_reply.brakes",
        Subject::Sectors => "voice_reply.sectors",
        Subject::FastestLap => "voice_reply.fastest_lap",
        Subject::TyresNow => "voice_reply.tyres_now",
        Subject::TyresNext => "voice_reply.tyres_next",
        Subject::WingSetup => "voice_reply.wing_setup",
        Subject::Overtake => "voice_reply.overtake",
        Subject::EnergyMode => "voice_reply.energy_mode",
        Subject::SafetyCar => "voice_reply.safety_car",
        Subject::StopNow => "voice_reply.stop_now",
        Subject::Report => "voice_reply.report",
        Subject::Corner(_) => "voice_reply.corner",
        Subject::BrakeBias => "voice_reply.brake_bias",
        Subject::Differential => "voice_reply.differential",
        Subject::OthersStop => "voice_reply.others_stop",
        Subject::Radio => "voice_reply.radio",
        Subject::NotYet => "voice_reply.not_yet",
    }
}

/// `m_lapValidBitFlags`: a volta conta.
fn valida(l: &&LapHistory) -> bool {
    l.valid_flags & 0x01 != 0
}

fn tres(l: &LapHistory) -> Option<[u32; 3]> {
    let t = [l.sector1_ms, l.sector2_ms, l.sector3_ms];
    t.iter().all(|&s| s > 0).then_some(t)
}

fn sessao(s: &PacketSession) -> Sessao {
    let chovendo = chove(s.weather);
    // Só as amostras desta sessão, como nos avisos que o engenheiro dá sozinho.
    let desta = s
        .weather_forecast
        .iter()
        .filter(|f| f.session_type == s.session_type);
    let depois = || desta.clone().filter(|f| f.time_offset_min > 0);
    let primeira = |chuva: bool| {
        depois()
            .filter(|f| chove(f.weather) == chuva)
            .min_by_key(|f| f.time_offset_min)
    };
    let forecast = depois().map(|f| f.time_offset_min).max().map(|until_min| {
        // A de agora também conta: chuva prevista para já é "dentro de 1 minuto".
        let ja = desta
            .clone()
            .find(|f| f.time_offset_min == 0 && chove(f.weather));
        let chuva = ja.or_else(|| primeira(true));
        Forecast {
            until_min,
            rain: chuva.map(|f| (f.time_offset_min, f.rain_percentage.min(100))),
            dry_min: primeira(false)
                .map(|f| f.time_offset_min)
                .filter(|_| chovendo),
            max_pct: depois()
                .map(|f| f.rain_percentage.min(100))
                .max()
                .unwrap_or(0),
        }
    });
    Sessao {
        a_assistir: s.is_spectating,
        safety_car: s.safety_car_status,
        volta_em: s.pit_stop_rejoin_position,
        tempo: Weather {
            raining: chovendo,
            heavy: chove_muito(s.weather),
            forecast,
        },
    }
}

fn voltas(carros: &[LapData; MAX_CARS], eu: usize) -> Voltas {
    let meu = &carros[eu];
    // `m_resultStatus`: 2 em pista, 3 acabou.
    let correm = std::array::from_fn(|i| matches!(carros[i].result_status, 2 | 3));
    let vizinho = |lugar: Option<u8>| {
        let lugar = lugar.filter(|&l| l > 0 && meu.car_position > 0)?;
        let mut outros = carros.iter().zip(correm);
        let (c, _) = outros.find(|(c, corre)| *corre && c.car_position == lugar)?;
        Some(Vizinho {
            paragens: OtherStops {
                stops: c.num_pit_stops,
                in_pits: c.pit_status != 0,
            },
            ultima_ms: c.last_lap_time_ms,
        })
    };
    Voltas {
        eu,
        correm,
        regras: Penalties {
            seconds: meu.penalties_s,
            drive_throughs: meu.unserved_drive_through,
            stop_gos: meu.unserved_stop_go,
            warnings: meu.corner_cutting_warnings,
        },
        // O tempo de um setor só é definitivo depois de ele acabar.
        setores: [
            if meu.sector >= 1 {
                meu.sector1_time_ms
            } else {
                0
            },
            if meu.sector >= 2 {
                meu.sector2_time_ms
            } else {
                0
            },
        ],
        frente: vizinho(meu.car_position.checked_sub(1)),
        tras: vizinho(meu.car_position.checked_add(1)),
    }
}

/// Uma percentagem que não pode ser estraga o pacote todo: não se diz que o resto está bem.
fn danos(d: &CarDamage) -> Option<Damage> {
    let travoes = d.brakes_damage.into_iter().max().unwrap_or(0);
    let v = Damage {
        front_wing: [d.front_left_wing_damage, d.front_right_wing_damage],
        rear_wing: d.rear_wing_damage,
        floor: d.floor_damage,
        diffuser: d.diffuser_damage,
        sidepod: d.sidepod_damage,
        gearbox: d.gearbox_damage,
        engine: d.engine_damage,
        brakes: travoes,
        drs_fault: d.drs_fault,
        ers_fault: d.ers_fault,
        engine_failed: d.engine_blown || d.engine_seized,
    };
    let [e, r] = v.front_wing;
    let todos = [
        e,
        r,
        v.rear_wing,
        v.floor,
        v.diffuser,
        v.sidepod,
        v.gearbox,
        v.engine,
        v.brakes,
    ];
    todos.iter().all(|&p| p <= 100).then_some(v)
}

impl Pedidos {
    /// O que se sabe agora dos outros assuntos.
    pub(super) fn mais(&self, p: &Pipeline) -> More {
        let painel = p.painel.painel();
        let voltas = p.tracker.laps().laps().iter().rev();
        let mut laps = [0; 3];
        for (t, l) in laps.iter_mut().zip(voltas.filter(|l| l.time_ms > 0)) {
            *t = l.time_ms;
        }
        // Em qualquer jogo: as voltas dele, o que se vê do tempo e da pista, e a volta de referência.
        let comum = More {
            laps,
            weather: painel.chuva.map(|raining| Weather {
                raining,
                ..Weather::default()
            }),
            surface: painel.piso,
            track_c: painel.pista_c,
            air_c: painel.ar_c,
            has_reference: p.coach.reference().is_some() && !p.coach.corners().is_empty(),
            ..More::default()
        };
        if p.source.game != Game::F1_25 {
            return comum;
        }
        let c = &self.colhido;
        let fresco = |ms: u64| u128::from(p.clock_ms.abs_diff(ms)) < SEM_SINAL.as_millis();
        let sessao = c.sessao.filter(|l| fresco(l.ms)).map(|l| l.v);
        if sessao.is_some_and(|s| s.a_assistir) {
            return More::default();
        }
        let voltas = c.voltas.filter(|l| fresco(l.ms)).map(|l| l.v);
        let (corrida, volta) = (p.is_race(), p.corrida.lap);
        // No contrarrelógio os outros carros são fantasmas.
        let outros = voltas.filter(|_| p.session_kind != SessionKind::TimeTrial);
        let vizinhos = outros.filter(|_| corrida);
        let chega = |ms: Option<u64>| ms.is_some_and(fresco);
        let estado = p.car_status().filter(|_| chega(c.estado_ms));
        let setup = p.setup.as_ref().filter(|_| chega(c.setup_ms));
        let pneus = painel.pneus;
        let composto = pneus.and_then(|t| Some((t.composto?, t)));
        let mut used = [None; 4];
        if corrida {
            for (u, nome) in used.iter_mut().zip(self.compostos_usados(p)) {
                *u = Some(nome);
            }
        }
        More {
            ahead_last: vizinhos.and_then(|v| v.frente).map(|v| v.ultima_ms),
            damage: p.car_damage().filter(|_| chega(c.danos_ms)).and_then(danos),
            weather: sessao.map(|s| s.tempo),
            penalties: c.regras.filter(|_| voltas.is_some()),
            rejoin: sessao.map(|s| s.volta_em).filter(|&n| corrida && n > 0),
            brakes_c: c.travoes.filter(|l| fresco(l.ms)).map(|l| l.v),
            sectors_last: volta.checked_sub(1).and_then(|n| c.setores(n)),
            sectors_best: c.melhores_setores(),
            sectors_now: voltas.map_or([0; 2], |v| v.setores),
            fastest: outros.and_then(|v| c.mais_rapida(&v)),
            tyres: composto.map(|(name, t)| TyreSet {
                name,
                c: t.c,
                laps: t.voltas,
            }),
            used,
            front_wing: setup.map(|s| s.front_wing),
            rear_wing: setup.map(|s| s.rear_wing),
            next_front_wing: p.next_front_wing().filter(|_| corrida && setup.is_some()),
            brake_bias: estado
                .map(|e| e.front_brake_bias)
                .filter(|b| (1..=100).contains(b)),
            differential: setup
                .map(|s| (s.on_throttle, s.off_throttle))
                .filter(|(a, b)| (1..=100).contains(a) && (1..=100).contains(b)),
            boost: self.para_passar(p, estado),
            energy_mode: estado
                .filter(|_| painel.bateria.is_some())
                .map(|e| e.ers_deploy_mode)
                .filter(|m| *m <= 3),
            safety_car: sessao.map(|s| s.safety_car).filter(|s| *s <= 3),
            sc_good_time: p.boa_altura_para_parar(),
            stops_ahead: vizinhos.and_then(|v| v.frente).map(|v| v.paragens),
            stops_behind: vizinhos.and_then(|v| v.tras).map(|v| v.paragens),
            ..comum
        }
    }

    /// O Overtake dos carros de 2026, ou o DRS dos de 2025. Os outros não têm nenhum dos dois, ou não se sabe.
    fn para_passar(&self, p: &Pipeline, estado: Option<&CarStatus>) -> Option<Boost> {
        match p.formula()? {
            Formula::F1_2026 => p.overtake_de_agora(),
            Formula::F1_2025 => estado.map(|e| Boost::Drs {
                ready: e.drs_allowed,
            }),
            _ => None,
        }
    }

    /// Ele acabou de ouvir `m`. O mesmo, dito por ter perguntado ou por o engenheiro o ir dizer sozinho, ouve-se uma
    /// vez só.
    pub(super) fn ja_ouviu_o_mesmo(&self, p: &mut Pipeline, m: &Message) {
        let respondeu = e_resposta(&m.key);
        // (As perguntas de sempre têm as regras delas.)
        let destas = |k: &str| {
            let mut dadas = self.respostas.iter();
            dadas.any(|r| {
                chave_de(r.assunto) == k
                    && matches!(r.assunto, Assunto::Pergunta(Question::Other(_)))
            })
        };
        let outro = |x: &&Message| {
            x.text == m.text && e_resposta(&x.key) != respondeu && (respondeu || destas(&x.key))
        };
        let fila = p.arbiter.pending().iter().filter(outro);
        let chaves: Vec<String> = fila.map(|x| x.key.clone()).collect();
        if respondeu {
            for k in chaves {
                p.ja_ouvida(&k);
            }
        } else {
            p.arbiter.forget(|x| chaves.contains(&x.key));
        }
    }
}

impl Pipeline {
    /// O engenheiro diria agora "Safety Car: boa altura para parar."? É a regra dele, e não uma cópia.
    fn boa_altura_para_parar(&self) -> bool {
        let c = self.corrida_com_trocas();
        self.em_corrida()
            && (self.arrancou || c.lap >= 2)
            && !self.corrida_parada()
            && !self.fora_da_corrida()
            && RaceFollow::new().update(&c).contains(&SC_PIT)
    }

    /// A curva de que ele falou, na volta de referência: onde se trava, em que mudança e a que velocidade.
    pub(super) fn curva_pedida(&self, q: Question) -> Option<CornerRef> {
        let Question::Other(Subject::Corner(Some(number))) = q else {
            return None;
        };
        let r = self.coach.reference()?;
        let c = self.coach.corners().iter().find(|c| c.number == number)?;
        // Uma curva logo a seguir à meta trava-se antes dela.
        let antes = (c.apex_m - c.brake_m).rem_euclid(r.track_length_m.max(1.0));
        c.min_speed_kmh.is_finite().then(|| CornerRef {
            number,
            brake_before_m: c.braked.then_some(antes),
            gear: u8::try_from(c.apex_gear)
                .ok()
                .filter(|g| (1..=8).contains(g)),
            speed_kmh: c.min_speed_kmh,
            official: !self.coach.official().is_empty(),
        })
    }
}
