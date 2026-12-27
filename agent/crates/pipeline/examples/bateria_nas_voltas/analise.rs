//! A análise que decide se "ficou sem bateria numa reta" passa a falar
//! ([`drivingai_engineer::energy::RAN_OUT`]): as voltas guardadas com os canais dos extras, reta a reta, com a
//! mesma ficha e a mesma regra que o engenheiro usa em pista. Só contas: quem lê ficheiros é o `main.rs`.

use std::fmt::Write as _;

use drivingai_core::{Lap, Sample};
use drivingai_engineer::detect_corners;
use drivingai_engineer::energy::sheet::DRY_M;
use drivingai_engineer::energy::{
    LOST_MS, Point, RanOut, Straight, StraightSheet, battery_pct, straights,
};
use drivingai_extras::formato::{Ficheiro, Valor};

/// Potência (kW) a que a carga nunca chega a mudar: o regulamento de 2026 fica nos 350.
const MAX_KW: f32 = 500.0;
/// Folga (kJ) para um pacote que chegou atrasado.
const FOLGA_KJ: f32 = 150.0;

/// Uma volta guardada: o ficheiro normal e os extras dela.
pub struct Volta {
    pub lap: Lap,
    pub extras: Ficheiro,
}

/// Os dois ficheiros são da mesma volta? O tempo também conta, quando os dois o sabem: depois de um flashback há
/// mais do que uma tentativa com o mesmo número.
pub fn mesma_volta(lap: &Lap, extras: &Ficheiro) -> bool {
    let tempo = extras.tempo_ms.filter(|_| lap.time_ms > 0);
    extras.volta == lap.number
        && (f32::from(extras.comprimento_m) - lap.track_length_m).abs() <= 1.0
        && tempo.is_none_or(|t| t == lap.time_ms)
}

impl Volta {
    /// `None`: não são da mesma volta, ou faltam os canais da bateria.
    pub fn nova(lap: Lap, extras: Ficheiro) -> Option<Self> {
        let c = &extras.canais;
        let tem = !c.ers_kj.is_empty() && !c.ers_modo.is_empty() && !c.mguk_kw.is_empty();
        let serve = tem && mesma_volta(&lap, &extras) && extras.passo_rapido_m > 0;
        serve.then_some(Self { lap, extras })
    }

    /// A carga salta entre dois pontos mais do que um carro consegue: um dos ficheiros está estragado. (Os formatos
    /// não têm soma de controlo, e um valor trocado lê-se como se fosse bom.)
    pub fn suspeita(&self) -> bool {
        let pontos = self.pontos(0.0, 0.0);
        let com_carga: Vec<&Point> = pontos.iter().filter(|p| p.store_j.is_finite()).collect();
        com_carga.windows(2).any(|w| {
            let mudou_kj = (w[1].store_j - w[0].store_j).abs() / 1_000.0;
            mudou_kj > FOLGA_KJ + MAX_KW * (w[1].ms - w[0].ms) / 1_000.0
        })
    }

    /// Os pontos da volta, com a distância e o tempo a contar de `d0` e `ms0`. Onde falta um canal vai NaN, e a
    /// ficha dessa reta não se faz.
    fn pontos(&self, d0: f32, ms0: f32) -> Vec<Point> {
        let c = &self.extras.canais;
        let passo = f32::from(self.extras.passo_rapido_m);
        let amostras = self.lap.samples();
        let em = |d: f32| {
            let i = amostras.partition_point(|s| s.distance_m < d);
            let (a, b) = (amostras.get(i.checked_sub(1)?)?, amostras.get(i)?);
            Some((a, b, (d - a.distance_m) / (b.distance_m - a.distance_m)))
        };
        let numero = |v: Option<f32>| v.unwrap_or(f32::NAN);
        let pontos = (0..c.ers_kj.len()).filter_map(|k| {
            let d = k as f32 * passo;
            let (a, b, f) = em(d)?;
            let entre = |x: fn(&Sample) -> f32| x(a) + (x(b) - x(a)) * f;
            let estado = |v: Option<&u8>| v.and_then(|v| v.valor());
            Some(Point {
                d: d0 + d,
                ms: ms0 + entre(|s| s.time_ms as f32),
                speed_kmh: entre(|s| s.speed_kmh),
                throttle: entre(|s| s.throttle),
                brake: entre(|s| s.brake),
                store_j: numero(c.ers_kj[k].valor().map(|v| f32::from(v) * 1_000.0)),
                // Décimas de kW.
                mguk_w: numero(
                    c.mguk_kw
                        .get(k)
                        .and_then(|v| v.valor())
                        .map(|v| f32::from(v) * 100.0),
                ),
                mode: estado(c.ers_modo.get(k)).unwrap_or(0),
                // Os ficheiros não dizem se a asa estava disponível, nem onde iam os outros carros.
                wing_closed: false,
                overtake: estado(c.ultrapassagem.get(k)) == Some(1),
                traffic: false,
            })
        });
        pontos.collect()
    }

    /// A bateria na volta toda.
    fn energia(&self) -> EnergiaDaVolta {
        let kj = self.extras.canais.ers_kj.iter().filter_map(|v| v.valor());
        let kj: Vec<f32> = kj.map(f32::from).collect();
        let mut e = EnergiaDaVolta {
            volta: self.lap.number,
            gasto_mj: 0.0,
            recuperado_mj: 0.0,
            meta_pct: kj.last().and_then(|k| battery_pct(k * 1_000.0)),
        };
        for w in kj.windows(2) {
            let mudou = (w[1] - w[0]) / 1_000.0;
            if mudou < 0.0 {
                e.gasto_mj -= mudou;
            } else {
                e.recuperado_mj += mudou;
            }
        }
        e
    }
}

/// A ficha de cada reta desta volta. A que passa a meta precisa da volta seguinte.
pub fn fichas(retas: &[Straight], volta: &Volta, seguinte: Option<&Volta>) -> Vec<StraightSheet> {
    let mut pontos = volta.pontos(0.0, 0.0);
    if let Some(s) = seguinte.filter(|s| s.lap.number == volta.lap.number.wrapping_add(1)) {
        let mais = s.pontos(volta.lap.track_length_m, volta.lap.time_ms as f32);
        let fim = pontos.last().map_or(f32::MIN, |p| p.d);
        pontos.extend(mais.into_iter().filter(|p| p.d > fim));
    }
    let uma = |r: &Straight| {
        let de = pontos
            .partition_point(|p| p.d <= r.from_m)
            .saturating_sub(1);
        // O composto não vem nestes ficheiros.
        StraightSheet::of(*r, volta.lap.number, 0, &pontos[de..])
    };
    retas.iter().filter_map(uma).collect()
}

/// Uma vez em que a potência elétrica acabou antes da travagem.
#[derive(Debug, Clone, PartialEq)]
pub struct Caso {
    pub ficha: StraightSheet,
    /// O que a regra viu. `None`: ainda havia bateria (o regulamento corta a potência a grande velocidade).
    pub regra: Option<RanOut>,
}

impl Caso {
    pub fn falaria(&self) -> bool {
        self.regra.is_some_and(|r| r.speaks())
    }
}

/// O que a bateria fez numa volta.
#[derive(Debug, Clone, Copy)]
pub struct EnergiaDaVolta {
    pub volta: u8,
    pub gasto_mj: f32,
    pub recuperado_mj: f32,
    /// Ao passar a meta, no fim dela.
    pub meta_pct: Option<f32>,
}

/// Uma sessão analisada.
#[derive(Debug, Clone, Default)]
pub struct Analise {
    pub voltas: usize,
    /// As que ficaram de fora ([`Volta::suspeita`]).
    pub suspeitas: Vec<u8>,
    pub pista_m: f32,
    pub retas: Vec<(Straight, usize, Vec<Caso>)>,
    pub energia: Vec<EnergiaDaVolta>,
}

/// `voltas`: as de uma sessão, por ordem.
pub fn analisa(voltas: &[Volta]) -> Analise {
    let (suspeitas, voltas): (Vec<&Volta>, Vec<&Volta>) = voltas.iter().partition(|v| v.suspeita());
    let suspeitas = suspeitas.iter().map(|v| v.lap.number).collect();
    let boas = voltas.iter().filter(|v| v.lap.usable());
    let Some(melhor) = boas.min_by_key(|v| v.lap.time_ms) else {
        return Analise {
            suspeitas,
            ..Analise::default()
        };
    };
    let pista_m = melhor.lap.track_length_m;
    let curvas = detect_corners(&melhor.lap);
    let retas = straights(&curvas, &curvas, pista_m);
    let mut fichas_todas: Vec<StraightSheet> = Vec::new();
    for (i, v) in voltas.iter().enumerate() {
        // A volta 1 sai da grelha parada, e nas boxes não se anda.
        if v.lap.number > 1 && !v.lap.pit && v.lap.track_length_m == pista_m {
            fichas_todas.extend(fichas(&retas, v, voltas.get(i + 1).copied()));
        }
    }
    let da_reta = |r: &Straight| {
        let dela: Vec<&StraightSheet> = fichas_todas.iter().filter(|f| f.straight == *r).collect();
        let casos =
            (0..dela.len()).filter(|&i| dela[i].flat_out && dela[i].without_power_m() >= DRY_M);
        let casos = casos.map(|i| Caso {
            ficha: dela[i].clone(),
            regra: RanOut::of(&dela[..=i]),
        });
        (*r, dela.len(), casos.collect())
    };
    Analise {
        voltas: voltas.len(),
        suspeitas,
        pista_m,
        retas: retas.iter().map(da_reta).collect(),
        energia: voltas.iter().map(|v| v.energia()).collect(),
    }
}

/// Mínimo, média e máximo.
fn tres(v: &[f32]) -> Option<(f32, f32, f32)> {
    let min = v.iter().copied().reduce(f32::min)?;
    let max = v.iter().copied().reduce(f32::max)?;
    Some((min, v.iter().sum::<f32>() / v.len() as f32, max))
}

impl Analise {
    pub fn casos(&self) -> impl Iterator<Item = &Caso> {
        self.retas.iter().flat_map(|(_, _, c)| c)
    }

    /// O que se escreve no ecrã, para ver os casos um a um.
    pub fn texto(&self) -> String {
        let mut t = String::new();
        let mut diz = |l: String| {
            let _ = writeln!(t, "{l}");
        };
        diz(format!(
            "{} voltas com canais, pista de {:.0} m",
            self.voltas, self.pista_m
        ));
        if !self.suspeitas.is_empty() {
            let n: Vec<String> = self.suspeitas.iter().map(u8::to_string).collect();
            diz(format!(
                "  SUSPEITAS, fora da conta: voltas {} (a carga salta mais do que é possível entre dois pontos)",
                n.join(" ")
            ));
        }
        // A volta 1 começa parada na grelha.
        let voltas = || self.energia.iter().filter(|e| e.volta > 1);
        let gasta: Vec<f32> = voltas().map(|e| e.gasto_mj).collect();
        let recupera: Vec<f32> = voltas().map(|e| e.recuperado_mj).collect();
        for (nome, v) in [("gasta", tres(&gasta)), ("recupera", tres(&recupera))] {
            if let Some((min, media, max)) = v {
                diz(format!(
                    "  por volta {nome} {media:.1} MJ (de {min:.1} a {max:.1})"
                ));
            }
        }
        let metas: Vec<String> = self
            .energia
            .iter()
            .map(|e| e.meta_pct.map_or("?".into(), |p| format!("{p:.0}")))
            .collect();
        diz(format!("  bateria na meta (%): {}", metas.join(" ")));
        for (r, passagens, casos) in &self.retas {
            let n = |c: Option<u8>| c.map_or("?".into(), |n| n.to_string());
            let vazia = casos.iter().filter(|c| c.regra.is_some()).count();
            let falaria = casos.iter().filter(|c| c.falaria()).count();
            diz(format!(
                "  reta da curva {} ({:.0} m) à curva {} ({:.0} m): {passagens} passagens, sem bateria em {vazia}, a regra falaria em {falaria}",
                n(r.exit),
                r.from_m,
                n(r.to),
                r.to_m % self.pista_m,
            ));
            for c in casos {
                let f = &c.ficha;
                let carga = f.store_dry_j / 1.0e6;
                let mut linha = format!(
                    "    volta {:2}: {:3.0} m sem potência elétrica antes de travar, com {carga:.2} MJ, modo {}, saiu a {:.0} km/h e chegou a {:.0}",
                    f.lap,
                    f.without_power_m(),
                    f.mode,
                    f.exit_kmh,
                    f.max_kmh,
                );
                match &c.regra {
                    None => linha += "; ainda tinha bateria, não conta",
                    Some(r) => {
                        let _ = write!(
                            linha,
                            "; {} de 3 voltas; perdeu {:.0} ms só nesta passagem e ",
                            r.laps, r.lost_alone_ms,
                        );
                        linha += &r.lost_like_ms.map_or("não há volta parecida".into(), |ms| {
                            format!("{ms:.0} ms contra uma volta parecida")
                        });
                        linha += if r.speaks() {
                            "; FALARIA"
                        } else {
                            "; calava-se"
                        };
                    }
                }
                diz(linha);
            }
        }
        diz(format!(
            "  (a regra: 2 de 3 voltas, {DRY_M:.0} m ou mais antes de travar e {LOST_MS:.0} ms ou mais perdidos)"
        ));
        t
    }
}
