//! O painel "Pneus e condições" do ecrã ao vivo: junta o que o jogo diz dos pneus, do tempo,
//! do combustível, da bateria e dos danos, e publica-o no máximo duas vezes por segundo, só
//! quando muda (ver `drivingai_live::painel`).
//!
//! Regra: só o que o jogo disse mesmo. Um valor que falta, não é finito ou é impossível fica
//! `None`, e tudo se esquece ao mudar de sessão, de carro ou de jogo. Cada parte esquece-se
//! também sozinha se o seu pacote deixa de vir ([`SEM_SINAL`]), mesmo que cheguem outros: no
//! lobby online, o jogo continua a mandar pacotes, mas nenhum fala do carro.
//!
//! **F1 25** (especificação oficial "Data Output from F1 25: 2026 Season Pack" v1.2):
//! - Contrarrelógio (sessão 18): o jogo não conta desgaste nem combustível; não se mostram.
//! - Desgaste a zero nos quatro pneus: ou o jogo não o conta, ou ainda não o contou; não se
//!   mostra "0 %".
//! - Composto: o nome vem da tabela da categoria (`m_formula`). O mesmo número quer dizer
//!   coisas diferentes: 20 é o C1 na F1 e o macio na F2. Categoria ou número desconhecidos:
//!   sem nome.
//! - Combustível em voltas: `m_fuelRemainingLaps`. A especificação só diz "value on MFD", mas
//!   os pacotes reais publicados nos testes do Pits n' Giggles (`tests/f1_types`, projeto
//!   aberto) mostram dois significados. Em **corrida** é a margem até ao fim: numa corrida de
//!   25 voltas, 39,6 kg dão 2,6 (e não 28), e no F1 25 um carro com 0 kg dá −1,4. Nos
//!   **treinos** é o que o depósito aguenta: 20,0 kg dão 15,2. O ecrã diz qual dos dois é. Na
//!   qualificação não há pacotes que o mostrem: aí só vão os kg. ⚠️ POR CONFIRMAR no jogo; a
//!   voz continua a usar só o consumo que mede (`car_health`).
//! - Bateria: `m_ersStoreEnergy` em joules; a especificação não dá o máximo. A percentagem é
//!   sobre os 4 MJ que o regulamento da F1 deixa usar (FIA 2026, artigo C5.2.9: "the
//!   difference between the maximum and the minimum state of charge of the ES may not exceed
//!   4MJ"), e o ecrã diz "de 4 MJ". ⚠️ POR CONFIRMAR no jogo; acima de 4 MJ não se dá
//!   percentagem.
//! - Vento: não existe em nenhum pacote do F1 25.
//! - Previsão: só as amostras da sessão de agora, com os minutos a contar de agora (como em
//!   `drivingai_engineer::conditions`, por confirmar no jogo).
//!
//! **Outros jogos:** só o que vem em [`Ambiente`]; o resto fica escondido.
//!
//! Os limites de "frio", "quente" e "gasto" são os do engenheiro (`tyres`, `car_health`), e
//! "quente" pede o mesmo tempo seguido acima do limite que o aviso de voz: um pneu a oscilar
//! entre 115 e 116 °C não acende e apaga o aviso.

use drivingai_engineer::{
    car_health::WORN_PCT,
    energy::battery_pct,
    tyres::{COLD_C, HOT_C, HOT_HOLD_MS},
};
use drivingai_live::LiveHub;
use drivingai_live::painel::{
    Bateria, Combustivel, MAX_DANOS, MAX_MUDANCAS, Mudanca, Painel, Pneus, Previsao, Roda,
    SEM_SINAL,
};
use drivingai_telemetry_f1::{
    Ambiente, CarDamage, CarStatus, Formula, Header, Packet, PacketSession, SessionKind,
};

use crate::Game;

/// Intervalo mínimo entre dois painéis.
pub(crate) const INTERVALO_MS: u64 = 500;
/// Tempo do F1 a partir do qual está a chover.
const CHUVA: u8 = 3;
/// "Frios" fica no ecrã este tempo depois da última vez abaixo do limite, para não piscar
/// enquanto a média anda à volta dele.
const FRIOS_FICA_MS: u64 = 3_000;

/// O que se leu de um tipo de pacote, e quando.
#[derive(Debug, Clone, Copy)]
struct Lido<T> {
    v: T,
    ms: u64,
}

/// O que interessa do pacote de sessão do F1 25.
#[derive(Debug, Clone, Copy)]
struct Sessao {
    tipo: SessionKind,
    formula: u8,
    ceu: Option<u8>,
    pista_c: Option<i8>,
    ar_c: Option<i8>,
    previsao: Option<Previsao>,
}

/// Temperaturas e pressões do último pacote de telemetria, pela ordem do jogo.
#[derive(Debug, Clone, Copy)]
struct Temperaturas {
    interior: [u8; 4],
    superficie: [u8; 4],
    pressao: [f32; 4],
    /// Acima do limite do engenheiro há [`HOT_HOLD_MS`] seguidos.
    quente: [bool; 4],
    /// A média dos quatro está (ou esteve há instantes) abaixo do limite do engenheiro.
    frios: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Recolha {
    /// Sessão do jogo a que tudo isto pertence (0 = nenhuma).
    uid: u64,
    /// Índice do carro do piloto.
    carro: Option<usize>,
    /// A assistir: os pacotes do carro são de outra pessoa.
    a_assistir: bool,
    sessao: Option<Lido<Sessao>>,
    estado: Option<Lido<CarStatus>>,
    danos: Option<Lido<CarDamage>>,
    temperaturas: Option<Lido<Temperaturas>>,
    ambiente: Option<Lido<Ambiente>>,
    /// Desde quando cada pneu está acima do limite de temperatura (pela ordem do jogo).
    quente_desde: [Option<u64>; 4],
    /// Última vez que a média dos quatro esteve abaixo do limite de temperatura.
    frio_ms: Option<u64>,
    /// A bateria já teve carga nesta sessão: um zero é mesmo zero, e não "não há ERS".
    bateria_vista: bool,
    /// Último painel publicado e quando se viu se mudou.
    ultimo: Option<Painel>,
    ultimo_ms: Option<u64>,
}

impl Recolha {
    /// Esquece tudo (sessão, carro ou jogo novo). O próximo pacote publica logo o painel sem
    /// os valores antigos.
    pub(crate) fn limpar(&mut self) {
        *self = Self {
            ultimo: self.ultimo,
            ..Self::default()
        };
    }

    /// A bateria já teve carga nesta sessão, com este carro.
    pub(crate) fn bateria_vista(&self) -> bool {
        self.bateria_vista
    }

    /// Lê um pacote. Barato: só copia uns números.
    pub(crate) fn ler(&mut self, jogo: Game, packet: &Packet, ms: u64) {
        if jogo != Game::F1_25 {
            // Os pacotes do F1 traduzidos de outro jogo trazem zeros onde ele não diz nada.
            if let Packet::Ambiente(a) = packet
                && self.na_sessao(a.session_uid)
            {
                self.ambiente = Some(Lido { v: *a, ms });
            }
            return;
        }
        match packet {
            Packet::Session(s) => {
                if self.na_sessao(s.header.session_uid) {
                    if s.is_spectating != self.a_assistir {
                        self.sem_carro();
                        self.a_assistir = s.is_spectating;
                    }
                    self.sessao = Some(Lido { v: sessao(s), ms });
                }
            }
            Packet::CarStatus(c) => {
                if let Some(i) = self.do_piloto(&c.header) {
                    self.bateria_vista |= c.cars[i].ers_store_energy > 0.0;
                    self.estado = Some(Lido { v: c.cars[i], ms });
                }
            }
            Packet::CarDamage(c) => {
                if let Some(i) = self.do_piloto(&c.header) {
                    self.danos = Some(Lido { v: c.cars[i], ms });
                }
            }
            Packet::CarTelemetry(t) => {
                if let Some(i) = self.do_piloto(&t.header) {
                    let c = &t.cars[i];
                    let interior = c.tyres_inner_temperature;
                    let v = Temperaturas {
                        interior,
                        superficie: c.tyres_surface_temperature,
                        pressao: c.tyres_pressure_psi,
                        quente: self.quentes(interior, ms),
                        frios: self.frios(interior, ms),
                    };
                    self.temperaturas = Some(Lido { v, ms });
                }
            }
            _ => {}
        }
    }

    /// Os pneus que estão quentes há tempo suficiente para se dizer.
    fn quentes(&mut self, interior: [u8; 4], ms: u64) -> [bool; 4] {
        std::array::from_fn(|i| {
            if temperatura(interior[i]).is_some_and(|t| f32::from(t) > HOT_C) {
                let desde = *self.quente_desde[i].get_or_insert(ms);
                ms.saturating_sub(desde) >= HOT_HOLD_MS
            } else {
                self.quente_desde[i] = None;
                false
            }
        })
    }

    /// A mesma conta do aviso de voz: a média dos quatro.
    fn frios(&mut self, interior: [u8; 4], ms: u64) -> bool {
        if interior.iter().any(|&t| temperatura(t).is_none()) {
            self.frio_ms = None;
        } else if interior.iter().map(|&t| f32::from(t)).sum::<f32>() / 4.0 < COLD_C {
            self.frio_ms = Some(ms);
        }
        self.frio_ms
            .is_some_and(|t| ms.saturating_sub(t) < FRIOS_FICA_MS)
    }

    /// O pacote é de uma sessão a sério? Se for de outra, esquece a anterior.
    fn na_sessao(&mut self, uid: u64) -> bool {
        // UID 0 não é uma sessão (alguns pacotes do F1 25 vêm com o cabeçalho a zero).
        if uid == 0 {
            return false;
        }
        if uid != self.uid {
            self.limpar();
            self.uid = uid;
        }
        true
    }

    /// O índice do carro do piloto neste pacote; esquece o carro anterior se mudou.
    fn do_piloto(&mut self, h: &Header) -> Option<usize> {
        if !self.na_sessao(h.session_uid) {
            return None;
        }
        let i = h.player_index();
        if i != self.carro {
            self.sem_carro();
            self.carro = i;
        }
        i.filter(|_| !self.a_assistir)
    }

    fn sem_carro(&mut self) {
        self.estado = None;
        self.danos = None;
        self.sem_temperaturas();
        self.bateria_vista = false;
    }

    fn sem_temperaturas(&mut self) {
        self.temperaturas = None;
        self.quente_desde = [None; 4];
        self.frio_ms = None;
    }

    /// Esquece o que o jogo já não manda.
    fn esquecer_velhos(&mut self, now_ms: u64) {
        let velho = |ms: u64| u128::from(now_ms.abs_diff(ms)) >= SEM_SINAL.as_millis();
        self.sessao.take_if(|l| velho(l.ms));
        self.estado.take_if(|l| velho(l.ms));
        self.danos.take_if(|l| velho(l.ms));
        self.ambiente.take_if(|l| velho(l.ms));
        if self.temperaturas.is_some_and(|l| velho(l.ms)) {
            self.sem_temperaturas();
        }
    }

    /// Publica o painel, se já passou o intervalo e mudou alguma coisa.
    pub(crate) fn publicar(&mut self, hub: &LiveHub, now_ms: u64) {
        if self
            .ultimo_ms
            .is_some_and(|t| now_ms >= t && now_ms < t + INTERVALO_MS)
        {
            return;
        }
        self.ultimo_ms = Some(now_ms);
        self.esquecer_velhos(now_ms);
        let p = self.painel();
        if self.ultimo == Some(p) {
            hub.painel_vivo();
        } else {
            hub.publish_painel(&p);
            self.ultimo = Some(p);
        }
    }

    pub(crate) fn painel(&self) -> Painel {
        if let Some(Lido { v: a, .. }) = &self.ambiente {
            return Painel {
                sem_pneus: true,
                chuva: a.chuva,
                piso: a.piso.map(|p| p.id()),
                pista_c: graus(a.pista_c),
                ar_c: graus(a.ar_c),
                vento_kmh: a
                    .vento_ms
                    .filter(|v| (0.0..=60.0).contains(v))
                    .map(|v| (v * 3.6).round() as u16),
                ..Painel::default()
            };
        }
        let s = self.sessao.map(|l| l.v);
        let formula = s.map(|s| s.formula);
        // Antes do pacote de sessão não se sabe se é contrarrelógio nem a categoria.
        let conta = s.is_some_and(|s| s.tipo != SessionKind::TimeTrial);
        let estado = self.estado.as_ref().map(|l| &l.v);
        let f1 = formula.is_some_and(|f| Formula(f).f1_tyres());
        Painel {
            pneus: self.pneus(conta, formula),
            contrarrelogio: s.is_some_and(|s| s.tipo == SessionKind::TimeTrial),
            ceu: s.and_then(|s| s.ceu),
            pista_c: s.and_then(|s| s.pista_c),
            ar_c: s.and_then(|s| s.ar_c),
            previsao: s.and_then(|s| s.previsao),
            combustivel: s
                .zip(estado)
                .filter(|_| conta)
                .and_then(|(s, e)| combustivel(e, s.tipo)),
            bateria: estado
                .filter(|_| f1)
                .and_then(|e| bateria(e, self.bateria_vista)),
            danos: self
                .danos
                .as_ref()
                .map_or([None; MAX_DANOS], |l| lista_de_danos(&l.v)),
            ..Painel::default()
        }
    }

    fn pneus(&self, conta: bool, formula: Option<u8>) -> Option<Pneus> {
        if self.estado.is_none() && self.danos.is_none() && self.temperaturas.is_none() {
            return None;
        }
        let (composto, c) = match (self.estado, formula) {
            (Some(Lido { v: e, .. }), Some(f)) => {
                composto(f, e.actual_tyre_compound, e.visual_tyre_compound)
            }
            _ => (None, None),
        };
        // Os limites de temperatura são de pneus secos da F1, sem chuva.
        let seco = matches!(composto, Some("macio" | "medio" | "duro"))
            && formula.is_some_and(|f| Formula(f).f1_tyres())
            && self
                .sessao
                .and_then(|s| s.v.ceu)
                .is_some_and(|ceu| ceu < CHUVA);
        let temperaturas = self.temperaturas.map(|l| l.v);
        let desgaste = self
            .danos
            .filter(|_| conta)
            .map(|d| d.v.tyres_wear)
            // Zero nos quatro: o jogo não conta o desgaste, ou ainda não começou.
            .filter(|w| w.iter().any(|&w| w > 0.0));
        let roda = |i: usize| {
            let gasto = desgaste.map(|w| w[i]).filter(|w| (0.0..=100.0).contains(w));
            Roda {
                desgaste_pct: gasto.map(|w| w.round() as u8),
                interior_c: temperaturas.and_then(|t| temperatura(t.interior[i])),
                superficie_c: temperaturas
                    .map(|t| t.superficie[i])
                    .filter(|t| (1..=250).contains(t)),
                pressao_dpsi: temperaturas
                    .map(|t| t.pressao[i])
                    .filter(|p| (1.0..=100.0).contains(p))
                    .map(|p| (p * 10.0).round() as u16),
                quente: seco && temperaturas.is_some_and(|t| t.quente[i]),
                gasto: gasto.is_some_and(|w| w >= WORN_PCT),
            }
        };
        Some(Pneus {
            // O jogo manda trás esquerda, trás direita, frente esquerda, frente direita.
            rodas: [roda(2), roda(3), roda(0), roda(1)],
            composto,
            c,
            voltas: self.estado.filter(|_| conta).map(|e| e.v.tyres_age_laps),
            frios: seco && temperaturas.is_some_and(|t| t.frios),
        })
    }
}

/// Uma temperatura interior possível (zero = o jogo ainda não a mandou).
fn temperatura(c: u8) -> Option<u8> {
    Some(c).filter(|t| (1..=200).contains(t))
}

fn graus(v: Option<f32>) -> Option<i8> {
    v.filter(|t| (-50.0..=100.0).contains(t))
        .map(|t| t.round() as i8)
}

/// Nome do composto e número C, pelas tabelas da especificação para cada categoria.
pub(crate) fn composto(formula: u8, real: u8, visual: u8) -> (Option<&'static str>, Option<u8>) {
    match formula {
        f if Formula(f).f1_tyres() => {
            let nome = match visual {
                16 => "macio",
                17 => "medio",
                18 => "duro",
                7 => return (Some("intermedio"), None),
                8 => return (Some("chuva"), None),
                _ => return (None, None),
            };
            let c = match real {
                16 => Some(5),
                17 => Some(4),
                18 => Some(3),
                19 => Some(2),
                20 => Some(1),
                21 => Some(0),
                22 => Some(6),
                _ => None,
            };
            (Some(nome), c)
        }
        // F1 clássicos: só há seco e chuva.
        1 => match real {
            9 => (Some("seco"), None),
            10 => (Some("chuva"), None),
            _ => (None, None),
        },
        // F2: o real (11 a 15) ou o visual (15, 19 a 22).
        2 => (
            match (real, visual) {
                (11, _) => Some("superMacio"),
                (12, _) => Some("macio"),
                (13, _) => Some("medio"),
                (14, _) => Some("duro"),
                (15, _) | (_, 15) => Some("chuva"),
                (_, 19) => Some("superMacio"),
                (_, 20) => Some("macio"),
                (_, 21) => Some("medio"),
                (_, 22) => Some("duro"),
                _ => None,
            },
            None,
        ),
        _ => (None, None),
    }
}

fn combustivel(e: &CarStatus, tipo: SessionKind) -> Option<Combustivel> {
    // Sem massa no depósito, o jogo não está a contar o combustível.
    let kg = Some(e.fuel_in_tank).filter(|k| *k > 0.0 && *k <= 500.0)?;
    // O mesmo campo tem dois significados, conforme a sessão: ver o topo do ficheiro.
    let margem = tipo == SessionKind::Race;
    let voltas = Some(e.fuel_remaining_laps).filter(|v| match tipo {
        SessionKind::Race => v.abs() <= 200.0,
        SessionKind::Practice => (0.0..=200.0).contains(v),
        _ => false,
    });
    Some(Combustivel {
        voltas_d: voltas.map(|v| (v * 10.0).round() as i16),
        margem,
        kg_d: Some((kg * 10.0).round() as u16),
    })
}

/// A bateria em percentagem do que o regulamento deixa usar: a conta é a do engenheiro, para o ecrã e a voz
/// nunca discordarem. `None` acima disso ou com um valor estragado.
pub(crate) fn bateria_pct(e: &CarStatus) -> Option<f32> {
    battery_pct(e.ers_store_energy)
}

fn bateria(e: &CarStatus, vista: bool) -> Option<Bateria> {
    let j = e.ers_store_energy;
    // Até 10 MJ: mais do que isso é um pacote estragado.
    if !vista || !(0.0..=1.0e7).contains(&j) {
        return None;
    }
    Some(Bateria {
        pct: bateria_pct(e).map(|p| p.round() as u8),
        mj_d: (j / 1.0e5).round() as u8,
        modo: Some(e.ers_deploy_mode).filter(|m| *m <= 3),
    })
}

/// As avarias e os maiores danos. O dano de cada pneu (`m_tyresDamage`) não vai: não está
/// confirmado o que tem a mais do que o desgaste.
fn lista_de_danos(d: &CarDamage) -> [Option<(&'static str, Option<u8>)>; MAX_DANOS] {
    let maior = |v: [u8; 4]| {
        v.into_iter()
            .filter(|p| *p <= 100)
            .max()
            .unwrap_or_default()
    };
    let mut todos: [(&'static str, Option<u8>); 13] = [
        (
            "motorAvaria",
            (d.engine_blown || d.engine_seized).then_some(0),
        ),
        ("drs", d.drs_fault.then_some(0)),
        ("ers", d.ers_fault.then_some(0)),
        ("asaEsq", Some(d.front_left_wing_damage)),
        ("asaDir", Some(d.front_right_wing_damage)),
        ("asaTras", Some(d.rear_wing_damage)),
        ("fundo", Some(d.floor_damage)),
        ("difusor", Some(d.diffuser_damage)),
        ("lateral", Some(d.sidepod_damage)),
        ("caixa", Some(d.gearbox_damage)),
        ("motor", Some(d.engine_damage)),
        ("travoes", Some(maior(d.brakes_damage))),
        ("bolhas", Some(maior(d.tyre_blisters))),
    ];
    // As avarias primeiro (três primeiras posições), depois os danos do maior para o menor.
    todos[3..].sort_by_key(|(_, p)| std::cmp::Reverse(p.filter(|p| *p <= 100).unwrap_or(0)));
    let mut out = [None; MAX_DANOS];
    let avarias = todos[..3]
        .iter()
        .filter(|(_, p)| p.is_some())
        .map(|(id, _)| (*id, None));
    let danos = todos[3..]
        .iter()
        .filter(|(_, p)| p.is_some_and(|p| (1..=100).contains(&p)))
        .copied();
    for (slot, x) in out.iter_mut().zip(avarias.chain(danos)) {
        *slot = Some(x);
    }
    out
}

fn sessao(s: &PacketSession) -> Sessao {
    let ceu = Some(s.weather).filter(|c| *c <= 5);
    // As duas temperaturas a zero: o jogo ainda não as escreveu.
    let ha = s.track_temperature != 0 || s.air_temperature != 0;
    Sessao {
        tipo: SessionKind::from_f1(s.session_type),
        formula: s.formula,
        ceu,
        pista_c: graus(ha.then_some(f32::from(s.track_temperature))),
        ar_c: graus(ha.then_some(f32::from(s.air_temperature))),
        previsao: ceu.and_then(|c| previsao(s, c)),
    }
}

/// As próximas mudanças de tempo desta sessão, a partir do tempo de agora.
fn previsao(s: &PacketSession, agora: u8) -> Option<Previsao> {
    let mut out = Previsao::default();
    let mut ultimo = agora;
    let mut n = 0;
    // As amostras vêm por ordem; uma fora de ordem (pacote estragado) não conta.
    for f in s
        .weather_forecast
        .iter()
        .filter(|f| f.session_type == s.session_type && f.weather <= 5 && f.rain_percentage <= 100)
    {
        // A primeira (0 minutos) é o tempo de agora.
        if f.time_offset_min <= out.ate_min {
            continue;
        }
        out.ate_min = f.time_offset_min;
        out.chuva_max_pct = out.chuva_max_pct.max(f.rain_percentage);
        if f.weather != ultimo {
            ultimo = f.weather;
            if n < MAX_MUDANCAS {
                out.mudancas[n] = Some(Mudanca {
                    minutos: f.time_offset_min,
                    ceu: f.weather,
                    chuva_pct: f.rain_percentage,
                });
                n += 1;
            }
        }
    }
    (out.ate_min > 0).then_some(out)
}

#[cfg(test)]
#[path = "painel_tests.rs"]
mod tests;
