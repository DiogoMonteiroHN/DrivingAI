//! Contagem para a licença do piloto (passo 2.4, parte B): o que o carro do piloto fez na
//! sessão, só com a telemetria publicada pelo jogo. No fim, a app manda estas contagens ao
//! servidor (`resumo-sessao`), que as valida contra as voltas gravadas.
//!
//! Códigos da especificação oficial da EA, *Data Output from F1 25: 2026 Season Pack* v1.2:
//! evento `PENA` (apêndices "Penalty types" e "Infringement types"), evento `COLL` e, no
//! pacote Lap Data, `m_totalDistance` e `m_resultStatus` (0 inválido, 1 inativo, 2 ativo,
//! 3 terminou, 4 não terminou, 5 desclassificado, 6 não classificado, 7 retirado).
//!
//! Um flashback não apaga o que já se contou: um toque desfeito com flashback aconteceu.
//! A distância recuada por um flashback volta a contar quando se conduz outra vez (o servidor
//! limita os km pelas voltas gravadas).
//!
//! `incidentes` = contactos + saídas de pista. Um acidente causado (colisão grande) já vem
//! também como contacto (`COLL`): não se soma outra vez aos incidentes, mas conta à parte em
//! `acidentes_causados`, que pesa mais na licença.

use drivingai_telemetry_f1::{Event, MAX_CARS, Packet};

/// O resumo de uma sessão (o que vai para o servidor).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ResumoLicenca {
    pub km: f32,
    pub incidentes: u16,
    pub contactos: u16,
    pub saidas_pista: u16,
    pub acidentes_causados: u16,
    pub penalizacoes: u16,
    pub voltas_apagadas: u16,
    /// Outros carros na sessão (o máximo visto ao mesmo tempo).
    pub adversarios: u8,
    /// O jogo deu o piloto como tendo terminado (`m_resultStatus` = 3).
    pub terminou: bool,
}

/// Penalizações a sério: drive-through (0), stop-go (1), grelha (2), tempo (4),
/// desclassificação (6). Avisos, lembretes, voltas invalidadas e cronómetros não contam.
const PENALIZACOES: [u8; 5] = [0, 1, 2, 4, 6];
/// Penalizações que não vêm da condução: troca de motor (47), caixa (48), parc fermé (49),
/// grelha da liga (50), tentar outra vez (51), atributo atribuído (54).
const NAO_CONDUCAO: [u8; 6] = [47, 48, 49, 50, 51, 54];
/// Voltas apagadas: "This lap invalidated" … "This and previous lap invalidated without
/// reason" (10 a 15).
const VOLTA_APAGADA: std::ops::RangeInclusive<u8> = 10..=15;
/// Volta apagada por usar flashback (31): é uma ajuda do jogo, não um erro de condução.
const FLASHBACK: u8 = 31;
/// Acidente causado: colisão grande (3) e colisão com o Safety Car (35).
const ACIDENTE: [u8; 2] = [3, 35];
/// Saídas de pista: cortar curvas (7, 8, 9, 25), sair larga (26 a 29), raspar o muro (30).
const SAIDA_PISTA: [u8; 9] = [7, 8, 9, 25, 26, 27, 28, 29, 30];
/// Dois eventos `COLL` entre os mesmos carros com menos disto (s) são o mesmo toque; duas
/// infrações de saída de pista com menos disto (ex.: o aviso e a volta apagada do mesmo
/// corte) são a mesma saída.
const MESMO_TOQUE_S: f32 = 2.0;
/// Saltos de distância maiores do que isto (m) entre dois pacotes não contam (reinício,
/// teletransporte para a pista).
const MAX_SALTO_M: f32 = 200.0;

#[derive(Debug, Clone, Default)]
pub struct ContagemLicenca {
    r: ResumoLicenca,
    metros: f64,
    ultima_distancia: Option<f32>,
    /// Último toque contado: (outro carro, tempo da sessão).
    ultimo_toque: Option<(u8, f32)>,
    /// Tempo da sessão da última saída de pista contada.
    ultima_saida: Option<f32>,
}

impl ContagemLicenca {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lê um pacote (de qualquer tipo; só alguns contam).
    pub fn on_packet(&mut self, packet: &Packet) {
        match packet {
            Packet::LapData(l) => {
                let Some(i) = l.header.player_index() else {
                    return;
                };
                let eu = &l.cars[i];
                let d = eu.total_distance_m;
                if d.is_finite() {
                    if let Some(antes) = self.ultima_distancia {
                        let passo = d - antes;
                        if passo > 0.0 && passo <= MAX_SALTO_M {
                            self.metros += f64::from(passo);
                        }
                    }
                    self.ultima_distancia = Some(d);
                }
                if eu.result_status == 3 {
                    self.r.terminou = true;
                }
                let outros = l
                    .cars
                    .iter()
                    .enumerate()
                    .take(MAX_CARS)
                    .filter(|&(j, c)| j != i && (2..=7).contains(&c.result_status))
                    .count();
                self.r.adversarios = self.r.adversarios.max(outros.min(255) as u8);
            }
            Packet::Event(e) => {
                let Some(eu) = e.header.player_index() else {
                    return;
                };
                let eu = eu as u8;
                match e.event {
                    Event::Collision {
                        vehicle1_idx,
                        vehicle2_idx,
                        ..
                    } => {
                        let outro = if vehicle1_idx == eu {
                            vehicle2_idx
                        } else if vehicle2_idx == eu {
                            vehicle1_idx
                        } else {
                            return;
                        };
                        let t = e.header.session_time;
                        let repetido = self
                            .ultimo_toque
                            .is_some_and(|(o, t0)| o == outro && (t - t0).abs() < MESMO_TOQUE_S);
                        self.ultimo_toque = Some((outro, t));
                        if !repetido {
                            mais(&mut self.r.contactos);
                        }
                    }
                    Event::Penalty {
                        penalty_type,
                        infringement_type,
                        vehicle_idx,
                        ..
                    } if vehicle_idx == eu => {
                        if PENALIZACOES.contains(&penalty_type)
                            && !NAO_CONDUCAO.contains(&infringement_type)
                        {
                            mais(&mut self.r.penalizacoes);
                        }
                        if VOLTA_APAGADA.contains(&penalty_type) && infringement_type != FLASHBACK {
                            mais(&mut self.r.voltas_apagadas);
                        }
                        if ACIDENTE.contains(&infringement_type) {
                            mais(&mut self.r.acidentes_causados);
                        }
                        if SAIDA_PISTA.contains(&infringement_type) {
                            let t = e.header.session_time;
                            let mesma = self
                                .ultima_saida
                                .is_some_and(|t0| (t - t0).abs() < MESMO_TOQUE_S);
                            self.ultima_saida = Some(t);
                            if !mesma {
                                mais(&mut self.r.saidas_pista);
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// O resumo até agora.
    pub fn resumo(&self) -> ResumoLicenca {
        let mut r = self.r;
        r.km = (self.metros / 1000.0) as f32;
        r.incidentes = r.contactos.saturating_add(r.saidas_pista);
        r
    }
}

fn mais(n: &mut u16) {
    *n = n.saturating_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivingai_telemetry_f1::{Header, LapData, PacketEvent, PacketLapData};

    fn header(t: f32) -> Header {
        Header {
            packet_format: 2026,
            game_year: 25,
            game_major_version: 1,
            game_minor_version: 0,
            packet_version: 1,
            packet_id: 0,
            session_uid: 1,
            session_time: t,
            frame_identifier: 0,
            overall_frame_identifier: 0,
            player_car_index: 0,
            secondary_player_car_index: 255,
        }
    }

    fn lap(dist: f32, estado: u8, ativos: usize) -> Packet {
        let mut cars = [LapData::default(); MAX_CARS];
        cars[0].total_distance_m = dist;
        cars[0].result_status = estado;
        for c in cars.iter_mut().skip(1).take(ativos) {
            c.result_status = 2;
        }
        Packet::LapData(Box::new(PacketLapData {
            header: header(0.0),
            cars,
            time_trial_pb_car_idx: 255,
            time_trial_rival_car_idx: 255,
        }))
    }

    fn ev(t: f32, event: Event) -> Packet {
        Packet::Event(PacketEvent {
            header: header(t),
            event,
        })
    }

    fn pena(tipo: u8, infr: u8, carro: u8) -> Event {
        Event::Penalty {
            penalty_type: tipo,
            infringement_type: infr,
            vehicle_idx: carro,
            other_vehicle_idx: 255,
            time: 0,
            lap_num: 1,
            places_gained: 0,
        }
    }

    #[test]
    fn distancia_soma_so_avancos_plausiveis() {
        let mut c = ContagemLicenca::new();
        for d in [
            0.0,
            100.0,
            250.0,
            200.0,
            300.0,
            5000.0,
            5100.0,
            f32::NAN,
            5150.0,
        ] {
            c.on_packet(&lap(d, 2, 0));
        }
        // 100 + 150 + (recuo) + 100 + (salto) + 100 + 50
        assert!((c.resumo().km - 0.5).abs() < 1e-4, "{}", c.resumo().km);
    }

    #[test]
    fn adversarios_e_fim() {
        let mut c = ContagemLicenca::new();
        c.on_packet(&lap(0.0, 2, 5));
        c.on_packet(&lap(10.0, 2, 19));
        c.on_packet(&lap(20.0, 2, 3));
        assert_eq!(c.resumo().adversarios, 19);
        assert!(!c.resumo().terminou);
        c.on_packet(&lap(30.0, 3, 3));
        assert!(c.resumo().terminou);
    }

    #[test]
    fn toques_do_piloto_uma_vez_por_toque() {
        let mut c = ContagemLicenca::new();
        let coll = |a, b| Event::Collision {
            vehicle1_idx: a,
            vehicle2_idx: b,
            severity: 1,
        };
        c.on_packet(&ev(10.0, coll(0, 4)));
        c.on_packet(&ev(10.5, coll(4, 0))); // o mesmo toque
        c.on_packet(&ev(11.0, coll(3, 5))); // outros carros
        c.on_packet(&ev(20.0, coll(0, 4))); // outro toque
        c.on_packet(&ev(20.1, coll(0, 7))); // outro carro
        assert_eq!(c.resumo().contactos, 3);
        assert_eq!(c.resumo().incidentes, 3);
    }

    #[test]
    fn penalizacoes_pelos_codigos_oficiais() {
        let mut c = ContagemLicenca::new();
        c.on_packet(&ev(1.0, pena(4, 7, 0))); // tempo por cortar curva
        c.on_packet(&ev(2.0, pena(5, 7, 0))); // aviso: não é penalização
        c.on_packet(&ev(3.0, pena(10, 25, 0))); // volta apagada a cortar
        c.on_packet(&ev(4.0, pena(10, 31, 0))); // flashback: não conta
        c.on_packet(&ev(5.0, pena(0, 3, 0))); // drive-through por colisão grande
        c.on_packet(&ev(6.0, pena(2, 47, 0))); // troca de motor: não é condução
        c.on_packet(&ev(7.0, pena(4, 7, 9))); // outro carro
        c.on_packet(&ev(8.0, pena(5, 26, 0))); // aviso por sair larga
        c.on_packet(&ev(8.5, pena(10, 26, 0))); // a mesma saída: volta apagada
        let r = c.resumo();
        assert_eq!(r.penalizacoes, 2);
        assert_eq!(r.voltas_apagadas, 2);
        assert_eq!(r.acidentes_causados, 1);
        // O corte de 1 s (penalização, aviso a 2 s e volta apagada a 3 s) é uma saída; a de
        // 8 s (aviso e volta apagada) é outra.
        assert_eq!(r.saidas_pista, 2);
        assert_eq!(r.incidentes, 2);
    }

    #[test]
    fn sem_indice_do_piloto_nada_conta() {
        let mut c = ContagemLicenca::new();
        let mut h = header(1.0);
        h.player_car_index = 255;
        c.on_packet(&Packet::Event(PacketEvent {
            header: h,
            event: pena(4, 7, 255),
        }));
        assert_eq!(c.resumo(), ResumoLicenca::default());
    }
}
