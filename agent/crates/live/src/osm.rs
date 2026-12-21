//! Traçado real das pistas (OpenStreetMap, ODbL) no ecrã ao vivo (passo 5.4).
//!
//! Os traçados são os mesmos do site (`web/public/dados/pistas-osm.json`, preparados por
//! `scripts/pistas_osm.py`); a cópia em `assets/pistas-osm.json` vai dentro da app, para o
//! ecrã funcionar sem rede. Nada se pede ao OpenStreetMap em direto.
//!
//! O traçado real está em graus (WGS84); o carro do F1 25 está em metros, no referencial do
//! jogo (pacote Motion, x e z). Não há offsets à mão: a transformação (escala, rotação,
//! espelho e translação) calcula-se por mínimos quadrados entre o traçado real e o contorno
//! que o próprio jogo desenhou na volta de referência, como no mapa da sessão do site
//! (`alinhar` em `web/src/lib/pista-real.ts`). Se não encaixar, o ecrã não mostra o real.

use std::sync::OnceLock;

type P = (f64, f64);

/// Os traçados que vão com a app (cópia de `web/public/dados/pistas-osm.json`).
pub const DADOS: &str = include_str!("../assets/pistas-osm.json");

/// Uma pista: contorno em [longitude, latitude], fechado implicitamente.
#[derive(Debug, Clone, PartialEq)]
pub struct Tracado {
    pub jogo: String,
    pub pista: i64,
    pub lonlat: Vec<P>,
}

const EXTENSAO_MAX_M: f64 = 20_000.0;
const R_TERRA: f64 = 6_371_008.8;

/// As regras do site (`tracadoValido`): 10 a 2000 pontos, coordenadas no mundo, e tudo num
/// quadrado de 20 km (pontos espalhados pelo mapa-mundo são um erro).
fn valido(lonlat: &[P]) -> bool {
    if lonlat.len() < 10 || lonlat.len() > 2000 {
        return false;
    }
    if !lonlat.iter().all(|&(lon, lat)| {
        lon.is_finite() && lat.is_finite() && lon.abs() <= 180.0 && lat.abs() <= 85.0
    }) {
        return false;
    }
    let xy = projetar(lonlat);
    let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for &(x, z) in &xy {
        x0 = x0.min(x);
        x1 = x1.max(x);
        z0 = z0.min(z);
        z1 = z1.max(z);
    }
    x1 - x0 <= EXTENSAO_MAX_M && z1 - z0 <= EXTENSAO_MAX_M
}

/// Lê o ficheiro dos traçados; os inválidos ficam de fora.
pub fn ler(json: &str) -> Vec<Tracado> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(ps) = v.get("pistas").and_then(|p| p.as_array()) else {
        return Vec::new();
    };
    ps.iter()
        .filter_map(|p| {
            let jogo = p.get("jogo")?.as_str()?.to_string();
            let pista = p.get("pista")?.as_i64()?;
            let lonlat = p
                .get("lonlat")?
                .as_array()?
                .iter()
                .map(|q| {
                    let q = q.as_array()?;
                    if q.len() != 2 {
                        return None;
                    }
                    Some((q[0].as_f64()?, q[1].as_f64()?))
                })
                .collect::<Option<Vec<P>>>()?;
            valido(&lonlat).then_some(Tracado {
                jogo,
                pista,
                lonlat,
            })
        })
        .collect()
}

fn todos() -> &'static [Tracado] {
    static T: OnceLock<Vec<Tracado>> = OnceLock::new();
    T.get_or_init(|| ler(DADOS))
}

/// O traçado de uma pista ("f1-25" e o id da pista no jogo), se a app o tiver.
pub fn tracado(jogo: &str, pista: i64) -> Option<&'static Tracado> {
    todos().iter().find(|t| t.jogo == jogo && t.pista == pista)
}

/// Graus → metros num plano local (equirretangular à volta do centro), x para leste e z
/// para sul. O mesmo que `projetar` do site.
pub fn projetar(ll: &[P]) -> Vec<P> {
    if ll.is_empty() {
        return Vec::new();
    }
    let n = ll.len() as f64;
    let lon0 = ll.iter().map(|p| p.0).sum::<f64>() / n;
    let lat0 = ll.iter().map(|p| p.1).sum::<f64>() / n;
    let k = std::f64::consts::PI / 180.0 * R_TERRA;
    let c = (lat0 * std::f64::consts::PI / 180.0).cos();
    ll.iter()
        .map(|p| ((p.0 - lon0) * k * c, -(p.1 - lat0) * k))
        .collect()
}

/// `n` pontos à mesma distância uns dos outros ao longo de uma volta fechada.
fn reamostrar(pts: &[P], n: usize) -> Vec<P> {
    let mut acc = vec![0.0];
    for i in 1..pts.len() {
        acc.push(acc[i - 1] + dist(pts[i], pts[i - 1]));
    }
    let total = acc[acc.len() - 1] + dist(pts[0], pts[pts.len() - 1]);
    acc.push(total);
    let mut fora = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let d = total * i as f64 / n as f64;
        while j < pts.len() - 1 && acc[j + 1] < d {
            j += 1;
        }
        let a = pts[j];
        let b = pts[(j + 1) % pts.len()];
        let seg = acc[j + 1] - acc[j];
        let k = if seg > 0.0 { (d - acc[j]) / seg } else { 0.0 };
        fora.push((a.0 + k * (b.0 - a.0), a.1 + k * (b.1 - a.1)));
    }
    fora
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Semelhança que leva um ponto do traçado real (metros, de [`projetar`]) às coordenadas do
/// jogo. Em números complexos: jogo = a·real + b, ou a·conj(real) + b com `espelho`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alinhamento {
    pub a: P,
    pub b: P,
    pub espelho: bool,
    /// Erro médio (raiz da média dos quadrados), em metros.
    pub erro_m: f64,
}

impl Alinhamento {
    pub fn aplicar(&self, p: P) -> P {
        let (x, y) = if self.espelho { (p.0, -p.1) } else { p };
        (
            self.a.0 * x - self.a.1 * y + self.b.0,
            self.a.0 * y + self.a.1 * x + self.b.1,
        )
    }
}

/// Pontos reamostrados para escolher o espelho, o sentido e o começo (como o site).
const N_GROSSO: usize = 256;
/// Pontos para acertar o começo à volta do melhor (um a cada ~5 m numa pista de 5 km): o
/// carro anda por cima, e o começo do traçado real só se acerta de ponto em ponto.
const N_FINO: usize = 1024;
/// Começos experimentados no passo fino, de cada lado do melhor do passo grosso.
const JANELA_FINA: usize = 6;

type Pts = Vec<P>;

fn media(v: &[P]) -> P {
    let n = v.len() as f64;
    (
        v.iter().map(|p| p.0).sum::<f64>() / n,
        v.iter().map(|p| p.1).sum::<f64>() / n,
    )
}

fn centrar(v: &[P]) -> (P, Pts) {
    let m = media(v);
    (m, v.iter().map(|p| (p.0 - m.0, p.1 - m.1)).collect())
}

/// O real reamostrado, espelhado e/ou invertido (as 4 formas de o ler).
fn forma(r: &[P], espelho: bool, inverso: bool) -> Pts {
    let mut v: Pts = if espelho {
        r.iter().map(|p| (p.0, -p.1)).collect()
    } else {
        r.to_vec()
    };
    if inverso {
        v.reverse();
    }
    v
}

/// Para o começo `k`: a = Σ jogo·conj(real) / Σ |real|² (mínimos quadrados em complexos) e
/// o erro médio (raiz da média dos quadrados).
fn ajuste(jc: &[P], rc: &[P], sr: f64, k: usize) -> (P, f64) {
    let n = jc.len();
    let (mut re, mut im) = (0.0, 0.0);
    for (i, j) in jc.iter().enumerate() {
        let q = rc[(i + k) % n];
        re += j.0 * q.0 + j.1 * q.1;
        im += j.1 * q.0 - j.0 * q.1;
    }
    let a = (re / sr, im / sr);
    let mut e = 0.0;
    for (i, j) in jc.iter().enumerate() {
        let q = rc[(i + k) % n];
        let dx = a.0 * q.0 - a.1 * q.1 - j.0;
        let dy = a.0 * q.1 + a.1 * q.0 - j.1;
        e += dx * dx + dy * dy;
    }
    (a, (e / n as f64).sqrt())
}

/// Alinha o traçado real com o desenhado pelo jogo, sem saber onde é a partida nem o
/// sentido no traçado real: experimenta todos os começos, os dois sentidos e o espelho (com
/// 256 pontos, como o site) e depois acerta o começo com 1024 pontos à volta do melhor.
/// `None` se nem o melhor encaixar: erro acima de 4 % do tamanho da pista ou escala longe
/// de 1 (o jogo e o mapa estão os dois em metros). As mesmas regras do site (`alinhar`).
pub fn alinhar(jogo: &[P], real_m: &[P]) -> Option<Alinhamento> {
    if jogo.len() < 10 || real_m.len() < 10 {
        return None;
    }
    // Passo grosso: espelho, sentido e começo.
    let (_, jc) = centrar(&reamostrar(jogo, N_GROSSO));
    let r0 = reamostrar(real_m, N_GROSSO);
    let mut melhor: Option<(f64, bool, bool, usize)> = None;
    for espelho in [false, true] {
        for inverso in [false, true] {
            let (_, rc) = centrar(&forma(&r0, espelho, inverso));
            let sr: f64 = rc.iter().map(|p| p.0 * p.0 + p.1 * p.1).sum();
            if sr <= 0.0 {
                continue;
            }
            for k in 0..N_GROSSO {
                let (_, erro) = ajuste(&jc, &rc, sr, k);
                if melhor.is_none_or(|m| erro < m.0) {
                    melhor = Some((erro, espelho, inverso, k));
                }
            }
        }
    }
    let (_, espelho, inverso, k0) = melhor?;
    // Passo fino: o ponto k do grosso é o 4k do fino (ou o 4k+3, lido ao contrário).
    let (mj, jc) = centrar(&reamostrar(jogo, N_FINO));
    let tamanho = (jc.iter().map(|p| p.0 * p.0 + p.1 * p.1).sum::<f64>() / N_FINO as f64).sqrt();
    let (mr, rc) = centrar(&forma(&reamostrar(real_m, N_FINO), espelho, inverso));
    let sr: f64 = rc.iter().map(|p| p.0 * p.0 + p.1 * p.1).sum();
    let passo = N_FINO / N_GROSSO;
    let centro = k0 * passo + N_FINO;
    let mut fino: Option<(P, f64)> = None;
    for k in centro - JANELA_FINA..=centro + JANELA_FINA {
        let (a, erro) = ajuste(&jc, &rc, sr, k % N_FINO);
        if fino.is_none_or(|f| erro < f.1) {
            fino = Some((a, erro));
        }
    }
    let (a, erro_m) = fino?;
    // b leva o centro do real (já espelhado) ao centro do jogo.
    let b = (
        mj.0 - (a.0 * mr.0 - a.1 * mr.1),
        mj.1 - (a.0 * mr.1 + a.1 * mr.0),
    );
    let escala = a.0.hypot(a.1);
    (erro_m <= 0.04 * tamanho && (0.8..=1.25).contains(&escala)).then_some(Alinhamento {
        a,
        b,
        espelho,
        erro_m,
    })
}

/// O contorno real nas coordenadas do jogo (para o ecrã o desenhar por baixo do contorno
/// do jogo), alinhado com os pontos que o jogo desenhou. `None` sem traçado para esta pista
/// ou se não encaixar.
pub fn real_no_jogo(jogo: &str, pista: i64, pontos_jogo: &[(f32, f32)]) -> Option<Vec<(f32, f32)>> {
    let t = tracado(jogo, pista)?;
    let real = projetar(&t.lonlat);
    let j: Vec<P> = pontos_jogo
        .iter()
        .filter(|p| p.0.is_finite() && p.1.is_finite())
        .map(|&(x, z)| (f64::from(x), f64::from(z)))
        .collect();
    let al = alinhar(&j, &real)?;
    Some(
        real.iter()
            .map(|&p| {
                let (x, z) = al.aplicar(p);
                (x as f32, z as f32)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O jogo "desenha" a pista: o traçado real rodado, espelhado, deslocado e com outro
    /// começo e sentido, como o referencial do jogo pode ser face ao norte.
    fn como_o_jogo(
        real: &[P],
        ang: f64,
        espelho: bool,
        desvio: P,
        comeco: usize,
    ) -> Vec<(f32, f32)> {
        let (c, s) = (ang.cos(), ang.sin());
        let mut v: Vec<(f32, f32)> = real
            .iter()
            .map(|&(x, y)| {
                let y = if espelho { -y } else { y };
                (
                    (c * x - s * y + desvio.0) as f32,
                    (s * x + c * y + desvio.1) as f32,
                )
            })
            .collect();
        let n = v.len();
        v.rotate_left(comeco % n);
        v.reverse();
        v
    }

    #[test]
    fn a_copia_da_app_e_igual_a_do_site() {
        let site = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../web/public/dados/pistas-osm.json");
        let s = std::fs::read_to_string(&site).expect("web/public/dados/pistas-osm.json");
        assert_eq!(
            s, DADOS,
            "assets/pistas-osm.json desatualizado: correr scripts/pistas_osm.py atualizar"
        );
    }

    #[test]
    fn le_as_pistas_do_ficheiro() {
        let ts = ler(DADOS);
        assert!(ts.len() >= 27, "{}", ts.len());
        assert!(tracado("f1-25", 10).is_some(), "Spa");
        // As inversas usam o traçado da normal (o alinhamento acerta o sentido).
        for (inv, base) in [(39, 7), (40, 17), (41, 26)] {
            assert_eq!(
                tracado("f1-25", inv).unwrap().lonlat,
                tracado("f1-25", base).unwrap().lonlat
            );
        }
        // As pistas "em preparação" no ficheiro não têm traçado.
        let v: serde_json::Value = serde_json::from_str(DADOS).unwrap();
        for p in v["em_preparacao"].as_array().unwrap() {
            assert!(tracado("f1-25", p["pista"].as_i64().unwrap()).is_none());
        }
        assert!(tracado("iracing", 10).is_none());
        assert!(ler("{}").is_empty() && ler("lixo").is_empty());
        // Pontos espalhados pelo mundo: fora.
        let mau = r#"{"pistas":[{"jogo":"f1-25","pista":1,"lonlat":[[0,0],[1,1],[2,2],[3,3],[4,4],[5,5],[6,6],[7,7],[8,8],[9,9]]}]}"#;
        assert!(ler(mau).is_empty());
    }

    #[test]
    fn alinha_o_real_com_o_desenho_do_jogo_sem_offsets_a_mao() {
        for pista in [
            0, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 20, 26, 27, 29, 30, 31, 32,
            39,
        ] {
            let t = tracado("f1-25", pista).unwrap();
            let real = projetar(&t.lonlat);
            let jogo = como_o_jogo(&real, 1.1, true, (-350.0, 820.0), 17);
            let r = real_no_jogo("f1-25", pista, &jogo).expect("encaixa");
            // Cada ponto do real vai parar ao seu ponto no desenho do jogo, a menos de 2 m
            // (o que sobra do ajuste feito com pontos reamostrados). No ecrã (uma pista de
            // 5 km em ~400 px), uma fração de píxel.
            let (c, s) = (1.1f64.cos(), 1.1f64.sin());
            for (p, q) in r.iter().zip(&real) {
                let (x, y) = (q.0, -q.1);
                let esperado = (c * x - s * y - 350.0, s * x + c * y + 820.0);
                let d = (f64::from(p.0) - esperado.0).hypot(f64::from(p.1) - esperado.1);
                assert!(d < 2.0, "pista {pista}: {d} m");
            }
        }
    }

    #[test]
    fn alinhar_e_rapido() {
        // Corre na thread dos pacotes, uma vez por volta de referência nova: em release fica
        // perto de 1 ms; aqui (debug, CI) só se garante que não passa de meio segundo.
        let real = projetar(&tracado("f1-25", 7).unwrap().lonlat);
        let jogo = como_o_jogo(&real, 2.0, false, (10.0, -40.0), 5);
        let t = std::time::Instant::now();
        assert!(real_no_jogo("f1-25", 7, &jogo).is_some());
        assert!(
            t.elapsed() < std::time::Duration::from_millis(500),
            "{:?}",
            t.elapsed()
        );
    }

    #[test]
    fn nao_mostra_o_real_quando_nao_encaixa() {
        // Outra pista (Monza desenhada pelo jogo, traçado de Spa): não encaixa.
        let monza = projetar(&tracado("f1-25", 11).unwrap().lonlat);
        let jogo = como_o_jogo(&monza, 0.3, false, (0.0, 0.0), 0);
        assert!(real_no_jogo("f1-25", 10, &jogo).is_none());
        // A mesma forma com o dobro do tamanho (unidades erradas): não.
        let grande: Vec<(f32, f32)> = jogo.iter().map(|p| (p.0 * 2.0, p.1 * 2.0)).collect();
        assert!(real_no_jogo("f1-25", 11, &grande).is_none());
        // Poucos pontos ou pista sem traçado: não.
        assert!(real_no_jogo("f1-25", 11, &jogo[..5]).is_none());
        assert!(real_no_jogo("f1-25", 99, &jogo).is_none());
    }
}
