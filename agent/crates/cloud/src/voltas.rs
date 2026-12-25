//! Envio das voltas para a cloud (passo 2.2, parte 4): as voltas que a app guarda numa fila
//! local seguem para o Supabase pouco depois de cada uma (ver [`crate::envio`]), com a sessão
//! do piloto.
//!
//! Fila no PC: `<pasta>/<id local>/sessao.json` (a sessão e, depois de criada, o id dela na
//! cloud) e, por volta, `volta-<n>.zst` (o ficheiro do `lapfile`) + `volta-<n>.json` (tempos);
//! `curvas-<n>.json` são medidas por curva feitas só depois de a volta sair.
//! Escreve-se sempre num `.tmp` e troca-se: uma queda a meio nunca deixa um ficheiro a meio.
//! Marcas na pasta da sessão (ficheiros vazios):
//! - `fechada`: acabou de vez (sessão nova, app fechada): manda o resumo e sai da fila;
//! - `parada`: o jogo está parado há muito: conta como acabada e o resumo segue, mas a pasta
//!   fica, porque o piloto pode voltar à mesma sessão (as voltas vão para a mesma da cloud);
//! - `resumo-enviado`: o servidor já tem o resumo da licença (só aceita um por sessão);
//! - `desfeita-<n>`: um flashback apagou a volta `n` depois de ela seguir: tira-se da cloud
//!   antes de enviar a que a substitui.
//!
//! Os extras da volta (`extras-*`, `concorrentes.json`) são de [`crate::extras`]: seguem depois,
//! à parte, e aqui só saem do disco com a volta deles.
//!
//! Envio (pode repetir-se sem duplicar nada): cria a sessão (guarda o id), envia cada volta
//! para o Storage (`laps/<piloto>/<sessão>/<n>.zst`) e regista-a na tabela `laps`; "já
//! existe" (409) conta como feito. Recusa definitiva (4xx) deita fora só aquela volta ou
//! sessão; sessão expirada (401), limite, servidor em baixo ou sem rede: pára e tenta depois.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use crate::{Config, Pedido, Transport, extras};

/// A sessão, como vai para a tabela `sessions`.
#[derive(Debug, Clone, PartialEq)]
pub struct NovaSessao {
    /// "f1-25" ou "iracing".
    pub jogo: String,
    pub ano_regras: u16,
    pub pista: String,
    pub carro: String,
    /// "treino", "qualificacao", "sprint", "corrida", "contra-relogio".
    pub tipo_sessao: String,
    pub condicoes: Value,
}

/// Os tempos de uma volta e as medidas por curva (o resto está no ficheiro).
#[derive(Debug, Clone, PartialEq)]
pub struct MetaVolta {
    pub numero: u16,
    pub tempo_ms: Option<u32>,
    pub s1_ms: Option<u32>,
    pub s2_ms: Option<u32>,
    pub s3_ms: Option<u32>,
    pub valida: bool,
    /// Tempo de cada microsetor (ms), só com tempo oficial; a soma é `tempo_ms`.
    pub microsetores_ms: Option<Vec<u32>>,
    /// Medidas por curva (tabela `corner_metrics`); pode estar vazio.
    pub curvas: Vec<MetricaCurva>,
    /// O mapa da pista, se esta volta o desenhou (posições publicadas pelo jogo).
    pub mapa: Option<Mapa>,
    /// O setup do carro nesta volta (do jogo), já em `{"nome": número}`; ver [`setup_ok`].
    pub setup: Option<Value>,
    /// Combustível gasto na volta (kg) e subida do desgaste do pneu mais gasto (pontos %),
    /// medidos pela app; ver [`combustivel_ok`] e [`desgaste_ok`]. Privados na cloud
    /// (`lap_consumo`, só o dono lê).
    pub combustivel_kg: Option<f32>,
    pub desgaste_pct: Option<f32>,
    /// Composto visual dos pneus nessa volta; só vai com combustível ou desgaste.
    pub composto: Option<u8>,
    /// Onde o jogo anulou a volta (m desde a meta; 0 = já começou anulada), se se sabe; ver
    /// [`anulada_ok`]. Só vai numa volta anulada.
    pub anulada_m: Option<f32>,
}

/// As mesmas regras da tabela (`laps.anulada_m`): metros, entre 0 e 30 km.
pub fn anulada_ok(m: f32) -> bool {
    m.is_finite() && (0.0..=30_000.0).contains(&m)
}

/// As mesmas regras da tabela (`lap_consumo`): número entre 0 e 10 kg.
pub fn combustivel_ok(kg: f32) -> bool {
    kg.is_finite() && (0.0..=10.0).contains(&kg)
}

/// As mesmas regras da tabela (`lap_consumo`): número entre 0 e 25 pontos percentuais.
pub fn desgaste_ok(pct: f32) -> bool {
    pct.is_finite() && (0.0..=25.0).contains(&pct)
}

/// A mesma regra da base de dados (`setup_valores_ok`): objeto com nomes curtos
/// (`[a-z0-9_]{1,40}`) e só números ou sim/não, até 2 níveis, e pequeno.
pub fn setup_ok(v: &Value) -> bool {
    fn nome(k: &str) -> bool {
        (1..=40).contains(&k.len())
            && k.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }
    fn folha(v: &Value) -> bool {
        v.is_number() || v.is_boolean()
    }
    let Some(o) = v.as_object() else {
        return false;
    };
    v.to_string().len() < 4_000
        && o.iter().all(|(k, x)| {
            nome(k)
                && (folha(x)
                    || x.as_object()
                        .is_some_and(|o2| o2.iter().all(|(k2, y)| nome(k2) && folha(y))))
        })
}

/// Mapa da pista: o contorno (x, z em metros, coordenadas do jogo) e as curvas numeradas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mapa {
    pub pontos: Vec<(f32, f32)>,
    pub curvas: Vec<(u8, f32, f32)>,
}

/// Colunas de `laps` que são extras (mais recentes que a tabela): sem elas a volta entra.
const EXTRAS_DA_VOLTA: &[&str] = &[
    "microsetores_ms",
    "mapa",
    "setup",
    "combustivel_kg",
    "desgaste_pct",
    "composto",
    "anulada_m",
];

/// A coluna extra que o PostgREST diz que não existe ("Could not find the 'x' column…").
fn coluna_em_falta(corpo: &str) -> Option<&'static str> {
    EXTRAS_DA_VOLTA
        .iter()
        .copied()
        .find(|c| corpo.contains(&format!("'{c}' column")))
}

/// Pontos do contorno (um a cada 10 m: 2000 dão 20 km de pista).
pub const MAPA_PONTOS: std::ops::RangeInclusive<usize> = 10..=2_000;

impl Mapa {
    /// As mesmas regras da tabela (`public.mapa_ok`).
    pub fn valido(&self) -> bool {
        let c = |v: f32| v.is_finite() && v.abs() <= 100_000.0;
        let mut numeros: Vec<u8> = self.curvas.iter().map(|k| k.0).collect();
        numeros.sort_unstable();
        numeros.dedup();
        MAPA_PONTOS.contains(&self.pontos.len())
            && self.pontos.iter().all(|&(x, z)| c(x) && c(z))
            && self.curvas.len() <= 60
            && numeros.len() == self.curvas.len()
            && self
                .curvas
                .iter()
                .all(|&(n, x, z)| (1..=60).contains(&n) && c(x) && c(z))
    }

    /// Ao décimo de metro (chega para desenhar e poupa espaço).
    fn json(&self) -> Value {
        let r = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
        json!({
            "pts": self.pontos.iter().map(|&(x, z)| json!([r(x), r(z)])).collect::<Vec<_>>(),
            "curvas": self.curvas.iter().map(|&(n, x, z)| json!([n, r(x), r(z)])).collect::<Vec<_>>(),
        })
    }

    fn de_json(v: &Value) -> Option<Self> {
        let f = |v: &Value| v.as_f64().map(|x| x as f32);
        let pontos = v
            .get("pts")?
            .as_array()?
            .iter()
            .map(|p| match p.as_array()?.as_slice() {
                [x, z] => Some((f(x)?, f(z)?)),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        let curvas = v
            .get("curvas")?
            .as_array()?
            .iter()
            .map(|p| match p.as_array()?.as_slice() {
                [n, x, z] => Some((u8::try_from(n.as_u64()?).ok()?, f(x)?, f(z)?)),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        let m = Self { pontos, curvas };
        m.valido().then_some(m)
    }
}

/// Máximo de microsetores por volta (o mesmo limite da tabela).
pub const MAX_MICROSETORES: usize = 100;

/// As mesmas regras da tabela: 1 a 100 tempos de 0 a 1 h, que somam o tempo oficial.
fn microsetores_ok(m: &[u32], tempo: Option<u32>) -> bool {
    let Some(tempo) = tempo else { return false };
    (1..=MAX_MICROSETORES).contains(&m.len())
        && m.iter().all(|&v| v <= 3_600_000)
        && m.iter().map(|&v| u64::from(v)).sum::<u64>() == u64::from(tempo)
}

/// Uma curva medida numa volta (colunas de `corner_metrics`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricaCurva {
    pub curva: u8,
    pub travagem_m: f32,
    pub vmin_kmh: f32,
    pub aceleracao_m: f32,
    pub delta_ms: Option<i32>,
}

impl MetricaCurva {
    /// As mesmas regras da tabela.
    fn valida(&self) -> bool {
        let m = |v: f32| v.is_finite() && (0.0..=30_000.0).contains(&v);
        (1..=60).contains(&self.curva)
            && m(self.travagem_m)
            && m(self.aceleracao_m)
            && self.vmin_kmh.is_finite()
            && (0.0..=500.0).contains(&self.vmin_kmh)
            && self
                .delta_ms
                .is_none_or(|d| (-60_000..=60_000).contains(&d))
    }

    fn json(&self) -> Value {
        json!({
            "curva": self.curva, "travagem_m": self.travagem_m, "vmin_kmh": self.vmin_kmh,
            "aceleracao_m": self.aceleracao_m, "delta_ms": self.delta_ms,
        })
    }

    fn de_json(v: &Value) -> Option<Self> {
        let f = |k: &str| v.get(k)?.as_f64().map(|x| x as f32);
        let m = Self {
            curva: v
                .get("curva")?
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())?,
            travagem_m: f("travagem_m")?,
            vmin_kmh: f("vmin_kmh")?,
            aceleracao_m: f("aceleracao_m")?,
            delta_ms: match v.get("delta_ms") {
                Some(Value::Null) | None => None,
                Some(n) => Some(n.as_i64().and_then(|n| i32::try_from(n).ok())?),
            },
        };
        m.valida().then_some(m)
    }
}

const JOGOS: [&str; 4] = ["f1-25", "iracing", "acc", "lmu"];
const TIPOS: [&str; 5] = [
    "treino",
    "qualificacao",
    "sprint",
    "corrida",
    "contra-relogio",
];
/// O bucket aceita até 8 MB por volta (o máximo que o lapfile escreve e o site lê).
const MAX_VOLTA: u64 = 8 * 1024 * 1024;
/// Uma sessão que não saiu em tantos dias já não sai: deita-se fora.
pub const MAX_IDADE_DIAS: u64 = 14;

fn texto_ok(s: &str) -> bool {
    (1..=60).contains(&s.chars().count()) && !s.chars().any(char::is_control)
}

fn tempo_ok(t: Option<u32>) -> bool {
    t.is_none_or(|v| (1..=3_600_000).contains(&v))
}

impl NovaSessao {
    /// As mesmas regras da tabela (a base de dados volta a verificar).
    pub fn valida(&self) -> bool {
        JOGOS.contains(&self.jogo.as_str())
            && (2020..=2100).contains(&self.ano_regras)
            && texto_ok(&self.pista)
            && texto_ok(&self.carro)
            && TIPOS.contains(&self.tipo_sessao.as_str())
            && self.condicoes.is_object()
            && self.condicoes.to_string().len() < 4_000
    }

    fn de_json(v: &Value) -> Option<Self> {
        let t = |k: &str| v.get(k)?.as_str().map(str::to_string);
        Some(Self {
            jogo: t("jogo")?,
            ano_regras: v
                .get("ano_regras")?
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())?,
            pista: t("pista")?,
            carro: t("carro")?,
            tipo_sessao: t("tipo_sessao")?,
            condicoes: v.get("condicoes")?.clone(),
        })
    }

    fn json(&self) -> Value {
        json!({
            "jogo": self.jogo, "ano_regras": self.ano_regras, "pista": self.pista,
            "carro": self.carro, "tipo_sessao": self.tipo_sessao, "condicoes": self.condicoes,
        })
    }
}

impl MetaVolta {
    pub fn valida(&self) -> bool {
        self.numero <= 500
            && self.curvas.len() <= 60
            && tempo_ok(self.tempo_ms)
            && tempo_ok(self.s1_ms)
            && tempo_ok(self.s2_ms)
            && tempo_ok(self.s3_ms)
            && self
                .microsetores_ms
                .as_deref()
                .is_none_or(|m| microsetores_ok(m, self.tempo_ms))
    }

    /// A linha da tabela `laps` (sem as curvas).
    fn json(&self) -> Value {
        let mut v = json!({
            "numero": self.numero, "tempo_ms": self.tempo_ms, "s1_ms": self.s1_ms,
            "s2_ms": self.s2_ms, "s3_ms": self.s3_ms, "valida": self.valida,
        });
        // Só com valor: sem a chave, uma base de dados ainda sem a coluna aceita a volta.
        if let Some(m) = &self.microsetores_ms {
            v["microsetores_ms"] = json!(m);
        }
        if let Some(m) = &self.mapa {
            v["mapa"] = m.json();
        }
        if let Some(st) = self.setup.as_ref().filter(|s| setup_ok(s)) {
            v["setup"] = st.clone();
        }
        if let Some(kg) = self.combustivel_kg.filter(|&k| combustivel_ok(k)) {
            v["combustivel_kg"] = json!(kg);
        }
        if let Some(pct) = self.desgaste_pct.filter(|&w| desgaste_ok(w)) {
            v["desgaste_pct"] = json!(pct);
        }
        if let Some(c) = self.composto
            && (v.get("combustivel_kg").is_some() || v.get("desgaste_pct").is_some())
        {
            v["composto"] = json!(c);
        }
        if let Some(m) = self.anulada_m.filter(|&m| !self.valida && anulada_ok(m)) {
            // Ao décimo de metro (chega: há um pacote a cada metro ou mais).
            v["anulada_m"] = json!((f64::from(m) * 10.0).round() / 10.0);
        }
        v
    }

    /// O que fica no PC (linha + curvas).
    fn json_fila(&self) -> Value {
        let mut v = self.json();
        v["curvas"] = Value::Array(self.curvas.iter().map(MetricaCurva::json).collect());
        v
    }

    fn de_json(v: &Value) -> Option<Self> {
        let t = |k: &str| match v.get(k) {
            Some(Value::Null) | None => Some(None),
            Some(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()).map(Some),
        };
        let m = Self {
            numero: v
                .get("numero")?
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())?,
            tempo_ms: t("tempo_ms")?,
            s1_ms: t("s1_ms")?,
            s2_ms: t("s2_ms")?,
            s3_ms: t("s3_ms")?,
            valida: v.get("valida")?.as_bool()?,
            microsetores_ms: None,
            // Um mapa estranho sai; a volta fica (é um extra).
            mapa: v.get("mapa").and_then(Mapa::de_json),
            // Um setup estranho sai; a volta fica (é um extra).
            setup: v.get("setup").filter(|s| setup_ok(s)).cloned(),
            // Consumo estranho sai; a volta fica (é um extra).
            combustivel_kg: v
                .get("combustivel_kg")
                .and_then(Value::as_f64)
                .map(|x| x as f32)
                .filter(|&k| combustivel_ok(k)),
            desgaste_pct: v
                .get("desgaste_pct")
                .and_then(Value::as_f64)
                .map(|x| x as f32)
                .filter(|&w| desgaste_ok(w)),
            composto: v
                .get("composto")
                .and_then(Value::as_u64)
                .and_then(|c| u8::try_from(c).ok()),
            // Um sítio estranho sai; a volta fica (é um extra).
            anulada_m: v
                .get("anulada_m")
                .and_then(Value::as_f64)
                .map(|x| x as f32)
                .filter(|&m| anulada_ok(m)),
            // Medidas estranhas saem; a volta fica (as medidas são um extra).
            curvas: v.get("curvas").map(curvas_de_json).unwrap_or_default(),
        };
        // Microsetores estranhos saem; a volta fica (são um extra).
        let micro = v
            .get("microsetores_ms")
            .and_then(Value::as_array)
            .and_then(|a| {
                a.iter()
                    .map(|n| n.as_u64().and_then(|n| u32::try_from(n).ok()))
                    .collect::<Option<Vec<u32>>>()
            })
            .filter(|ms| microsetores_ok(ms, m.tempo_ms));
        let m = Self {
            microsetores_ms: micro,
            ..m
        };
        m.valida().then_some(m)
    }
}

/// As medidas por curva de uma lista em JSON, sem as estranhas.
fn curvas_de_json(v: &Value) -> Vec<MetricaCurva> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(MetricaCurva::de_json)
                .take(60)
                .collect()
        })
        .unwrap_or_default()
}

/// Marcas na pasta da sessão (ver o topo).
const FECHADA: &str = "fechada";
const PARADA: &str = "parada";
const RESUMO_ENVIADO: &str = "resumo-enviado";
const DESFEITA: &str = "desfeita-";

/// Duas threads mexem na fila (a que guarda e a que envia): cada "ver e mudar" faz-se com
/// isto trancado. Nunca durante um pedido à rede.
static DISCO: Mutex<()> = Mutex::new(());

pub(crate) fn trancar_disco() -> MutexGuard<'static, ()> {
    DISCO.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Escreve num `.tmp` e troca (nunca fica um ficheiro a meio).
pub(crate) fn escrever(path: &Path, dados: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, dados)?;
    fs::rename(&tmp, path)
}

/// Nome seguro para a pasta da sessão (só letras, algarismos e '-').
fn id_ok(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Põe uma sessão na fila, presa ao piloto (`piloto` = id da conta): só essa conta a envia.
/// `id_local` identifica-a no PC (ex.: a hora de início).
pub fn guardar_sessao(
    fila: &Path,
    id_local: &str,
    piloto: &str,
    s: &NovaSessao,
) -> io::Result<PathBuf> {
    if !id_ok(id_local) || !s.valida() || !uuid_ok(piloto) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "sessão inválida",
        ));
    }
    let pasta = fila.join(id_local);
    // O envio deita fora uma pasta sem `sessao.json`: nunca a pode ver a meio.
    let _disco = trancar_disco();
    fs::create_dir_all(&pasta)?;
    let doc = json!({ "sessao": s.json(), "remota": null, "piloto": piloto });
    escrever(&pasta.join("sessao.json"), doc.to_string().as_bytes())?;
    Ok(pasta)
}

/// Contagens da sessão para a licença (passo 2.4). O servidor (`resumo-sessao`) valida-as
/// contra as voltas gravadas e calcula a licença; aqui só se guardam e enviam.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ResumoSessao {
    pub km: f32,
    pub incidentes: u16,
    pub contactos: u16,
    pub saidas_pista: u16,
    pub acidentes_causados: u16,
    pub penalizacoes: u16,
    pub voltas_apagadas: u16,
    pub adversarios: u8,
    pub terminou: bool,
}

/// Limites do servidor (`_shared/resumo.ts`): acima disto recusa o resumo todo.
const RESUMO_MAX_KM: f32 = 2_000.0;
const RESUMO_MAX_CONTAGEM: u16 = 500;
const RESUMO_MAX_ADVERSARIOS: u8 = 40;

impl ResumoSessao {
    /// Dentro dos limites do servidor (as contagens ficam no teto em vez de o resumo se
    /// perder: um bug na contagem não deita fora a sessão).
    pub fn ajustado(self) -> Option<Self> {
        if !self.km.is_finite() || self.km < 0.0 {
            return None;
        }
        let c = |n: u16| n.min(RESUMO_MAX_CONTAGEM);
        Some(Self {
            km: self.km.min(RESUMO_MAX_KM),
            incidentes: c(self.incidentes),
            contactos: c(self.contactos),
            saidas_pista: c(self.saidas_pista),
            acidentes_causados: c(self.acidentes_causados),
            penalizacoes: c(self.penalizacoes),
            voltas_apagadas: c(self.voltas_apagadas),
            adversarios: self.adversarios.min(RESUMO_MAX_ADVERSARIOS),
            terminou: self.terminou,
        })
    }

    pub fn json(&self) -> Value {
        json!({
            "km": (f64::from(self.km) * 10.0).round() / 10.0,
            "incidentes": self.incidentes,
            "contactos": self.contactos,
            "saidas_pista": self.saidas_pista,
            "acidentes_causados": self.acidentes_causados,
            "penalizacoes": self.penalizacoes,
            "voltas_apagadas": self.voltas_apagadas,
            "adversarios": self.adversarios,
            "terminou": self.terminou,
        })
    }
}

/// Guarda (ou atualiza) o resumo da sessão na fila. Vai para o servidor quando a sessão
/// acabar e as voltas estiverem todas enviadas (o servidor confere-o com elas). Se já seguiu
/// um ([`resumo_ja_seguiu`]), este não se guarda: o servidor só aceita um por sessão.
pub fn guardar_resumo(pasta_sessao: &Path, r: &ResumoSessao) -> io::Result<()> {
    let Some(r) = r.ajustado() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "resumo inválido",
        ));
    };
    if !pasta_sessao.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "sessão sem pasta"));
    }
    let _disco = trancar_disco();
    if resumo_ja_seguiu(pasta_sessao) {
        return Ok(());
    }
    escrever(
        &pasta_sessao.join("resumo.json"),
        r.json().to_string().as_bytes(),
    )
}

/// O servidor já tem o resumo da licença desta sessão: o que acontecer daqui para a frente já
/// não entra nele.
pub fn resumo_ja_seguiu(pasta_sessao: &Path) -> bool {
    pasta_sessao.join(RESUMO_ENVIADO).is_file()
}

/// Um especialista da equipa virtual na sessão: quantas observações entregou, quantas o
/// engenheiro disse, e a última e a última importante como ids de pedaços de voz (o site
/// mostra-as na língua de quem vê). Ver a tabela `sessao_equipa`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaEquipa {
    pub id: String,
    pub observacoes: u32,
    pub ditas: u32,
    pub ultima: Vec<String>,
    pub importante: Vec<String>,
}

/// Os especialistas que existem (os mesmos ids de `Specialist::id`, sem o engenheiro).
const ESPECIALISTAS: [&str; 9] = [
    "performance",
    "spotter",
    "diretor",
    "pneus",
    "energia",
    "estratega",
    "meteorologia",
    "setup",
    "sistemas",
];
/// Limites (os mesmos da base de dados, `sessao_equipa_ok`).
const EQUIPA_MAX_CONTAGEM: u32 = 100_000;
const EQUIPA_MAX_PEDACOS: usize = 12;

fn pedaco_ok(id: &str) -> bool {
    (1..=60).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
}

impl LinhaEquipa {
    fn valida(&self) -> bool {
        ESPECIALISTAS.contains(&self.id.as_str())
            && self.observacoes <= EQUIPA_MAX_CONTAGEM
            && self.ditas <= self.observacoes
            && self.ultima.len() <= EQUIPA_MAX_PEDACOS
            && self.importante.len() <= EQUIPA_MAX_PEDACOS
            && self
                .ultima
                .iter()
                .chain(&self.importante)
                .all(|p| pedaco_ok(p))
    }
}

/// O JSON da equipa para a cloud, ou `None` se alguma linha for estranha ou repetida.
pub fn equipa_json(linhas: &[LinhaEquipa]) -> Option<Value> {
    let mut vistos = std::collections::HashSet::new();
    if linhas.is_empty()
        || linhas.len() > ESPECIALISTAS.len()
        || !linhas
            .iter()
            .all(|l| l.valida() && vistos.insert(l.id.as_str()))
    {
        return None;
    }
    Some(json!({
        "especialistas": linhas.iter().map(|l| json!({
            "id": l.id,
            "observacoes": l.observacoes,
            "ditas": l.ditas,
            "ultima": l.ultima,
            "importante": l.importante,
        })).collect::<Vec<_>>()
    }))
}

/// Guarda (ou atualiza) o resumo da equipa virtual na fila. Vai com a sessão, depois das
/// voltas; é um extra (se falhar de vez, não trava nada).
pub fn guardar_equipa(pasta_sessao: &Path, linhas: &[LinhaEquipa]) -> io::Result<()> {
    let Some(v) = equipa_json(linhas) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "equipa inválida",
        ));
    };
    if !pasta_sessao.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "sessão sem pasta"));
    }
    let _disco = trancar_disco();
    escrever(&pasta_sessao.join("equipa.json"), v.to_string().as_bytes())
}

/// Marca a sessão como acabada: só então o envio a pode tirar da fila quando ficar vazia
/// (uma sessão a decorrer nunca perde a pasta).
pub fn fechar_sessao(pasta_sessao: &Path) -> io::Result<()> {
    if pasta_sessao.is_dir() {
        escrever(&pasta_sessao.join(FECHADA), b"")?;
    }
    Ok(())
}

/// O jogo está parado há tanto tempo que a sessão conta como acabada: o resumo pode seguir.
/// A pasta fica na fila; se o piloto voltar à mesma sessão, a volta seguinte
/// ([`guardar_volta`]) reabre-a e vai para a mesma sessão da cloud.
pub fn parar_sessao(pasta_sessao: &Path) -> io::Result<()> {
    if pasta_sessao.is_dir() {
        escrever(&pasta_sessao.join(PARADA), b"")?;
    }
    Ok(())
}

/// Um flashback apagou a volta `numero` depois de ela seguir para a fila: sai daqui e, no
/// envio seguinte, da cloud (se lá chegou). A mesma volta pode voltar a ser guardada a seguir.
pub fn desfazer_volta(pasta_sessao: &Path, numero: u16) -> io::Result<()> {
    if !pasta_sessao.join("sessao.json").is_file() {
        return Ok(());
    }
    let _disco = trancar_disco();
    escrever(&pasta_sessao.join(format!("{DESFEITA}{numero}")), b"")?;
    apagar_volta(pasta_sessao, numero);
    // Nem os extras: saem também do servidor. (Uma falha aí não prende a volta.)
    let _ = extras::desfazer(pasta_sessao, numero);
    // As medidas que chegaram depois dela também não são da que a substitui.
    apagar_curvas(pasta_sessao, numero);
    Ok(())
}

/// No arranque da app: todas as sessões que estão na fila são de antes, logo acabaram.
pub fn fechar_todas(fila: &Path) {
    for p in sessoes(fila) {
        let _ = fechar_sessao(&p);
    }
}

/// O que uma pasta da fila ocupa.
fn tamanho(pasta: &Path) -> u64 {
    fs::read_dir(pasta)
        .map(|rd| {
            rd.filter_map(|e| e.ok()?.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

/// Mantém a fila dentro de `max_bytes` e de [`MAX_IDADE_DIAS`]: saem primeiro os extras das
/// voltas (que têm também o seu próprio limite, [`extras::MAX_BYTES`]) e depois as sessões mais
/// antigas. Devolve quantas sessões saíram.
pub fn podar_fila(fila: &Path, max_bytes: u64) -> usize {
    let agora = std::time::SystemTime::now();
    let ocupa: u64 = sessoes(fila).iter().map(|p| tamanho(p)).sum();
    extras::podar(fila, extras::MAX_BYTES, ocupa, max_bytes);
    let mut lista: Vec<(PathBuf, u64, bool)> = sessoes(fila)
        .into_iter()
        .map(|p| {
            let tamanho = tamanho(&p);
            let velha = fs::metadata(p.join("sessao.json"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| agora.duration_since(t).ok())
                .is_some_and(|d| d.as_secs() > MAX_IDADE_DIAS * 24 * 3600);
            (p, tamanho, velha)
        })
        .collect();
    let mut total: u64 = lista.iter().map(|(_, t, _)| t).sum();
    let mut saiu = 0;
    // `sessoes` vem da mais antiga para a mais nova.
    lista.retain(|(p, t, velha)| {
        if *velha || total > max_bytes {
            if fs::remove_dir_all(p).is_ok() {
                total = total.saturating_sub(*t);
                saiu += 1;
            }
            false
        } else {
            true
        }
    });
    saiu
}

/// Põe uma volta na fila da sessão: primeiro o ficheiro, depois os tempos (é o `.json` que
/// diz que a volta está pronta para enviar). A pasta tem de existir.
pub fn guardar_volta(pasta_sessao: &Path, m: &MetaVolta, ficheiro: &[u8]) -> io::Result<()> {
    // Medidas estranhas saem; a volta fica (as medidas são um extra).
    let m = &MetaVolta {
        curvas: m
            .curvas
            .iter()
            .copied()
            .filter(MetricaCurva::valida)
            .take(60)
            .collect(),
        microsetores_ms: m
            .microsetores_ms
            .clone()
            .filter(|ms| microsetores_ok(ms, m.tempo_ms)),
        mapa: m.mapa.clone().filter(Mapa::valido),
        setup: m.setup.clone().filter(setup_ok),
        combustivel_kg: m.combustivel_kg.filter(|&k| combustivel_ok(k)),
        desgaste_pct: m.desgaste_pct.filter(|&w| desgaste_ok(w)),
        anulada_m: m.anulada_m.filter(|&a| anulada_ok(a)),
        ..m.clone()
    };
    if !m.valida() || ficheiro.is_empty() || ficheiro.len() as u64 > MAX_VOLTA {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "volta inválida",
        ));
    }
    let _disco = trancar_disco();
    if !pasta_sessao.join("sessao.json").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "sessão já não está na fila",
        ));
    }
    // O piloto voltou à sessão que se tinha dado por acabada.
    let _ = fs::remove_file(pasta_sessao.join(PARADA));
    // Os extras que lá estejam são de outra volta com este número.
    extras::apagar(pasta_sessao, m.numero);
    escrever(
        &pasta_sessao.join(format!("volta-{}.zst", m.numero)),
        ficheiro,
    )?;
    escrever(
        &pasta_sessao.join(format!("volta-{}.json", m.numero)),
        m.json_fila().to_string().as_bytes(),
    )
}

/// Põe na fila as medidas por curva de uma volta que já lá passou (feitas depois de ela sair:
/// ainda não havia com que as medir). Vão num ficheiro à parte (`curvas-<n>.json`): a volta
/// pode já estar na cloud, ou a ser enviada agora.
pub fn guardar_curvas(pasta_sessao: &Path, numero: u16, curvas: &[MetricaCurva]) -> io::Result<()> {
    let linhas: Vec<Value> = curvas
        .iter()
        .filter(|c| c.valida())
        .take(60)
        .map(MetricaCurva::json)
        .collect();
    if numero > 500 || linhas.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "medidas inválidas",
        ));
    }
    let _disco = trancar_disco();
    if !pasta_sessao.join("sessao.json").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "sessão já não está na fila",
        ));
    }
    escrever(
        &pasta_sessao.join(format!("curvas-{numero}.json")),
        Value::Array(linhas).to_string().as_bytes(),
    )
}

/// O id do piloto (claim `sub`) dentro do access token. Não verifica a assinatura: quem
/// verifica é o servidor (RLS); isto só serve para escolher a pasta no Storage.
pub fn piloto_do_token(jwt: &str) -> Option<String> {
    let parte = jwt.split('.').nth(1)?;
    let bytes = base64url(parte)?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let sub = v.get("sub")?.as_str()?;
    uuid_ok(sub).then(|| sub.to_string())
}

/// Id de conta do Supabase (UUID em minúsculas).
pub fn uuid_ok(s: &str) -> bool {
    s.len() == 36
        && s.chars().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit() && !c.is_ascii_uppercase()
            }
        })
}

fn base64url(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        } as u32)
    };
    if s.len() > 16_384 {
        return None;
    }
    let limpo = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(limpo.len() * 3 / 4);
    for bloco in limpo.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in bloco.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        match bloco.len() {
            4 => out.extend_from_slice(&bytes),
            3 => out.extend_from_slice(&bytes[..2]),
            2 => out.push(bytes[0]),
            _ => return None,
        }
    }
    Some(out)
}

/// O que aconteceu numa volta de envio.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ResumoVoltas {
    pub enviadas: usize,
    /// Recusadas de vez (ou estragadas no PC): deitadas fora.
    pub recusadas: usize,
    /// A sessão do piloto expirou: renovar e tentar outra vez.
    pub sessao_expirada: bool,
    /// Parou para tentar mais tarde (limite, servidor em baixo, sem rede).
    pub adiado: Option<String>,
    /// Parou com voltas por enviar: convém esperar mais antes de insistir. (Um resumo que
    /// ficou para depois não conta: não atrasa as voltas seguintes.)
    pub parou: bool,
    /// Voltas enviadas cujas medidas por curva não chegaram (são um extra: não travam nada).
    pub curvas_falhadas: usize,
    /// Voltas cujas medidas por curva seguiram depois delas ([`guardar_curvas`]).
    pub curvas_tarde: usize,
    /// Resumos de sessão (licença) aceites pelo servidor.
    pub resumos: usize,
    /// Resumos recusados de vez (sessão antiga, não bate com as voltas…): deitados fora.
    pub resumos_recusados: usize,
    /// Resumos da equipa virtual aceites.
    pub equipas: usize,
}

enum Passo {
    Feito,
    /// Recusa definitiva: deitar fora.
    Recusado,
    Expirada,
    Parar(String),
}

/// Respostas do PostgREST (tabelas). `duplicado_ok`: 409 = já lá está (conta como feito).
fn classificar(r: Result<(u16, String), String>, duplicado_ok: bool) -> (Passo, String) {
    match r {
        Ok((200..=299, corpo)) => (Passo::Feito, corpo),
        Ok((409, corpo)) if duplicado_ok => (Passo::Feito, corpo),
        Ok((401, _)) => (Passo::Expirada, String::new()),
        // 404: tabela ou caminho em falta no servidor (erro de configuração): nunca deita
        // nada fora, espera que corrijam.
        Ok((code @ (400 | 403 | 409 | 413 | 415 | 422), _)) => {
            (Passo::Recusado, format!("recusado ({code})"))
        }
        Ok((code, _)) => (
            Passo::Parar(format!("o servidor respondeu {code}")),
            String::new(),
        ),
        Err(e) => (Passo::Parar(e), String::new()),
    }
}

/// Respostas do Storage: responde 400 a quase tudo e põe o código verdadeiro no corpo
/// (`{"statusCode":"409","error":"Duplicate"}`, `"jwt expired"`).
fn classificar_storage(r: Result<(u16, String), String>) -> Passo {
    match r {
        Ok((200..=299, _)) => Passo::Feito,
        Ok((code @ (400..=499), corpo)) => {
            let c = corpo.to_ascii_lowercase();
            let codigo = serde_json::from_str::<Value>(&corpo)
                .ok()
                .and_then(|v| {
                    v.get("statusCode")
                        .map(|s| s.to_string().trim_matches('"').to_string())
                })
                .unwrap_or_default();
            if code == 409
                || codigo == "409"
                || c.contains("duplicate")
                || c.contains("already exists")
            {
                Passo::Feito
            } else if code == 401 || codigo == "401" || c.contains("jwt") {
                // Token expirado ou estragado: renovar e tentar outra vez. (Uma recusa da RLS
                // também vem como "Unauthorized", mas sem "jwt": essa é definitiva.)
                Passo::Expirada
            } else if code == 404
                || code == 429
                || codigo == "404"
                || codigo == "429"
                || codigo.starts_with('5')
                || matches!(code, 402 | 408)
                || matches!(codigo.as_str(), "402" | "408")
                || c.contains("limite_envio")
            {
                // Bucket em falta (configuração), limite de envio, projeto sem quota (402), tempo
                // esgotado (408) ou falha do servidor (que o Storage pode mandar com HTTP 400):
                // nunca deita nada fora.
                Passo::Parar(format!("o Storage respondeu {code}"))
            } else {
                Passo::Recusado
            }
        }
        Ok((code, _)) => Passo::Parar(format!("o Storage respondeu {code}")),
        Err(e) => Passo::Parar(e),
    }
}

/// Sessões na fila, da mais antiga para a mais nova (o id local começa pela hora).
pub(crate) fn sessoes(fila: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(fila) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(id_ok))
        .collect();
    v.sort();
    v
}

/// Voltas prontas de uma sessão (as que têm o `.json`), por número.
pub(crate) fn voltas(pasta: &Path) -> Vec<u16> {
    numerados(pasta, "volta-", ".json")
}

/// O que a passagem normal tem para mandar de uma sessão.
#[derive(Default)]
pub(crate) struct PorMandar {
    /// Há voltas prontas, ou desfeitas por tirar da cloud.
    pub voltas: bool,
    /// Medidas por curva, o resumo (com a sessão acabada ou parada) e o da equipa.
    pub avulsos: Vec<PathBuf>,
}

/// Lê a pasta uma vez só: pergunta-se isto antes de cada pedido dos extras.
pub(crate) fn por_mandar(pasta: &Path) -> PorMandar {
    let mut p = PorMandar::default();
    let Ok(rd) = fs::read_dir(pasta) else {
        return p;
    };
    let nomes: Vec<String> = rd
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    let acabou = nomes.iter().any(|n| n == FECHADA || n == PARADA);
    for n in &nomes {
        let numerado = |prefixo: &str, sufixo: &str| {
            n.strip_prefix(prefixo)
                .and_then(|n| n.strip_suffix(sufixo))
                .is_some_and(|n| n.parse::<u16>().is_ok())
        };
        p.voltas |= numerado("volta-", ".json") || numerado(DESFEITA, "");
        if numerado("curvas-", ".json") || n == "equipa.json" || (acabou && n == "resumo.json") {
            p.avulsos.push(pasta.join(n));
        }
    }
    p
}

/// Voltas com medidas por curva que chegaram depois delas (ver [`guardar_curvas`]).
fn voltas_com_curvas(pasta: &Path) -> Vec<u16> {
    numerados(pasta, "curvas-", ".json")
}

/// Os `<prefixo><número><sufixo>` de uma pasta, por número.
pub(crate) fn numerados(pasta: &Path, prefixo: &str, sufixo: &str) -> Vec<u16> {
    let Ok(rd) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut v: Vec<u16> = rd
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_prefix(prefixo)?.strip_suffix(sufixo)?.parse().ok())
        .collect();
    v.sort_unstable();
    v
}

fn apagar_volta(pasta: &Path, n: u16) {
    let _ = fs::remove_file(pasta.join(format!("volta-{n}.json")));
    let _ = fs::remove_file(pasta.join(format!("volta-{n}.zst")));
}

/// Envia as medidas por curva de uma volta que já está na cloud (`volta`: id da sessão na
/// cloud e número). Sem o id da volta (`id`: a volta já lá estava), pergunta-o; a resposta
/// passa pela mesma classificação: só "não existe" é definitivo. Repetir não duplica nada.
fn enviar_curvas(
    cfg: &Config,
    t: &dyn Transport,
    access_token: &str,
    volta: (&str, u16),
    id: Option<String>,
    curvas: &[MetricaCurva],
) -> Passo {
    let pedir = |url: &str, cabecalhos: &[(&str, &str)], corpo: Value, duplicado_ok: bool| {
        classificar(
            t.enviar(&Pedido {
                metodo: "POST",
                url: &format!("{}/rest/v1/{url}", cfg.url()),
                bearer: Some(access_token),
                apikey: cfg.anon_key(),
                tipo: "application/json",
                cabecalhos,
                corpo: corpo.to_string().as_bytes(),
            }),
            duplicado_ok,
        )
    };
    let id = match id {
        Some(id) => id,
        None => {
            let pergunta = json!({ "p_session": volta.0, "p_numero": volta.1 });
            match pedir("rpc/id_da_volta", &[], pergunta, false) {
                (Passo::Feito, corpo) => {
                    let id = serde_json::from_str::<Value>(&corpo)
                        .ok()
                        .and_then(|v| v.as_str().filter(|s| uuid_ok(s)).map(str::to_string));
                    let Some(id) = id else {
                        return Passo::Recusado;
                    };
                    id
                }
                (outro, _) => return outro,
            }
        }
    };
    let linhas: Vec<Value> = curvas
        .iter()
        .map(|c| {
            let mut v = c.json();
            v["lap_id"] = Value::String(id.clone());
            v
        })
        .collect();
    pedir(
        "corner_metrics?on_conflict=lap_id,curva",
        &[("Prefer", "resolution=ignore-duplicates,return=minimal")],
        Value::Array(linhas),
        true,
    )
    .0
}

/// Tira da fila a volta `n` que acabou de seguir (`enviada` = o `.json` lido antes do envio),
/// se ainda for a mesma: um flashback pode ter posto outra no lugar durante o envio.
fn volta_seguiu(pasta: &Path, n: u16, enviada: &[u8]) {
    let _disco = trancar_disco();
    if ainda_e(pasta, n, enviada) {
        apagar_volta(pasta, n);
    }
}

/// O mesmo para uma recusada: os extras dela saem também (não têm a que se prender).
fn volta_recusada(pasta: &Path, n: u16, enviada: &[u8]) {
    let _disco = trancar_disco();
    if ainda_e(pasta, n, enviada) {
        apagar_volta(pasta, n);
        extras::apagar(pasta, n);
    }
}

/// Com o disco trancado: a volta `n` na fila ainda é a que se leu.
fn ainda_e(pasta: &Path, n: u16, lida: &[u8]) -> bool {
    !desfeita(pasta, n) && fs::read(pasta.join(format!("volta-{n}.json"))).is_ok_and(|b| b == lida)
}

fn apagar_curvas(pasta: &Path, n: u16) {
    let _ = fs::remove_file(pasta.join(format!("curvas-{n}.json")));
}

/// As medidas tardias da volta `n` para enviar: o ficheiro tal como está e as medidas (sem
/// nenhuma, está estragado). `None`: ainda não é a vez delas (a volta está por enviar, ou um
/// flashback apagou a que está na cloud).
fn ler_curvas(pasta: &Path, n: u16) -> Option<(Vec<u8>, Vec<MetricaCurva>)> {
    let _disco = trancar_disco();
    if desfeita(pasta, n) || pasta.join(format!("volta-{n}.json")).is_file() {
        return None;
    }
    let lido = fs::read(pasta.join(format!("curvas-{n}.json"))).unwrap_or_default();
    let curvas = serde_json::from_slice::<Value>(&lido)
        .map(|v| curvas_de_json(&v))
        .unwrap_or_default();
    Some((lido, curvas))
}

/// Tira da fila as medidas tardias que acabaram de seguir, se ainda forem as mesmas: um
/// flashback pode ter posto outra volta no lugar durante o envio.
fn curvas_seguiram(pasta: &Path, n: u16, enviadas: &[u8]) {
    let _disco = trancar_disco();
    if !desfeita(pasta, n)
        && fs::read(pasta.join(format!("curvas-{n}.json"))).is_ok_and(|b| b == enviadas)
    {
        apagar_curvas(pasta, n);
    }
}

pub(crate) fn desfeita(pasta: &Path, n: u16) -> bool {
    pasta.join(format!("{DESFEITA}{n}")).is_file()
}

/// Voltas por tirar da cloud (ver [`desfazer_volta`]).
pub(crate) fn desfeitas(pasta: &Path) -> Vec<u16> {
    let Ok(rd) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    rd.filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_prefix(DESFEITA)?.parse().ok())
        .collect()
}

/// Uma volta lida do disco para enviar.
enum Lida {
    /// Já não está cá, ou um flashback apagou-a entretanto: não há nada a fazer agora.
    Saiu,
    Estragada,
    Pronta {
        meta: Box<MetaVolta>,
        zst: Vec<u8>,
        /// O `.json` tal como estava (para saber se mudou durante o envio).
        json: Vec<u8>,
    },
}

fn ler_volta(pasta: &Path, n: u16) -> Lida {
    let _disco = trancar_disco();
    let (jf, zf) = (
        pasta.join(format!("volta-{n}.json")),
        pasta.join(format!("volta-{n}.zst")),
    );
    if desfeita(pasta, n) || !jf.exists() {
        return Lida::Saiu;
    }
    let json = fs::read(jf).unwrap_or_default();
    let meta = serde_json::from_slice::<Value>(&json)
        .ok()
        .as_ref()
        .and_then(MetaVolta::de_json)
        .filter(|m| m.numero == n);
    let zst = fs::metadata(&zf)
        .ok()
        .filter(|m| m.len() > 0 && m.len() <= MAX_VOLTA)
        .and_then(|_| fs::read(&zf).ok());
    match (meta, zst) {
        (Some(meta), Some(zst)) => Lida::Pronta {
            meta: Box::new(meta),
            zst,
            json,
        },
        _ => {
            apagar_volta(pasta, n);
            extras::apagar(pasta, n);
            Lida::Estragada
        }
    }
}

/// Um DELETE que não encontra nada conta como feito (a volta podia não ter chegado lá).
fn classificar_apagar(r: Result<(u16, String), String>) -> Passo {
    match r {
        Ok((400 | 404, c))
            if c.contains("\"404\"") || c.to_ascii_lowercase().contains("not found") =>
        {
            Passo::Feito
        }
        outra => classificar_storage(outra),
    }
}

/// Envia até `max` voltas da fila com a sessão do piloto (`access_token`).
pub fn enviar_fila(
    fila: &Path,
    cfg: &Config,
    t: &dyn Transport,
    access_token: &str,
    max: usize,
) -> ResumoVoltas {
    let mut r = ResumoVoltas::default();
    let Some(piloto) = piloto_do_token(access_token) else {
        r.sessao_expirada = true;
        return r;
    };
    let rest = |tabela: &str| format!("{}/rest/v1/{tabela}", cfg.url());
    let mut sem_resumos = false;
    for pasta in sessoes(fila) {
        if r.enviadas + r.recusadas >= max {
            break;
        }
        // 1. A sessão na cloud (uma vez; o id fica guardado).
        let doc_path = pasta.join("sessao.json");
        let disco = trancar_disco();
        let doc: Option<Value> = fs::read(&doc_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        // Sessão estragada, ou de outra conta (nunca vai para a conta de outro piloto).
        let valida = doc.as_ref().is_some_and(|d| {
            d.get("piloto").and_then(Value::as_str) == Some(piloto.as_str())
                && d.get("sessao")
                    .and_then(NovaSessao::de_json)
                    .is_some_and(|s| s.valida())
        });
        let Some(mut doc) = doc.filter(|_| valida) else {
            // Só com extras à espera não conta: não gasta a vez das voltas desta conta.
            r.recusadas += usize::from(!voltas(&pasta).is_empty());
            let _ = fs::remove_dir_all(&pasta);
            continue;
        };
        drop(disco);
        let remota = doc
            .get("remota")
            .and_then(Value::as_str)
            .filter(|s| uuid_ok(s))
            .map(str::to_string);
        let sessao_id = match remota {
            Some(id) => id,
            None => {
                let corpo = doc["sessao"].to_string();
                let (passo, resposta) = classificar(
                    t.enviar(&Pedido {
                        metodo: "POST",
                        url: &rest("sessions"),
                        bearer: Some(access_token),
                        apikey: cfg.anon_key(),
                        tipo: "application/json",
                        cabecalhos: &[("Prefer", "return=representation")],
                        corpo: corpo.as_bytes(),
                    }),
                    false,
                );
                match passo {
                    Passo::Feito => {
                        let id = serde_json::from_str::<Value>(&resposta)
                            .ok()
                            .and_then(|v| v.get(0)?.get("id")?.as_str().map(str::to_string))
                            .filter(|s| uuid_ok(s));
                        let Some(id) = id else {
                            r.adiado = Some("resposta inválida ao criar a sessão".into());
                            r.parou = true;
                            return r;
                        };
                        doc["remota"] = Value::String(id.clone());
                        if escrever(&doc_path, doc.to_string().as_bytes()).is_err() {
                            r.adiado = Some("não foi possível guardar o id da sessão".into());
                            r.parou = true;
                            return r;
                        }
                        id
                    }
                    Passo::Recusado => {
                        let _ = fs::remove_dir_all(&pasta);
                        r.recusadas += 1;
                        continue;
                    }
                    Passo::Expirada => {
                        r.sessao_expirada = true;
                        return r;
                    }
                    Passo::Parar(m) => {
                        r.adiado = Some(m);
                        r.parou = true;
                        return r;
                    }
                }
            }
        };

        // 2. As voltas que um flashback apagou depois de seguirem: saem da cloud (a linha, com
        //    as medidas, e o ficheiro) antes de ir a que as substitui.
        for n in desfeitas(&pasta) {
            let apagar = |url: &str| {
                classificar_apagar(t.enviar(&Pedido {
                    metodo: "DELETE",
                    url,
                    bearer: Some(access_token),
                    apikey: cfg.anon_key(),
                    tipo: "application/json",
                    cabecalhos: &[],
                    corpo: b"",
                }))
            };
            let mut passo = apagar(&format!(
                "{}?session_id=eq.{sessao_id}&numero=eq.{n}",
                rest("laps")
            ));
            if matches!(passo, Passo::Feito) {
                passo = apagar(&format!(
                    "{}/storage/v1/object/laps/{piloto}/{sessao_id}/{n}.zst",
                    cfg.url()
                ));
            }
            match passo {
                Passo::Feito => {}
                // Fica a que lá está: a que a substituía também não entraria.
                Passo::Recusado => {
                    let _disco = trancar_disco();
                    apagar_volta(&pasta, n);
                    apagar_curvas(&pasta, n);
                    extras::apagar(&pasta, n);
                    extras::afinal_fica(&pasta, n);
                    r.recusadas += 1;
                }
                Passo::Expirada => {
                    r.sessao_expirada = true;
                    return r;
                }
                Passo::Parar(m) => {
                    r.adiado = Some(m);
                    r.parou = true;
                    return r;
                }
            }
            let _ = fs::remove_file(pasta.join(format!("{DESFEITA}{n}")));
        }

        // 3. As voltas: ficheiro no Storage, depois a linha na tabela.
        for n in voltas(&pasta) {
            if r.enviadas + r.recusadas >= max {
                return r;
            }
            let (meta, zst, lida) = match ler_volta(&pasta, n) {
                Lida::Pronta { meta, zst, json } => (meta, zst, json),
                Lida::Saiu => continue,
                Lida::Estragada => {
                    r.recusadas += 1;
                    continue;
                }
            };
            let caminho = format!("{piloto}/{sessao_id}/{n}.zst");
            let passo = classificar_storage(t.enviar(&Pedido {
                metodo: "POST",
                url: &format!("{}/storage/v1/object/laps/{caminho}", cfg.url()),
                bearer: Some(access_token),
                apikey: cfg.anon_key(),
                tipo: "application/zstd",
                cabecalhos: &[("x-upsert", "false")],
                corpo: &zst,
            }));
            let passo = match passo {
                Passo::Feito => {
                    let mut linha = meta.json();
                    linha["session_id"] = Value::String(sessao_id.clone());
                    linha["ficheiro_storage"] = Value::String(format!("laps/{caminho}"));
                    let inserir = |linha: &Value| {
                        t.enviar(&Pedido {
                            metodo: "POST",
                            url: &format!("{}?select=id", rest("laps")),
                            bearer: Some(access_token),
                            apikey: cfg.anon_key(),
                            tipo: "application/json",
                            cabecalhos: &[("Prefer", "return=representation")],
                            corpo: linha.to_string().as_bytes(),
                        })
                    };
                    let mut resp = inserir(&linha);
                    // Base de dados ainda sem uma coluna nova (PGRST204): a volta vai sem essa
                    // coluna (a que a mensagem nomeia, se for um extra; senão sem os extras
                    // todos), em vez de ser recusada e sair da fila. Os outros extras ficam.
                    let mut tentativa = linha.clone();
                    for _ in 0..=EXTRAS_DA_VOLTA.len() {
                        let Ok((400, corpo)) = &resp else { break };
                        if !corpo.contains("PGRST204") {
                            break;
                        }
                        let antes = tentativa.clone();
                        if let Some(o) = tentativa.as_object_mut() {
                            match coluna_em_falta(corpo).filter(|c| o.contains_key(*c)) {
                                Some(c) => {
                                    o.remove(c);
                                }
                                None => {
                                    for extra in EXTRAS_DA_VOLTA {
                                        o.remove(*extra);
                                    }
                                }
                            }
                        }
                        if tentativa == antes {
                            break;
                        }
                        resp = inserir(&tentativa);
                    }
                    let (passo, resposta) = classificar(resp, true);
                    // Medidas por curva (um extra): precisam do id da volta. Se a volta já
                    // estava na cloud (409, numa nova tentativa), o id vem de id_da_volta.
                    // Erro passageiro: a volta fica na fila para tentar outra vez (a seguir
                    // dá 409 e as medidas vão com ignorar duplicados). Recusa definitiva das
                    // medidas: contam como falhadas e a volta segue.
                    if matches!(passo, Passo::Feito) && !meta.curvas.is_empty() {
                        let direto = serde_json::from_str::<Value>(&resposta)
                            .ok()
                            .and_then(|v| v.get(0)?.get("id")?.as_str().map(str::to_string))
                            .filter(|s| uuid_ok(s));
                        match enviar_curvas(
                            cfg,
                            t,
                            access_token,
                            (&sessao_id, n),
                            direto,
                            &meta.curvas,
                        ) {
                            Passo::Feito => {}
                            Passo::Recusado => r.curvas_falhadas += 1,
                            // Sessão expirada ou passageiro: a volta fica na fila.
                            Passo::Expirada => {
                                r.sessao_expirada = true;
                                return r;
                            }
                            Passo::Parar(m) => {
                                r.adiado = Some(m);
                                r.parou = true;
                                return r;
                            }
                        }
                    }
                    passo
                }
                outro => outro,
            };
            match passo {
                Passo::Feito => {
                    volta_seguiu(&pasta, n, &lida);
                    r.enviadas += 1;
                }
                Passo::Recusado => {
                    volta_recusada(&pasta, n, &lida);
                    r.recusadas += 1;
                }
                Passo::Expirada => {
                    r.sessao_expirada = true;
                    return r;
                }
                Passo::Parar(m) => {
                    r.adiado = Some(m);
                    r.parou = true;
                    return r;
                }
            }
        }
        // 4. Medidas por curva que só se fizeram depois de a volta sair (as voltas antes da
        //    primeira referência). São um extra: nem uma recusa nem uma falha passageira
        //    atrasam as voltas das outras sessões ou o resumo desta.
        for n in voltas_com_curvas(&pasta) {
            if r.enviadas + r.recusadas + r.curvas_tarde >= max {
                return r;
            }
            let Some((lido, curvas)) = ler_curvas(&pasta, n) else {
                continue;
            };
            let passo = if curvas.is_empty() {
                Passo::Recusado
            } else {
                enviar_curvas(cfg, t, access_token, (&sessao_id, n), None, &curvas)
            };
            match passo {
                Passo::Feito => r.curvas_tarde += 1,
                Passo::Recusado => r.curvas_falhadas += 1,
                Passo::Expirada => {
                    r.sessao_expirada = true;
                    return r;
                }
                Passo::Parar(m) => {
                    r.adiado = Some(m);
                    break;
                }
            }
            curvas_seguiram(&pasta, n, &lido);
        }

        // 5. Sem voltas por enviar. Sessão acabada (ou parada há muito): o resumo para a
        //    licença, se houver; o servidor só aceita um por sessão, por isso só nessa altura.
        if !voltas(&pasta).is_empty() || !desfeitas(&pasta).is_empty() {
            continue;
        }
        let resumo = pasta.join("resumo.json");
        let tem = |marca: &str| pasta.join(marca).is_file();
        if resumo.exists() && (tem(FECHADA) || tem(PARADA)) {
            if sem_resumos {
                continue;
            }
            let corpo = fs::read(&resumo)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            if let Some(corpo) = corpo {
                let pedido = json!({ "session_id": sessao_id, "resumo": corpo });
                let resposta = t.enviar(&Pedido {
                    metodo: "POST",
                    url: &format!("{}/functions/v1/resumo-sessao", cfg.url()),
                    bearer: Some(access_token),
                    apikey: cfg.anon_key(),
                    tipo: "application/json",
                    cabecalhos: &[],
                    corpo: pedido.to_string().as_bytes(),
                });
                match resposta {
                    Ok((200..=299, _)) => {
                        r.resumos += 1;
                        let _disco = trancar_disco();
                        let _ = escrever(&pasta.join(RESUMO_ENVIADO), b"");
                    }
                    Ok((401, _)) => {
                        r.sessao_expirada = true;
                        return r;
                    }
                    // Recusa definitiva: resumo inválido, sessão antiga, não bate com as voltas,
                    // ou a sessão não existe (só quando é a função que o diz: um 404 sem isso é a
                    // função por publicar, e aí espera-se).
                    Ok((400 | 410 | 422, _)) => r.resumos_recusados += 1,
                    Ok((404, c)) if c.contains("sessão desconhecida") => r.resumos_recusados += 1,
                    // Limite do dia (429), função em falta, servidor em baixo, sem rede: fica
                    // na fila e passa à sessão seguinte (as voltas das outras não esperam).
                    Ok((code, _)) => {
                        r.adiado = Some(format!("o resumo da sessão teve resposta {code}"));
                        // O limite é da conta: os das outras sessões também não entravam.
                        sem_resumos |= code == 429;
                        continue;
                    }
                    Err(e) => {
                        r.adiado = Some(e);
                        continue;
                    }
                }
            } else {
                // Estragado no PC: não há o que enviar.
                r.resumos_recusados += 1;
            }
            let _ = fs::remove_file(&resumo);
        }
        // O resumo da equipa virtual, depois do da licença (é um extra: nunca o atrasa). Vai
        // logo que o jogo pára, mesmo com a sessão por acabar: o servidor fica com o mais
        // recente. Recusa definitiva ou 404 (tabela ainda por criar em produção): deita-o
        // fora, a fila não fica presa à espera dele.
        let equipa = pasta.join("equipa.json");
        if equipa.exists() {
            let lido = fs::read(&equipa).unwrap_or_default();
            let corpo = serde_json::from_slice::<Value>(&lido).ok();
            let resposta = corpo.map(|c| {
                let pedido = json!({ "session_id": sessao_id, "resumo": c });
                t.enviar(&Pedido {
                    metodo: "POST",
                    url: &format!("{}/rest/v1/sessao_equipa?on_conflict=session_id", cfg.url()),
                    bearer: Some(access_token),
                    apikey: cfg.anon_key(),
                    tipo: "application/json",
                    cabecalhos: &[("Prefer", "resolution=merge-duplicates,return=minimal")],
                    corpo: pedido.to_string().as_bytes(),
                })
            });
            match resposta {
                // Enviado, estragado no PC, ou recusado de vez: sai.
                None | Some(Ok((200..=299 | 400 | 402..=407 | 409..=428 | 430..=499, _))) => {
                    if matches!(resposta, Some(Ok((200..=299, _)))) {
                        r.equipas += 1;
                    }
                    // Só se não chegou outro mais novo durante o envio.
                    let _disco = trancar_disco();
                    if fs::read(&equipa).is_ok_and(|b| b == lido) {
                        let _ = fs::remove_file(&equipa);
                    }
                }
                Some(Ok((401, _))) => {
                    r.sessao_expirada = true;
                    return r;
                }
                // 408/429, servidor em baixo, sem rede: tenta depois (o resumo da licença já foi).
                Some(Ok((code, _))) => {
                    r.adiado = Some(format!("a equipa da sessão teve resposta {code}"));
                    continue;
                }
                Some(Err(e)) => {
                    r.adiado = Some(e);
                    continue;
                }
            }
        }
        // 6. Acabou de vez e não há mais nada por enviar: sai da fila. (Primeiro a marca: o que é
        //    da sessão escreve-se antes de a fechar.)
        acabar_pasta(&pasta);
    }
    r
}

/// Tira da fila a pasta de uma sessão acabada, se já não há mesmo nada dela por enviar.
pub(crate) fn acabar_pasta(pasta: &Path) {
    let _disco = trancar_disco();
    let tem = |nome: &str| pasta.join(nome).is_file();
    if tem(FECHADA)
        && voltas(pasta).is_empty()
        && voltas_com_curvas(pasta).is_empty()
        && desfeitas(pasta).is_empty()
        && !tem("resumo.json")
        && !tem("equipa.json")
        && !extras::ha(pasta)
    {
        let _ = fs::remove_dir_all(pasta);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    pub(crate) const UID: &str = "00000000-0000-0000-0000-0000000000c1";
    pub(crate) const SID: &str = "11111111-2222-3333-4444-555555555555";
    const LID: &str = "66666666-7777-8888-9999-aaaaaaaaaaaa";

    /// Um pedido visto: URL, tipo, cabeçalhos extra e tamanho do corpo.
    type Visto = (String, String, Vec<(String, String)>, usize);

    /// Responde por URL (sessions, storage, laps) e guarda os pedidos.
    struct Falso {
        sessions: RefCell<Vec<Result<(u16, String), String>>>,
        storage: RefCell<Vec<Result<(u16, String), String>>>,
        laps: RefCell<Vec<Result<(u16, String), String>>>,
        curvas: RefCell<Vec<Result<(u16, String), String>>>,
        rpc: RefCell<Vec<Result<(u16, String), String>>>,
        funcoes: RefCell<Vec<Result<(u16, String), String>>>,
        equipa: RefCell<Vec<Result<(u16, String), String>>>,
        pedidos: RefCell<Vec<Visto>>,
        /// Corpos dos pedidos à tabela `laps`.
        corpos_laps: RefCell<Vec<Value>>,
    }
    impl Falso {
        fn new() -> Self {
            Self {
                sessions: RefCell::new(vec![]),
                storage: RefCell::new(vec![]),
                laps: RefCell::new(vec![]),
                curvas: RefCell::new(vec![]),
                rpc: RefCell::new(vec![]),
                funcoes: RefCell::new(vec![]),
                equipa: RefCell::new(vec![]),
                pedidos: RefCell::new(vec![]),
                corpos_laps: RefCell::new(vec![]),
            }
        }
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            let cab = p
                .cabecalhos
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
            self.pedidos
                .borrow_mut()
                .push((p.url.into(), p.tipo.into(), cab, p.corpo.len()));
            if p.url.contains("/rest/v1/laps") {
                self.corpos_laps
                    .borrow_mut()
                    .push(serde_json::from_slice(p.corpo).unwrap_or(Value::Null));
            }
            if p.url.contains("/functions/v1/") {
                self.corpos_laps
                    .borrow_mut()
                    .push(serde_json::from_slice(p.corpo).unwrap_or(Value::Null));
            }
            let (fila, ok) = if p.url.contains("/functions/v1/resumo-sessao") {
                (&self.funcoes, (201, r#"{"ok":true}"#.into()))
            } else if p.url.contains("/rest/v1/sessions") {
                (&self.sessions, (201, format!(r#"[{{"id":"{SID}"}}]"#)))
            } else if p.url.contains("/storage/v1/") {
                (&self.storage, (200, "{}".into()))
            } else if p.url.contains("/rest/v1/rpc/id_da_volta") {
                (&self.rpc, (200, format!(r#""{LID}""#)))
            } else if p.url.contains("/rest/v1/sessao_equipa") {
                (&self.equipa, (201, String::new()))
            } else if p.url.contains("/rest/v1/corner_metrics") {
                (&self.curvas, (201, String::new()))
            } else {
                (&self.laps, (201, format!(r#"[{{"id":"{LID}"}}]"#)))
            };
            let mut f = fila.borrow_mut();
            if f.is_empty() { Ok(ok) } else { f.remove(0) }
        }
    }

    pub(crate) fn token() -> String {
        // Cabeçalho e assinatura de mentira; só o "sub" importa aqui.
        let payload = format!(r#"{{"sub":"{UID}","role":"authenticated"}}"#);
        let b64: String = {
            const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            let b = payload.as_bytes();
            let mut s = String::new();
            for c in b.chunks(3) {
                let n = (u32::from(c[0]) << 16)
                    | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
                    | u32::from(*c.get(2).unwrap_or(&0));
                for i in 0..=c.len() {
                    s.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
                }
            }
            s
        };
        format!("eyJhbGciOiJIUzI1NiJ9.{b64}.assinatura")
    }

    pub(crate) fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "chave").unwrap()
    }

    pub(crate) fn sessao() -> NovaSessao {
        NovaSessao {
            jogo: "f1-25".into(),
            ano_regras: 2026,
            pista: "Portimão".into(),
            carro: "F1 2026".into(),
            tipo_sessao: "treino".into(),
            condicoes: json!({"tempo": "seco"}),
        }
    }

    pub(crate) fn meta(n: u16) -> MetaVolta {
        MetaVolta {
            numero: n,
            tempo_ms: Some(80_000 + u32::from(n)),
            s1_ms: None,
            s2_ms: None,
            s3_ms: None,
            valida: true,
            microsetores_ms: None,
            curvas: Vec::new(),
            mapa: None,
            setup: None,
            combustivel_kg: None,
            desgaste_pct: None,
            composto: None,
            anulada_m: None,
        }
    }

    #[test]
    fn setup_vai_com_a_volta_e_o_estranho_fica_de_fora() {
        assert!(setup_ok(
            &json!({"asa_frente": 30, "pneus_psi": {"te": 22.5}, "ok": true})
        ));
        for mau in [
            json!({"nota": "texto"}),
            json!({"A": 1}),
            json!({"a": {"b": {"c": 1}}}),
            json!([1, 2]),
            json!({"a": null}),
        ] {
            assert!(!setup_ok(&mau), "{mau}");
        }
        let d = fila("setup");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.setup = Some(json!({"asa_frente": 30, "reparticao_travoes": 56}));
        guardar_volta(&p, &m, b"a").unwrap();
        let mut m2 = meta(2);
        m2.setup = Some(json!({"nota": "x"}));
        guardar_volta(&p, &m2, b"b").unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        enviar_fila(&d, &cfg(), &t, &token(), 10);
        let corpos = t.corpos_laps.borrow();
        let voltas: Vec<&Value> = corpos
            .iter()
            .filter(|c| c.get("numero").is_some())
            .collect();
        assert_eq!(voltas[0]["setup"]["asa_frente"], 30);
        assert!(voltas[1].get("setup").is_none(), "setup estranho não vai");
    }

    #[test]
    fn consumo_vai_com_a_volta_e_o_estranho_fica_de_fora() {
        let d = fila("consumo");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.combustivel_kg = Some(1.5);
        m.desgaste_pct = Some(2.25);
        guardar_volta(&p, &m, b"a").unwrap();
        let mut m2 = meta(2);
        m2.combustivel_kg = Some(f32::NAN);
        m2.desgaste_pct = Some(30.0);
        guardar_volta(&p, &m2, b"b").unwrap();
        let mut m3 = meta(3);
        m3.combustivel_kg = Some(-0.1);
        m3.desgaste_pct = Some(f32::INFINITY);
        guardar_volta(&p, &m3, b"c").unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        enviar_fila(&d, &cfg(), &t, &token(), 10);
        let corpos = t.corpos_laps.borrow();
        let voltas: Vec<&Value> = corpos
            .iter()
            .filter(|c| c.get("numero").is_some())
            .collect();
        assert_eq!(voltas.len(), 3, "o consumo estranho não estraga a volta");
        assert_eq!(voltas[0]["combustivel_kg"], 1.5);
        assert_eq!(voltas[0]["desgaste_pct"], 2.25);
        for v in &voltas[1..] {
            assert!(
                v.get("combustivel_kg").is_none() && v.get("desgaste_pct").is_none(),
                "{v}"
            );
        }
    }

    fn fila(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lapsmate-voltas-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn token_da_o_piloto() {
        assert_eq!(piloto_do_token(&token()).as_deref(), Some(UID));
        assert_eq!(piloto_do_token("a.b.c"), None);
        assert_eq!(piloto_do_token("sem pontos"), None);
    }

    #[test]
    fn envia_sessao_e_voltas_e_esvazia_a_fila() {
        let d = fila("tudo");
        let p = guardar_sessao(&d, "20261220-1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"zst1").unwrap();
        guardar_volta(&p, &meta(2), b"zst22").unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(
            r,
            ResumoVoltas {
                enviadas: 2,
                ..Default::default()
            }
        );
        let ped = t.pedidos.borrow();
        assert!(ped[0].0.ends_with("/rest/v1/sessions"));
        assert!(
            ped[0]
                .2
                .contains(&("Prefer".into(), "return=representation".into()))
        );
        assert_eq!(
            ped[1].0,
            format!("https://abc.supabase.co/storage/v1/object/laps/{UID}/{SID}/1.zst")
        );
        assert_eq!(ped[1].1, "application/zstd");
        assert_eq!(ped[1].3, 4);
        assert!(ped[2].0.ends_with("/rest/v1/laps?select=id"));
        assert!(!p.exists(), "a sessão saiu da fila");
    }

    fn resumo() -> ResumoSessao {
        ResumoSessao {
            km: 54.37,
            contactos: 1,
            incidentes: 1,
            adversarios: 19,
            terminou: true,
            ..Default::default()
        }
    }

    #[test]
    fn resumo_vai_depois_das_voltas_e_uma_vez() {
        let d = fila("resumo");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        // Sessão ainda a decorrer: as voltas vão, o resumo espera.
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.resumos), (1, 0));
        assert!(p.join("resumo.json").is_file());
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.resumos, 1);
        let ped = t.pedidos.borrow();
        assert_eq!(ped.len(), 1, "só o resumo: a sessão já tinha id");
        assert_eq!(
            ped[0].0,
            "https://abc.supabase.co/functions/v1/resumo-sessao"
        );
        let corpo = &t.corpos_laps.borrow()[0];
        assert_eq!(corpo["session_id"], SID);
        assert_eq!(corpo["resumo"]["km"], 54.4);
        assert_eq!(corpo["resumo"]["contactos"], 1);
        assert_eq!(corpo["resumo"]["adversarios"], 19);
        assert_eq!(corpo["resumo"]["terminou"], true);
        assert!(!p.exists(), "a sessão saiu da fila");
    }

    fn linha(id: &str) -> LinhaEquipa {
        LinhaEquipa {
            id: id.into(),
            observacoes: 12,
            ditas: 10,
            ultima: vec!["spot.clear".into()],
            importante: vec!["spot.left".into()],
        }
    }

    #[test]
    fn equipa_vai_com_a_sessao_acabada() {
        let d = fila("equipa");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_equipa(&p, &[linha("spotter"), linha("diretor")]).unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.equipas), (1, 1));
        let ped = t.pedidos.borrow();
        let e = ped
            .iter()
            .find(|v| v.0.contains("/rest/v1/sessao_equipa"))
            .expect("pedido da equipa");
        assert!(e.0.ends_with("?on_conflict=session_id"));
        assert!(
            e.2.iter()
                .any(|(k, v)| k == "Prefer" && v.contains("merge-duplicates"))
        );
        assert!(!p.exists(), "a sessão saiu da fila");
    }

    #[test]
    fn equipa_nunca_atrasa_o_resumo_nem_prende_a_fila() {
        let d = fila("equipa-respostas");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        guardar_equipa(&p, &[linha("spotter")]).unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        // 429 e 503: o resumo da licença vai na mesma; a equipa fica para depois.
        t.equipa.borrow_mut().push(Ok((429, String::new())));
        t.equipa.borrow_mut().push(Ok((503, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.resumos, r.equipas), (1, 0));
        assert!(r.adiado.is_some());
        assert!(!p.join("resumo.json").exists(), "o resumo já foi");
        assert!(p.join("equipa.json").exists(), "a equipa espera");
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(
            (r.resumos, r.equipas),
            (0, 0),
            "o resumo não vai duas vezes"
        );
        assert!(p.join("equipa.json").exists());
        // 404 (tabela ainda por criar em produção): deita-a fora e a sessão sai da fila.
        t.equipa.borrow_mut().push(Ok((404, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.equipas, 0);
        assert!(!p.exists(), "a sessão saiu da fila");
        let resumos = t
            .pedidos
            .borrow()
            .iter()
            .filter(|v| v.0.contains("resumo-sessao"))
            .count();
        assert_eq!(resumos, 1);
    }

    #[test]
    fn equipa_estranha_nao_se_guarda() {
        let d = fila("equipa-estranha");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        assert!(guardar_equipa(&p, &[]).is_err());
        assert!(guardar_equipa(&p, &[linha("spotter"), linha("spotter")]).is_err());
        assert!(guardar_equipa(&p, &[linha("colegas")]).is_err());
        let mut l = linha("spotter");
        l.ditas = 99;
        assert!(
            guardar_equipa(&p, &[l]).is_err(),
            "mais ditas do que observações"
        );
        let mut l = linha("spotter");
        l.ultima = vec!["../x".into()];
        assert!(guardar_equipa(&p, &[l]).is_err());
        assert!(!p.join("equipa.json").exists());
    }

    #[test]
    fn resumo_adiado_fica_recusado_sai() {
        let d = fila("resumo-respostas");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        fechar_sessao(&p).unwrap();
        // Outra sessão, depois desta, com uma volta por enviar.
        let p2 = guardar_sessao(&d, "s2", UID, &sessao()).unwrap();
        guardar_volta(&p2, &meta(1), b"b").unwrap();
        let t = Falso::new();
        t.funcoes.borrow_mut().push(Ok((429, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert!(r.adiado.as_deref().unwrap().contains("429"));
        assert!(
            p.join("resumo.json").is_file(),
            "limite do dia: tenta depois"
        );
        assert_eq!(r.enviadas, 2, "as voltas da sessão seguinte não esperam");
        for code in [404, 503] {
            let t = Falso::new();
            t.funcoes.borrow_mut().push(Ok((code, "Not Found".into())));
            enviar_fila(&d, &cfg(), &t, &token(), 10);
            assert!(p.join("resumo.json").is_file(), "{code}: fica");
        }
        let t = Falso::new();
        t.funcoes.borrow_mut().push(Ok((
            404,
            r#"{"ok":false,"erro":"sessão desconhecida"}"#.into(),
        )));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.resumos_recusados, 1);
        assert!(!p.exists(), "a função disse que a sessão não existe: sai");
        let p = guardar_sessao(&d, "s3", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        t.funcoes.borrow_mut().push(Ok((401, String::new())));
        assert!(enviar_fila(&d, &cfg(), &t, &token(), 10).sessao_expirada);
        assert!(p.exists());
        let t = Falso::new();
        t.funcoes.borrow_mut().push(Ok((422, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.resumos_recusados, 1);
        assert!(!p.exists(), "recusa definitiva: sai");
    }

    #[test]
    fn resumo_estragado_ou_com_voltas_por_enviar() {
        let d = fila("resumo-estragado");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        fechar_sessao(&p).unwrap();
        // A volta falha (servidor em baixo): o resumo não sai antes dela.
        let t = Falso::new();
        t.storage.borrow_mut().push(Ok((503, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.resumos, 0);
        assert!(
            !t.pedidos
                .borrow()
                .iter()
                .any(|v| v.0.contains("/functions/")),
            "o resumo nunca vai antes das voltas"
        );
        fs::write(p.join("resumo.json"), b"{estragado").unwrap();
        let r = enviar_fila(&d, &cfg(), &Falso::new(), &token(), 10);
        assert_eq!((r.enviadas, r.resumos_recusados), (1, 1));
        assert!(!p.exists());
    }

    #[test]
    fn resumo_fica_nos_limites_do_servidor() {
        let r = ResumoSessao {
            km: 9_999.0,
            contactos: 9_000,
            adversarios: 200,
            ..Default::default()
        }
        .ajustado()
        .unwrap();
        assert_eq!((r.km, r.contactos, r.adversarios), (2_000.0, 500, 40));
        assert!(
            ResumoSessao {
                km: f32::NAN,
                ..Default::default()
            }
            .ajustado()
            .is_none()
        );
        let d = fila("resumo-sem-pasta");
        assert!(guardar_resumo(&d.join("nao-existe"), &resumo()).is_err());
    }

    #[test]
    fn repetir_nao_duplica() {
        let d = fila("repetir");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_volta(&p, &meta(2), b"b").unwrap();
        fechar_sessao(&p).unwrap();
        // A volta 2 falha no Storage (servidor em baixo): pára, a sessão fica com o id.
        let t = Falso::new();
        t.storage
            .borrow_mut()
            .extend([Ok((200, String::new())), Ok((503, String::new()))]);
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.enviadas, 1);
        assert!(r.adiado.as_deref().unwrap().contains("503"));
        assert!(
            fs::read_to_string(p.join("sessao.json"))
                .unwrap()
                .contains(SID)
        );
        // Segunda vez: não cria outra sessão; o ficheiro já existe (o Storage responde 400
        // com "Duplicate") conta como feito.
        let t2 = Falso::new();
        t2.storage.borrow_mut().push(Ok((
            400,
            r#"{"statusCode":"409","error":"Duplicate","message":"The resource already exists"}"#
                .into(),
        )));
        let r2 = enviar_fila(&d, &cfg(), &t2, &token(), 10);
        assert_eq!(r2.enviadas, 1);
        assert!(
            t2.pedidos
                .borrow()
                .iter()
                .all(|p| !p.0.ends_with("/sessions")),
            "criou a sessão outra vez"
        );
        assert!(!p.exists());
    }

    #[test]
    fn expirada_para_e_guarda_tudo() {
        let d = fila("expirada");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        let t = Falso::new();
        t.storage.borrow_mut().push(Ok((401, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert!(r.sessao_expirada);
        assert_eq!(voltas(&p), vec![1]);
        assert!(enviar_fila(&d, &cfg(), &Falso::new(), "token-estragado", 10).sessao_expirada);
    }

    #[test]
    fn recusas_deitam_fora_so_o_que_falhou() {
        let d = fila("recusa");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_volta(&p, &meta(2), b"b").unwrap();
        fechar_sessao(&p).unwrap();
        // Volta 1 recusada na tabela (ex.: tempo impossível); a 2 passa.
        let t = Falso::new();
        t.laps.borrow_mut().push(Ok((400, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.recusadas), (1, 1));
        assert!(!p.exists());
        // Sessão recusada: sai toda.
        let p2 = guardar_sessao(&d, "s2", UID, &sessao()).unwrap();
        guardar_volta(&p2, &meta(1), b"a").unwrap();
        let t2 = Falso::new();
        t2.sessions.borrow_mut().push(Ok((400, String::new())));
        assert_eq!(enviar_fila(&d, &cfg(), &t2, &token(), 10).recusadas, 1);
        assert!(!p2.exists());
    }

    #[test]
    fn no_maximo_algumas_de_cada_vez() {
        let d = fila("max");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        for n in 1..=5 {
            guardar_volta(&p, &meta(n), b"x").unwrap();
        }
        let r = enviar_fila(&d, &cfg(), &Falso::new(), &token(), 3);
        assert_eq!(r.enviadas, 3);
        assert_eq!(voltas(&p), vec![4, 5]);
    }

    #[test]
    fn validacao_antes_de_entrar_na_fila() {
        let d = fila("valida");
        let mut s = sessao();
        s.jogo = "outro".into();
        assert!(guardar_sessao(&d, "s1", UID, &s).is_err());
        assert!(guardar_sessao(&d, "../fora", UID, &sessao()).is_err());
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.tempo_ms = Some(0);
        assert!(guardar_volta(&p, &m, b"a").is_err());
        assert!(guardar_volta(&p, &meta(501), b"a").is_err());
        assert!(guardar_volta(&p, &meta(1), b"").is_err());
        // Volta estragada no PC (json mexido): sai sem ir à rede.
        guardar_volta(&p, &meta(2), b"a").unwrap();
        fs::write(p.join("volta-2.json"), "{").unwrap();
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.recusadas, 1);
        assert!(t.pedidos.borrow().iter().all(|p| !p.0.contains("storage")));
    }

    #[test]
    fn sessao_a_decorrer_nunca_perde_a_pasta() {
        let d = fila("aberta");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        assert_eq!(
            enviar_fila(&d, &cfg(), &Falso::new(), &token(), 10).enviadas,
            1
        );
        assert!(p.exists(), "a pasta de uma sessão aberta ficou");
        guardar_volta(&p, &meta(2), b"b").unwrap();
        fechar_sessao(&p).unwrap();
        assert_eq!(
            enviar_fila(&d, &cfg(), &Falso::new(), &token(), 10).enviadas,
            1
        );
        assert!(!p.exists());
        assert!(
            guardar_volta(&p, &meta(3), b"c").is_err(),
            "pasta apagada: erro claro"
        );
    }

    #[test]
    fn storage_jwt_expirado_e_404_nao_deitam_nada_fora() {
        let d = fila("storage");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        let t = Falso::new();
        t.storage.borrow_mut().push(Ok((
            400,
            r#"{"statusCode":"403","error":"Unauthorized","message":"jwt expired"}"#.into(),
        )));
        assert!(enviar_fila(&d, &cfg(), &t, &token(), 10).sessao_expirada);
        assert_eq!(voltas(&p), vec![1]);
        let t2 = Falso::new();
        t2.storage
            .borrow_mut()
            .push(Ok((404, r#"{"error":"Bucket not found"}"#.into())));
        assert!(enviar_fila(&d, &cfg(), &t2, &token(), 10).adiado.is_some());
        assert_eq!(voltas(&p), vec![1], "404 nunca apaga voltas");
        // 404 numa tabela também não.
        let t3 = Falso::new();
        t3.laps.borrow_mut().push(Ok((404, String::new())));
        assert!(enviar_fila(&d, &cfg(), &t3, &token(), 10).adiado.is_some());
        assert_eq!(voltas(&p), vec![1]);
    }

    #[test]
    fn sessao_409_ou_de_outra_conta_sai_da_fila() {
        let d = fila("outra");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        let t = Falso::new();
        t.sessions.borrow_mut().push(Ok((409, String::new())));
        assert_eq!(
            enviar_fila(&d, &cfg(), &t, &token(), 10).recusadas,
            1,
            "409 ao criar a sessão"
        );
        assert!(!p.exists());
        // Sessão de outro piloto (outra conta ligada depois): nunca vai para esta conta.
        let p2 =
            guardar_sessao(&d, "s2", "00000000-0000-0000-0000-0000000000c9", &sessao()).unwrap();
        guardar_volta(&p2, &meta(1), b"a").unwrap();
        let t2 = Falso::new();
        assert_eq!(enviar_fila(&d, &cfg(), &t2, &token(), 10).recusadas, 1);
        assert!(t2.pedidos.borrow().is_empty(), "nada foi para a rede");
        assert!(!p2.exists());
    }

    #[test]
    fn a_fila_nao_passa_do_limite_de_espaco() {
        let d = fila("podar");
        for i in 0..3 {
            let p = guardar_sessao(&d, &format!("s{i}"), UID, &sessao()).unwrap();
            guardar_volta(&p, &meta(1), &vec![7u8; 1000]).unwrap();
        }
        assert_eq!(podar_fila(&d, 3_000), 1, "a mais antiga sai");
        assert!(!d.join("s0").exists() && d.join("s2").exists());
        assert_eq!(podar_fila(&d, 1_000_000), 0);
    }

    #[test]
    fn storage_limite_ou_falha_do_servidor_nao_deita_nada_fora() {
        for (code, corpo) in [
            (400, r#"{"statusCode":"404","error":"Bucket not found"}"#),
            (400, r#"{"statusCode":"429","error":"x"}"#),
            (400, r#"{"statusCode":"500","error":"Internal"}"#),
            (400, r#"{"statusCode":"400","message":"limite_envio"}"#),
            (500, "limite_envio"),
        ] {
            assert!(
                matches!(
                    classificar_storage(Ok((code, corpo.into()))),
                    Passo::Parar(_)
                ),
                "{code} {corpo}"
            );
        }
        assert!(matches!(
            classificar_storage(Ok((400, r#"{"statusCode":"403"}"#.into()))),
            Passo::Recusado
        ));
    }

    #[test]
    fn storage_recusa_de_rls_deita_fora_so_essa_volta() {
        let d = fila("rls");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_volta(&p, &meta(2), b"b").unwrap();
        let t = Falso::new();
        t.storage.borrow_mut().push(Ok((400, r#"{"statusCode":"403","error":"Unauthorized","message":"new row violates row-level security policy"}"#.into())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert!(!r.sessao_expirada, "RLS não é token expirado");
        assert_eq!((r.enviadas, r.recusadas), (1, 1));
    }

    #[test]
    fn medidas_por_curva_vao_com_o_id_da_volta_e_nunca_travam() {
        let d = fila("curvas");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.curvas = vec![MetricaCurva {
            curva: 1,
            travagem_m: 600.0,
            vmin_kmh: 92.5,
            aceleracao_m: 780.0,
            delta_ms: Some(-35),
        }];
        guardar_volta(&p, &m, b"a").unwrap();
        let mut m2 = meta(2);
        m2.curvas = m.curvas.clone();
        guardar_volta(&p, &m2, b"b").unwrap();
        // A volta lida do disco traz as curvas.
        let lida = MetaVolta::de_json(
            &serde_json::from_slice(&fs::read(p.join("volta-1.json")).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(lida.curvas, m.curvas);
        let t = Falso::new();
        // As curvas da volta 2 são recusadas de vez (400): a volta conta como enviada.
        t.curvas
            .borrow_mut()
            .extend([Ok((201, String::new())), Ok((400, String::new()))]);
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.curvas_falhadas), (2, 1));
        let ped = t.pedidos.borrow();
        let c: Vec<_> = ped
            .iter()
            .filter(|p| p.0.contains("/corner_metrics"))
            .collect();
        assert_eq!(c.len(), 2);
        // A linha da volta não leva as curvas (colunas da tabela laps).
        let laps: Vec<_> = ped
            .iter()
            .filter(|p| p.0.contains("/rest/v1/laps"))
            .collect();
        assert!(laps.iter().all(|p| {
            p.2.contains(&("Prefer".into(), "return=representation".into()))
        }));
        // Curva impossível: sai; a volta fica na fila (as medidas são um extra).
        let p2 = guardar_sessao(&d, "s2", UID, &sessao()).unwrap();
        let mut mau = meta(3);
        mau.curvas = vec![MetricaCurva {
            curva: 0,
            travagem_m: 1.0,
            vmin_kmh: 1.0,
            aceleracao_m: 1.0,
            delta_ms: None,
        }];
        guardar_volta(&p2, &mau, b"c").unwrap();
        let lida = MetaVolta::de_json(
            &serde_json::from_slice(&fs::read(p2.join("volta-3.json")).unwrap()).unwrap(),
        )
        .unwrap();
        assert!(lida.curvas.is_empty());
    }

    fn metrica() -> MetricaCurva {
        MetricaCurva {
            curva: 1,
            travagem_m: 600.0,
            vmin_kmh: 92.5,
            aceleracao_m: 780.0,
            delta_ms: Some(12),
        }
    }

    #[test]
    fn volta_ja_na_cloud_vai_buscar_o_id_e_envia_as_medidas() {
        let d = fila("curvas409");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.curvas = vec![metrica()];
        guardar_volta(&p, &m, b"a").unwrap();
        let t = Falso::new();
        t.laps
            .borrow_mut()
            .push(Ok((409, r#"{"code":"23505"}"#.into())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.curvas_falhadas), (1, 0));
        let ped = t.pedidos.borrow();
        assert!(ped.iter().any(|p| p.0.ends_with("/rpc/id_da_volta")));
        let c = ped
            .iter()
            .find(|p| p.0.contains("/corner_metrics"))
            .unwrap();
        assert!(c.0.ends_with("?on_conflict=lap_id,curva"));
        assert!(c.2.contains(&(
            "Prefer".into(),
            "resolution=ignore-duplicates,return=minimal".into()
        )));
    }

    #[test]
    fn erro_passageiro_nas_medidas_deixa_a_volta_na_fila() {
        let d = fila("curvas503");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.curvas = vec![metrica()];
        guardar_volta(&p, &m, b"a").unwrap();
        let t = Falso::new();
        t.curvas.borrow_mut().push(Ok((503, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.enviadas, 0);
        assert!(r.adiado.is_some());
        assert_eq!(voltas(&p), vec![1], "fica para tentar outra vez");
        let t2 = Falso::new();
        t2.curvas.borrow_mut().push(Ok((401, String::new())));
        assert!(enviar_fila(&d, &cfg(), &t2, &token(), 10).sessao_expirada);
        assert_eq!(voltas(&p), vec![1]);
    }

    #[test]
    fn microsetores_vao_na_linha_da_volta_e_os_maus_saem() {
        let d = fila("micro");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.tempo_ms = Some(90_000);
        m.microsetores_ms = Some(vec![30_000, 30_000, 30_000]);
        guardar_volta(&p, &m, b"a").unwrap();
        // Não somam o tempo oficial: saem, a volta fica.
        let mut m2 = meta(2);
        m2.microsetores_ms = Some(vec![1, 2, 3]);
        guardar_volta(&p, &m2, b"b").unwrap();
        // Sem tempo oficial não há microsetores.
        let mut m3 = meta(3);
        m3.tempo_ms = None;
        m3.microsetores_ms = Some(vec![0]);
        guardar_volta(&p, &m3, b"c").unwrap();
        let ler = |n: u16| {
            MetaVolta::de_json(
                &serde_json::from_slice(&fs::read(p.join(format!("volta-{n}.json"))).unwrap())
                    .unwrap(),
            )
            .unwrap()
        };
        assert_eq!(ler(1).microsetores_ms, m.microsetores_ms);
        assert_eq!(ler(2).microsetores_ms, None);
        assert_eq!(ler(3).microsetores_ms, None);
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(r.enviadas, 3);
        let corpos = t.corpos_laps.borrow();
        assert_eq!(corpos.len(), 3);
        let por_numero =
            |n: u64| corpos.iter().find(|c| c["numero"] == n).unwrap()["microsetores_ms"].clone();
        assert_eq!(por_numero(1), json!([30_000, 30_000, 30_000]));
        // Sem microsetores a chave nem vai (base de dados ainda sem a coluna aceita).
        for n in [2u64, 3] {
            let c = corpos.iter().find(|c| c["numero"] == n).unwrap();
            assert!(c.get("microsetores_ms").is_none());
        }
    }

    fn mapa() -> Mapa {
        Mapa {
            pontos: (0..20)
                .map(|i| {
                    let a = i as f32 / 20.0 * std::f32::consts::TAU;
                    (500.0 * a.cos(), 300.0 * a.sin())
                })
                .collect(),
            curvas: vec![(1, 500.04, 0.0), (2, -500.0, 0.0)],
        }
    }

    #[test]
    fn mapa_vai_na_linha_da_volta_e_um_mau_sai() {
        let d = fila("mapa");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.mapa = Some(mapa());
        guardar_volta(&p, &m, b"a").unwrap();
        let mut m2 = meta(2);
        let mut mau = mapa();
        mau.curvas.push((1, 0.0, 0.0)); // número repetido
        m2.mapa = Some(mau);
        guardar_volta(&p, &m2, b"b").unwrap();
        let t = Falso::new();
        assert_eq!(enviar_fila(&d, &cfg(), &t, &token(), 10).enviadas, 2);
        let corpos = t.corpos_laps.borrow();
        let c1 = corpos.iter().find(|c| c["numero"] == 1u64).unwrap();
        assert_eq!(c1["mapa"]["pts"].as_array().unwrap().len(), 20);
        // Ao décimo de metro.
        assert_eq!(c1["mapa"]["curvas"][0], json!([1, 500.0, 0.0]));
        let c2 = corpos.iter().find(|c| c["numero"] == 2u64).unwrap();
        assert!(c2.get("mapa").is_none());
    }

    #[test]
    fn base_de_dados_sem_as_colunas_do_consumo_tira_so_essas() {
        let d = fila("pgrst204-consumo");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.microsetores_ms = Some(vec![80_001]);
        m.combustivel_kg = Some(1.5);
        m.desgaste_pct = Some(2.0);
        m.composto = Some(17);
        guardar_volta(&p, &m, b"a").unwrap();
        let t = Falso::new();
        for c in ["composto", "combustivel_kg", "desgaste_pct"] {
            t.laps.borrow_mut().push(Ok((
                400,
                format!(
                    r#"{{"code":"PGRST204","message":"Could not find the '{c}' column of 'laps' in the schema cache"}}"#
                ),
            )));
        }
        assert_eq!(enviar_fila(&d, &cfg(), &t, &token(), 10).enviadas, 1);
        let corpos = t.corpos_laps.borrow();
        let voltas: Vec<&Value> = corpos
            .iter()
            .filter(|c| c.get("numero").is_some())
            .collect();
        assert_eq!(voltas.len(), 4);
        assert_eq!(voltas[0]["composto"], 17);
        assert!(voltas[1].get("composto").is_none() && voltas[1]["combustivel_kg"] == 1.5);
        let ultima = voltas[3];
        assert!(ultima.get("combustivel_kg").is_none() && ultima.get("desgaste_pct").is_none());
        assert_eq!(
            ultima["microsetores_ms"],
            json!([80_001]),
            "os microssetores ficam"
        );
    }

    #[test]
    fn composto_so_vai_com_consumo() {
        let mut m = meta(1);
        m.composto = Some(16);
        assert!(m.json().get("composto").is_none());
        m.desgaste_pct = Some(1.0);
        assert_eq!(m.json()["composto"], 16);
    }

    #[test]
    fn base_de_dados_sem_a_coluna_nova_recebe_a_volta_sem_extras() {
        let d = fila("pgrst204");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.mapa = Some(mapa());
        guardar_volta(&p, &m, b"a").unwrap();
        let t = Falso::new();
        t.laps.borrow_mut().push(Ok((
            400,
            r#"{"code":"PGRST204","message":"Could not find the 'mapa' column"}"#.into(),
        )));
        assert_eq!(enviar_fila(&d, &cfg(), &t, &token(), 10).enviadas, 1);
        let corpos = t.corpos_laps.borrow();
        assert_eq!(corpos.len(), 2);
        assert!(corpos[0].get("mapa").is_some());
        assert!(corpos[1].get("mapa").is_none());
        assert_eq!(corpos[1]["numero"], 1);
        // Outro 400 continua a ser recusa (sem segunda tentativa).
        let d2 = fila("pgrst400");
        let p2 = guardar_sessao(&d2, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p2, &m, b"a").unwrap();
        let t2 = Falso::new();
        t2.laps.borrow_mut().push(Ok((400, String::new())));
        enviar_fila(&d2, &cfg(), &t2, &token(), 10);
        assert_eq!(t2.corpos_laps.borrow().len(), 1);
    }

    #[test]
    fn regras_do_mapa() {
        assert!(mapa().valido());
        let mut m = mapa();
        m.pontos.truncate(9);
        assert!(!m.valido());
        let mut m = mapa();
        m.pontos[3].0 = f32::NAN;
        assert!(!m.valido());
        let mut m = mapa();
        m.pontos[3].1 = 200_000.0;
        assert!(!m.valido());
        let mut m = mapa();
        m.curvas[0].0 = 0;
        assert!(!m.valido());
        let mut m = mapa();
        m.curvas[0].0 = 61;
        assert!(!m.valido());
        let mut m = mapa();
        m.pontos = vec![(0.0, 0.0); 2_001];
        assert!(!m.valido());
        // Lido do disco: um mapa estragado sai, a volta fica.
        let mut v = meta(1).json_fila();
        v["mapa"] = json!({"pts": [[1, 2, 3]], "curvas": []});
        let lida = MetaVolta::de_json(&v).unwrap();
        assert_eq!(lida.mapa, None);
        let mut v = meta(1).json_fila();
        v["mapa"] = mapa().json();
        assert!(MetaVolta::de_json(&v).unwrap().mapa.is_some());
    }

    #[test]
    fn regras_dos_microsetores() {
        assert!(microsetores_ok(&[1, 2], Some(3)));
        assert!(!microsetores_ok(&[1, 2], Some(4)));
        assert!(!microsetores_ok(&[1, 2], None));
        assert!(!microsetores_ok(&[], Some(0)));
        assert!(!microsetores_ok(&[1; 101], Some(101)));
        assert!(!microsetores_ok(&[3_600_001], Some(3_600_001)));
        let mut m = meta(1);
        m.microsetores_ms = Some(vec![1]);
        assert!(!m.valida());
        m.microsetores_ms = Some(vec![m.tempo_ms.unwrap()]);
        assert!(m.valida());
    }

    #[test]
    fn fila_antiga_sem_medidas_ainda_carrega() {
        let v: Value = serde_json::from_str(
            r#"{"numero":2,"tempo_ms":80000,"s1_ms":null,"s2_ms":null,"s3_ms":null,"valida":true}"#,
        )
        .unwrap();
        let m = MetaVolta::de_json(&v).unwrap();
        assert!(m.curvas.is_empty());
    }

    #[test]
    fn falha_passageira_a_perguntar_o_id_deixa_a_volta_na_fila() {
        let d = fila("rpc500");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.curvas = vec![metrica()];
        guardar_volta(&p, &m, b"a").unwrap();
        let t = Falso::new();
        t.laps.borrow_mut().push(Ok((409, String::new())));
        t.rpc.borrow_mut().push(Ok((500, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.curvas_falhadas), (0, 0));
        assert!(r.adiado.is_some());
        assert_eq!(voltas(&p), vec![1], "fica para tentar outra vez");
        // "Não existe" (null) é definitivo: a volta segue sem as medidas.
        let t2 = Falso::new();
        t2.laps.borrow_mut().push(Ok((409, String::new())));
        t2.rpc.borrow_mut().push(Ok((200, "null".into())));
        let r2 = enviar_fila(&d, &cfg(), &t2, &token(), 10);
        assert_eq!((r2.enviadas, r2.curvas_falhadas), (1, 1));
    }

    type Resposta = Result<(u16, String), String>;
    type Entretanto = (usize, Box<dyn Fn()>);
    /// Uma cloud de mentira com memória: as mesmas regras de "já existe" da verdadeira.
    #[derive(Default)]
    struct Nuvem {
        /// Sessões criadas (o id da n-ésima é `sid(n)`).
        sessoes: RefCell<Vec<Value>>,
        /// Ficheiros no Storage: caminho → conteúdo.
        ficheiros: RefCell<std::collections::BTreeMap<String, Vec<u8>>>,
        /// Linhas de `laps` (com o `id`) e quantas já houve.
        linhas: RefCell<Vec<Value>>,
        ids: std::cell::Cell<usize>,
        /// Linhas de `corner_metrics`.
        curvas: RefCell<Vec<Value>>,
        /// Resumos da licença aceites (um por sessão) e pedidos recebidos.
        resumos: RefCell<Vec<Value>>,
        pedidos_resumo: std::cell::Cell<usize>,
        /// O último resumo da equipa de cada sessão.
        equipas: RefCell<std::collections::BTreeMap<String, Value>>,
        /// O pedido n (a contar de 0) recebe esta resposta em vez da normal.
        falhas: RefCell<std::collections::BTreeMap<usize, Resposta>>,
        /// O pedido n é feito, mas a resposta perde-se.
        perdidas: RefCell<Vec<usize>>,
        /// Corre depois do pedido n (o que a outra thread faz entretanto).
        entretanto: RefCell<Option<Entretanto>>,
        n: std::cell::Cell<usize>,
    }
    fn sid(n: usize) -> String {
        format!("11111111-2222-3333-4444-{n:012}")
    }
    fn lid(n: usize) -> String {
        format!("66666666-7777-8888-9999-{n:012}")
    }
    /// Uma medida que se reconhece pela velocidade mínima.
    fn com_vmin(vmin_kmh: f32) -> Vec<MetricaCurva> {
        vec![MetricaCurva {
            vmin_kmh,
            ..metrica()
        }]
    }
    impl Nuvem {
        /// As velocidades mínimas guardadas de cada volta: (tempo da volta, vmin).
        fn medidas(&self) -> Vec<(u64, f64)> {
            let linhas = self.linhas.borrow();
            self.curvas
                .borrow()
                .iter()
                .map(|c| {
                    let l = linhas.iter().find(|l| l["id"] == c["lap_id"]).unwrap();
                    (
                        l["tempo_ms"].as_u64().unwrap(),
                        c["vmin_kmh"].as_f64().unwrap(),
                    )
                })
                .collect()
        }
        fn numeros(&self) -> Vec<(String, u64, u64)> {
            let mut v: Vec<_> = self
                .linhas
                .borrow()
                .iter()
                .map(|l| {
                    (
                        l["session_id"].as_str().unwrap().to_string(),
                        l["numero"].as_u64().unwrap(),
                        l["tempo_ms"].as_u64().unwrap(),
                    )
                })
                .collect();
            v.sort();
            v
        }
        fn fazer(&self, p: &Pedido<'_>) -> (u16, String) {
            let caminho = p.url.split("/v1/").nth(1).unwrap().to_string();
            let corpo: Value = serde_json::from_slice(p.corpo).unwrap_or(Value::Null);
            let mut linhas = self.linhas.borrow_mut();
            match (p.metodo, caminho.as_str()) {
                ("POST", "sessions") => {
                    self.sessoes.borrow_mut().push(corpo);
                    let id = sid(self.sessoes.borrow().len());
                    (201, format!(r#"[{{"id":"{id}"}}]"#))
                }
                ("POST", c) if c.starts_with("object/laps/") => {
                    let mut f = self.ficheiros.borrow_mut();
                    if f.contains_key(c) {
                        return (400, r#"{"statusCode":"409","error":"Duplicate"}"#.into());
                    }
                    f.insert(c.to_string(), p.corpo.to_vec());
                    (200, "{}".into())
                }
                ("DELETE", c) if c.starts_with("object/laps/") => {
                    match self.ficheiros.borrow_mut().remove(c) {
                        Some(_) => (200, "{}".into()),
                        None => (
                            400,
                            r#"{"statusCode":"404","error":"not_found","message":"Object not found"}"#
                                .into(),
                        ),
                    }
                }
                // Um servidor de antes dos extras: não tem este bucket.
                ("DELETE", c) if c.starts_with("object/telemetria/") => (
                    400,
                    r#"{"statusCode":"404","error":"Bucket not found"}"#.into(),
                ),
                ("POST", "laps?select=id") => {
                    if linhas.iter().any(|l| {
                        l["session_id"] == corpo["session_id"] && l["numero"] == corpo["numero"]
                    }) {
                        return (409, r#"{"code":"23505"}"#.into());
                    }
                    let id = lid(self.ids.replace(self.ids.get() + 1) + 1);
                    let mut linha = corpo;
                    linha["id"] = json!(id);
                    linhas.push(linha);
                    (201, format!(r#"[{{"id":"{id}"}}]"#))
                }
                ("DELETE", c) if c.starts_with("laps?") => {
                    linhas.retain(|l| {
                        let filtro = format!(
                            "laps?session_id=eq.{}&numero=eq.{}",
                            l["session_id"].as_str().unwrap(),
                            l["numero"]
                        );
                        filtro != c
                    });
                    // `on delete cascade`.
                    self.curvas
                        .borrow_mut()
                        .retain(|c| linhas.iter().any(|l| l["id"] == c["lap_id"]));
                    (204, String::new())
                }
                ("POST", "rpc/id_da_volta") => {
                    let volta = linhas.iter().find(|l| {
                        l["session_id"] == corpo["p_session"] && l["numero"] == corpo["p_numero"]
                    });
                    (
                        200,
                        volta.map_or(Value::Null, |l| l["id"].clone()).to_string(),
                    )
                }
                ("POST", "corner_metrics?on_conflict=lap_id,curva") => {
                    let mut curvas = self.curvas.borrow_mut();
                    for c in corpo.as_array().unwrap() {
                        if !linhas.iter().any(|l| l["id"] == c["lap_id"]) {
                            return (409, r#"{"code":"23503"}"#.into());
                        }
                        // `ignore-duplicates`: a que lá está não muda.
                        if !curvas
                            .iter()
                            .any(|x| x["lap_id"] == c["lap_id"] && x["curva"] == c["curva"])
                        {
                            curvas.push(c.clone());
                        }
                    }
                    (201, String::new())
                }
                ("POST", "resumo-sessao") => {
                    self.pedidos_resumo.set(self.pedidos_resumo.get() + 1);
                    let mut r = self.resumos.borrow_mut();
                    if r.iter().any(|x| x["session_id"] == corpo["session_id"]) {
                        return (200, r#"{"ok":true,"repetido":true}"#.into());
                    }
                    r.push(corpo);
                    (201, r#"{"ok":true}"#.into())
                }
                ("POST", c) if c.starts_with("sessao_equipa") => {
                    self.equipas.borrow_mut().insert(
                        corpo["session_id"].as_str().unwrap().into(),
                        corpo["resumo"].clone(),
                    );
                    (201, String::new())
                }
                outro => panic!("pedido inesperado: {outro:?}"),
            }
        }
    }
    impl Transport for Nuvem {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            let n = self.n.replace(self.n.get() + 1);
            let r = match self.falhas.borrow_mut().remove(&n) {
                Some(r) => r,
                None => Ok(self.fazer(p)),
            };
            if let Some((quando, f)) = &*self.entretanto.borrow()
                && *quando == n
            {
                f();
            }
            if self.perdidas.borrow().contains(&n) {
                return Err("tempo esgotado".into());
            }
            r
        }
    }

    fn enviar_tudo(d: &Path, t: &dyn Transport) -> ResumoVoltas {
        enviar_fila(d, &cfg(), t, &token(), 30)
    }

    #[test]
    fn cada_volta_segue_assim_que_chega_para_a_mesma_sessao() {
        let d = fila("logo");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        assert_eq!(enviar_tudo(&d, &n).enviadas, 1);
        // Várias de uma vez (chegaram durante o envio).
        guardar_volta(&p, &meta(2), b"b").unwrap();
        guardar_volta(&p, &meta(3), b"c").unwrap();
        assert_eq!(enviar_tudo(&d, &n).enviadas, 2);
        assert_eq!(n.sessoes.borrow().len(), 1, "uma só sessão na cloud");
        assert_eq!(n.numeros().len(), 3);
        // Acordar sem nada de novo não faz nenhum pedido.
        let antes = n.n.get();
        assert_eq!(enviar_tudo(&d, &n), ResumoVoltas::default());
        assert_eq!(n.n.get(), antes);
        assert!(p.is_dir(), "a sessão continua a decorrer");
    }

    #[test]
    fn falha_ou_sessao_expirada_a_meio_e_depois_recupera_sem_duplicar() {
        // Cada um dos 5 pedidos (sessão, 2× ficheiro e linha) falha à vez; e em cada um a
        // resposta pode perder-se depois de feito.
        for i in 0..5 {
            for modo in ["rede", "expirada", "servidor", "perdida"] {
                let d = fila(&format!("meio-{i}-{modo}"));
                let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
                guardar_volta(&p, &meta(1), b"a").unwrap();
                guardar_volta(&p, &meta(2), b"b").unwrap();
                let n = Nuvem::default();
                let falha = match modo {
                    "rede" => Some(Err("sem ligação".into())),
                    "expirada" => Some(Ok((401, r#"{"message":"jwt expired"}"#.into()))),
                    "servidor" => Some(Ok((503, String::new()))),
                    _ => None,
                };
                match falha {
                    Some(f) => drop(n.falhas.borrow_mut().insert(i, f)),
                    // A sessão criada sem se saber o id é o único caso que repete.
                    None if i > 0 => n.perdidas.borrow_mut().push(i),
                    None => continue,
                }
                let r = enviar_tudo(&d, &n);
                assert_eq!(r.recusadas, 0, "{i} {modo}");
                assert_eq!(r.sessao_expirada, modo == "expirada", "{i} {modo}");
                assert_eq!(r.parou, modo != "expirada", "{i} {modo}: espera mais");
                let r2 = enviar_tudo(&d, &n);
                assert_eq!(r.enviadas + r2.enviadas, 2, "{i} {modo}");
                assert!(!r2.parou && r2.adiado.is_none());
                assert_eq!(n.sessoes.borrow().len(), 1, "{i} {modo}");
                assert_eq!(n.numeros().len(), 2, "{i} {modo}");
                assert_eq!(n.ficheiros.borrow().len(), 2, "{i} {modo}");
            }
        }
    }

    #[test]
    fn um_resumo_que_fica_para_depois_nao_atrasa_as_voltas() {
        let d = fila("resumo429");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        fechar_sessao(&p).unwrap();
        let n = Nuvem::default();
        n.falhas.borrow_mut().insert(3, Ok((429, String::new())));
        let r = enviar_tudo(&d, &n);
        assert!(r.adiado.is_some());
        assert!(!r.parou, "as voltas seguintes continuam a seguir logo");
        // Com o limite do dia, um pedido por envio chega: não um por cada sessão na fila.
        let p2 = guardar_sessao(&d, "s2", UID, &sessao()).unwrap();
        guardar_volta(&p2, &meta(1), b"b").unwrap();
        guardar_resumo(&p2, &resumo()).unwrap();
        fechar_sessao(&p2).unwrap();
        n.falhas
            .borrow_mut()
            .insert(n.n.get(), Ok((429, String::new())));
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.resumos), (1, 0), "a volta da outra segue");
        assert_eq!(n.pedidos_resumo.get(), 0);
        // Passado o limite, seguem os dois.
        assert_eq!(enviar_tudo(&d, &n).resumos, 2);
        assert!(!p.exists() && !p2.exists());
    }

    #[test]
    fn com_o_jogo_parado_ha_muito_o_resumo_segue_e_a_pasta_fica() {
        let d = fila("parada");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        guardar_equipa(&p, &[linha("spotter")]).unwrap();
        // O jogo acabou de parar: seguem as voltas e a equipa, não o resumo da licença.
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.resumos, r.equipas), (1, 0, 1));
        assert_eq!(n.pedidos_resumo.get(), 0);
        // Parado há muito: segue o resumo. A pasta fica (o piloto pode voltar).
        parar_sessao(&p).unwrap();
        assert!(!resumo_ja_seguiu(&p));
        assert_eq!(enviar_tudo(&d, &n).resumos, 1);
        assert!(resumo_ja_seguiu(&p) && p.is_dir());
        // Não se repete a cada envio.
        let antes = n.n.get();
        enviar_tudo(&d, &n);
        assert_eq!(n.n.get(), antes);
        // Sessão nova ou app fechada: a pasta sai, sem mais nenhum pedido.
        fechar_sessao(&p).unwrap();
        enviar_tudo(&d, &n);
        assert!(!p.exists());
        assert_eq!(n.n.get(), antes);
    }

    #[test]
    fn voltar_depois_de_uma_pausa_longa_continua_a_mesma_sessao() {
        let d = fila("retoma");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        parar_sessao(&p).unwrap();
        enviar_tudo(&d, &n);
        assert_eq!(n.resumos.borrow().len(), 1);
        // O piloto volta: a volta 2 não se perde, nem abre outra sessão na cloud.
        guardar_volta(&p, &meta(2), b"b").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        guardar_equipa(&p, &[linha("spotter"), linha("pneus")]).unwrap();
        assert!(resumo_ja_seguiu(&p), "a app sabe que o resumo não a conta");
        assert_eq!(enviar_tudo(&d, &n).enviadas, 1);
        fechar_sessao(&p).unwrap();
        enviar_tudo(&d, &n);
        assert_eq!(n.sessoes.borrow().len(), 1);
        assert_eq!(n.numeros().len(), 2);
        assert_eq!(n.pedidos_resumo.get(), 1, "o resumo não se repete");
        let e = n.equipas.borrow()[&sid(1)]["especialistas"].clone();
        assert_eq!(e.as_array().unwrap().len(), 2, "a equipa fica com tudo");
        assert!(!p.exists());
    }

    #[test]
    fn voltar_antes_de_o_resumo_seguir_nao_o_trunca() {
        let d = fila("retoma-cedo");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        parar_sessao(&p).unwrap();
        // Sem rede na altura: o resumo ainda não seguiu quando o piloto volta.
        n.falhas.borrow_mut().insert(0, Err("sem ligação".into()));
        enviar_tudo(&d, &n);
        guardar_volta(&p, &meta(2), b"b").unwrap();
        let mut mais = resumo();
        mais.km += 5.0;
        guardar_resumo(&p, &mais).unwrap();
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.resumos), (2, 0), "a sessão reabriu");
        parar_sessao(&p).unwrap();
        assert_eq!(enviar_tudo(&d, &n).resumos, 1);
        assert_eq!(n.resumos.borrow()[0]["resumo"], mais.json(), "completo");
    }

    #[test]
    fn volta_desfeita_por_um_flashback_sai_da_cloud_e_fica_so_a_refeita() {
        // O flashback chega: antes de a volta seguir; depois de estar na cloud; e em cada
        // pedido do envio dela (2.º = ficheiro, 3.º = linha).
        for quando in ["antes", "depois", "1", "2"] {
            let d = fila(&format!("desfeita-{quando}"));
            let n = Nuvem::default();
            let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
            guardar_volta(&p, &meta(2), b"velha").unwrap();
            let refeita = MetaVolta {
                tempo_ms: Some(70_000),
                ..meta(2)
            };
            let trocar = {
                let (p, m) = (p.clone(), refeita.clone());
                move || {
                    desfazer_volta(&p, 2).unwrap();
                    guardar_volta(&p, &m, b"nova").unwrap();
                }
            };
            match quando {
                "antes" => trocar(),
                "depois" => {
                    enviar_tudo(&d, &n);
                    trocar();
                }
                i => *n.entretanto.borrow_mut() = Some((i.parse().unwrap(), Box::new(trocar))),
            }
            for _ in 0..2 {
                let r = enviar_tudo(&d, &n);
                assert_eq!(r.recusadas, 0, "{quando}");
            }
            assert_eq!(n.numeros(), vec![(sid(1), 2, 70_000)], "{quando}");
            assert_eq!(
                n.ficheiros.borrow().values().collect::<Vec<_>>(),
                vec![b"nova"],
                "{quando}: o ficheiro é o da volta refeita"
            );
            assert!(voltas(&p).is_empty() && desfeitas(&p).is_empty());
        }
    }

    #[test]
    fn volta_desfeita_e_nunca_refeita_desaparece() {
        let d = fila("desfeita-so");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_volta(&p, &meta(2), b"b").unwrap();
        enviar_tudo(&d, &n);
        desfazer_volta(&p, 2).unwrap();
        fechar_sessao(&p).unwrap();
        // Sem rede a meio: a pasta espera (não perde a ordem de apagar).
        n.falhas
            .borrow_mut()
            .insert(n.n.get() + 1, Ok((503, String::new())));
        assert!(enviar_tudo(&d, &n).parou);
        assert!(p.is_dir());
        enviar_tudo(&d, &n);
        assert_eq!(n.numeros(), vec![(sid(1), 1, 80_001)]);
        assert_eq!(n.ficheiros.borrow().len(), 1);
        // Falta só tirar do servidor os extras dela, que são de outra passagem.
        assert!(p.join("extras-desfeita-2").is_file());
        extras::enviar_extras(&d, &cfg(), &n, &token(), extras::Concorrentes::Sim, &|| {
            false
        });
        assert_eq!(n.ficheiros.borrow().len(), 1);
        assert!(!p.exists());
        // Sessão que já saiu da fila: não há nada a desfazer, nem se cria a pasta.
        desfazer_volta(&p, 1).unwrap();
        assert!(!p.exists());
    }

    #[test]
    fn conta_trocada_com_o_resumo_por_seguir_nao_mistura_nada() {
        let d = fila("trocada");
        let n = Nuvem::default();
        const OUTRO: &str = "00000000-0000-0000-0000-0000000000c9";
        let p = guardar_sessao(&d, "s1", OUTRO, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        parar_sessao(&p).unwrap();
        let p2 = guardar_sessao(&d, "s2", UID, &sessao()).unwrap();
        guardar_volta(&p2, &meta(1), b"b").unwrap();
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.recusadas, r.resumos), (1, 1, 0));
        assert!(!p.exists() && p2.is_dir());
        assert_eq!(n.sessoes.borrow().len(), 1);
        assert!(
            n.ficheiros
                .borrow()
                .keys()
                .all(|c| c.starts_with(&format!("object/laps/{UID}/")))
        );
    }

    #[test]
    fn fechar_a_app_a_meio_do_ultimo_envio_nao_perde_nem_duplica() {
        use crate::envio::AoSair;
        // A app fecha antes do pedido 0, 1, 2… do último envio (5: cabem todos).
        for corta in 0..=5 {
            let d = fila(&format!("sair-{corta}"));
            let n = Nuvem::default();
            let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
            guardar_volta(&p, &meta(1), b"a").unwrap();
            enviar_tudo(&d, &n);
            guardar_volta(&p, &meta(2), b"b").unwrap();
            guardar_volta(&p, &meta(3), b"c").unwrap();
            guardar_resumo(&p, &resumo()).unwrap();
            fechar_todas(&d);
            let inicio = n.n.get();
            let sair = AoSair {
                transporte: &n,
                acabou: &|| n.n.get() >= inicio + corta,
            };
            enviar_tudo(&d, &sair);
            assert_eq!(n.n.get(), inicio + corta, "não começa mais pedidos");
            assert_eq!(p.is_dir(), corta < 5, "só sai da fila com tudo enviado");
            // Arranque seguinte.
            fechar_todas(&d);
            enviar_tudo(&d, &n);
            assert_eq!(n.sessoes.borrow().len(), 1);
            assert_eq!(n.numeros().len(), 3);
            assert_eq!(n.resumos.borrow().len(), 1);
            assert!(!p.exists());
        }
    }

    #[test]
    fn ao_sair_nunca_cria_uma_sessao_na_cloud() {
        use crate::envio::AoSair;
        let d = fila("sair-nova");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        fechar_todas(&d);
        let sair = AoSair {
            transporte: &n,
            acabou: &|| false,
        };
        assert!(enviar_tudo(&d, &sair).parou);
        assert!(p.is_dir() && n.sessoes.borrow().is_empty());
        enviar_tudo(&d, &n);
        assert_eq!((n.sessoes.borrow().len(), n.numeros().len()), (1, 1));
    }

    #[test]
    fn medidas_tardias_seguem_depois_da_volta_e_antes_de_a_sessao_sair() {
        let d = fila("curvastarde");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        let t = Falso::new();
        assert_eq!(enviar_fila(&d, &cfg(), &t, &token(), 10).enviadas, 1);
        // A volta 1 já está na cloud; a 2 ainda está na fila. Chegam as medidas das duas.
        guardar_volta(&p, &meta(2), b"b").unwrap();
        guardar_curvas(&p, 1, &[metrica()]).unwrap();
        let mut sem_delta = metrica();
        sem_delta.delta_ms = None;
        guardar_curvas(&p, 2, &[sem_delta]).unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!(
            (r.enviadas, r.curvas_tarde, r.curvas_falhadas),
            (1, 2, 0),
            "{r:?}"
        );
        let ped: Vec<String> = t.pedidos.borrow().iter().map(|p| p.0.clone()).collect();
        let curvas = ped.iter().filter(|u| u.contains("/corner_metrics"));
        assert_eq!(curvas.count(), 2);
        let volta2 = ped.iter().position(|u| u.contains("/rest/v1/laps"));
        let id = ped.iter().position(|u| u.ends_with("/rpc/id_da_volta"));
        assert!(volta2 < id, "a volta vai primeiro: {ped:?}");
        assert!(!p.exists(), "a sessão saiu da fila");
    }

    #[test]
    fn medidas_tardias_com_falha_passageira_seguram_a_sessao_na_fila() {
        let d = fila("curvastarde503");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_curvas(&p, 1, &[metrica()]).unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        t.curvas.borrow_mut().push(Ok((503, String::new())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.curvas_tarde), (1, 0));
        assert!(r.adiado.is_some());
        assert_eq!(voltas_com_curvas(&p), vec![1], "fica para tentar outra vez");
        let t = Falso::new();
        t.rpc.borrow_mut().push(Ok((401, String::new())));
        assert!(enviar_fila(&d, &cfg(), &t, &token(), 10).sessao_expirada);
        assert!(p.exists());
        // A volta não chegou à cloud (recusada): definitivo, as medidas saem.
        let t = Falso::new();
        t.rpc.borrow_mut().push(Ok((200, "null".into())));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.curvas_tarde, r.curvas_falhadas), (0, 1));
        assert!(!p.exists());
    }

    #[test]
    fn medidas_tardias_estranhas_nao_entram_na_fila() {
        let d = fila("curvasmas");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut ma = metrica();
        ma.vmin_kmh = f32::NAN;
        assert!(guardar_curvas(&p, 1, &[ma]).is_err());
        assert!(guardar_curvas(&p, 1, &[]).is_err());
        assert!(guardar_curvas(&p, 501, &[metrica()]).is_err());
        assert!(guardar_curvas(&d.join("nao-existe"), 1, &[metrica()]).is_err());
        assert!(voltas_com_curvas(&p).is_empty());
        // Ficheiro estragado no PC: sai sem pedir nada ao servidor.
        fs::write(p.join("curvas-3.json"), b"{").unwrap();
        fechar_sessao(&p).unwrap();
        let t = Falso::new();
        assert_eq!(enviar_fila(&d, &cfg(), &t, &token(), 10).curvas_falhadas, 1);
        assert!(!p.exists());
    }

    #[test]
    fn onde_foi_anulada_vai_so_com_uma_volta_anulada_e_com_metros_plausiveis() {
        let d = fila("anulada");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let casos = [
            (false, Some(2_310.27)),
            (false, Some(0.0)),
            (true, Some(500.0)),
            (false, Some(f32::NAN)),
            (false, Some(-1.0)),
            (false, Some(30_001.0)),
            (false, None),
        ];
        for (i, (valida, anulada_m)) in casos.into_iter().enumerate() {
            let mut m = meta(i as u16 + 1);
            m.valida = valida;
            m.anulada_m = anulada_m;
            guardar_volta(&p, &m, b"a").unwrap();
        }
        let t = Falso::new();
        assert_eq!(enviar_fila(&d, &cfg(), &t, &token(), 10).enviadas, 7);
        let corpos = t.corpos_laps.borrow();
        assert_eq!(corpos[0]["anulada_m"], 2310.3);
        assert_eq!(corpos[1]["anulada_m"], 0.0);
        for c in &corpos[2..] {
            assert!(c.get("anulada_m").is_none(), "{c}");
        }
    }

    #[test]
    fn base_de_dados_sem_a_coluna_anulada_recebe_a_volta_sem_ela() {
        let d = fila("anuladaantiga");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        let mut m = meta(1);
        m.valida = false;
        m.anulada_m = Some(700.0);
        m.combustivel_kg = Some(1.5);
        guardar_volta(&p, &m, b"a").unwrap();
        let t = Falso::new();
        t.laps.borrow_mut().push(Ok((
            400,
            r#"{"code":"PGRST204","message":"Could not find the 'anulada_m' column of 'laps' in the schema cache"}"#
                .into(),
        )));
        let r = enviar_fila(&d, &cfg(), &t, &token(), 10);
        assert_eq!((r.enviadas, r.recusadas), (1, 0));
        let corpos = t.corpos_laps.borrow();
        assert_eq!(corpos.len(), 2);
        assert!(corpos[1].get("anulada_m").is_none());
        assert_eq!(corpos[1]["combustivel_kg"], 1.5, "os outros extras ficam");
        assert_eq!(corpos[1]["valida"], false);
    }

    #[test]
    fn a_volta_que_seguiu_cedo_recebe_as_medidas_mais_tarde_e_uma_so_vez() {
        let d = fila("tarde");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        assert_eq!(enviar_tudo(&d, &n).enviadas, 1);
        assert!(n.medidas().is_empty());
        // As medidas da 1 chegam com a volta 2 (que leva as dela) já na fila.
        let mut m2 = meta(2);
        m2.curvas = com_vmin(80.0);
        guardar_volta(&p, &m2, b"b").unwrap();
        guardar_curvas(&p, 1, &com_vmin(70.0)).unwrap();
        // A resposta perde-se depois de feito: repete-se sem duplicar. (Pedidos da volta 2:
        // ficheiro, linha e medidas; da volta 1: id e medidas.)
        let i = n.n.get();
        n.perdidas.borrow_mut().push(i + 4);
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.curvas_tarde), (1, 0), "{r:?}");
        assert!(r.adiado.is_some());
        assert!(!r.parou, "um extra não atrasa as voltas seguintes");
        assert_eq!(enviar_tudo(&d, &n).curvas_tarde, 1);
        assert_eq!(n.medidas(), vec![(80_002, 80.0), (80_001, 70.0)]);
        let antes = n.n.get();
        assert_eq!(enviar_tudo(&d, &n), ResumoVoltas::default());
        assert_eq!(n.n.get(), antes, "sem nada de novo não pede nada");
    }

    #[test]
    fn medidas_que_chegam_a_meio_do_envio_da_propria_volta_seguem_no_mesmo_envio() {
        for i in 0..3 {
            let d = fila(&format!("tarde-meio-{i}"));
            let n = Nuvem::default();
            let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
            guardar_volta(&p, &meta(1), b"a").unwrap();
            let p2 = p.clone();
            *n.entretanto.borrow_mut() = Some((
                i,
                Box::new(move || guardar_curvas(&p2, 1, &com_vmin(70.0)).unwrap()),
            ));
            let r = enviar_tudo(&d, &n);
            assert_eq!((r.enviadas, r.curvas_tarde), (1, 1), "{i}");
            assert_eq!(n.medidas(), vec![(80_001, 70.0)], "{i}");
        }
    }

    #[test]
    fn a_volta_refeita_depois_de_um_flashback_nunca_fica_com_as_medidas_da_antiga() {
        // A volta 2 antiga já está na cloud e as medidas dela chegaram depois. O flashback
        // vem: antes de elas seguirem; depois; e em cada pedido do envio delas (0 = id, 1 =
        // medidas). A volta refeita tem as suas: tardias, com ela, ou nenhumas.
        for quando in ["antes", "depois", "0", "1"] {
            for novas in ["tarde", "com a volta", "sem"] {
                let caso = format!("{quando}, {novas}");
                let d = fila(&format!("medida-{}", caso.replace([',', ' '], "-")));
                let n = Nuvem::default();
                let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
                guardar_volta(&p, &meta(2), b"velha").unwrap();
                enviar_tudo(&d, &n);
                guardar_curvas(&p, 2, &com_vmin(50.0)).unwrap();
                let trocar = {
                    let (p, mut m) = (p.clone(), meta(2));
                    m.tempo_ms = Some(70_000);
                    if novas == "com a volta" {
                        m.curvas = com_vmin(99.0);
                    }
                    move || {
                        desfazer_volta(&p, 2).unwrap();
                        assert!(voltas_com_curvas(&p).is_empty(), "as antigas saem logo");
                        guardar_volta(&p, &m, b"nova").unwrap();
                        if novas == "tarde" {
                            guardar_curvas(&p, 2, &com_vmin(99.0)).unwrap();
                        }
                    }
                };
                match quando {
                    "antes" => trocar(),
                    "depois" => {
                        assert_eq!(enviar_tudo(&d, &n).curvas_tarde, 1);
                        assert_eq!(n.medidas(), vec![(80_002, 50.0)]);
                        trocar();
                    }
                    i => {
                        let i: usize = i.parse().unwrap();
                        *n.entretanto.borrow_mut() = Some((n.n.get() + i, Box::new(trocar)));
                    }
                }
                for _ in 0..2 {
                    let r = enviar_tudo(&d, &n);
                    assert_eq!((r.recusadas, r.curvas_falhadas), (0, 0), "{caso}");
                }
                assert_eq!(n.numeros(), vec![(sid(1), 2, 70_000)], "{caso}");
                let esperado = if novas == "sem" {
                    vec![]
                } else {
                    vec![(70_000, 99.0)]
                };
                assert_eq!(n.medidas(), esperado, "{caso}");
                assert!(voltas_com_curvas(&p).is_empty(), "{caso}: nada por enviar");
            }
        }
    }

    #[test]
    fn um_flashback_durante_o_envio_de_outra_volta_nao_manda_as_medidas_novas_para_a_antiga() {
        let d = fila("medida-outra");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(2), b"velha").unwrap();
        enviar_tudo(&d, &n);
        // A volta 1 (que tinha ficado para trás) está a seguir quando a 2 é desfeita e refeita.
        guardar_volta(&p, &meta(1), b"a").unwrap();
        let (p2, mut m) = (p.clone(), meta(2));
        m.tempo_ms = Some(70_000);
        *n.entretanto.borrow_mut() = Some((
            n.n.get() + 1,
            Box::new(move || {
                desfazer_volta(&p2, 2).unwrap();
                guardar_volta(&p2, &m, b"nova").unwrap();
                guardar_curvas(&p2, 2, &com_vmin(99.0)).unwrap();
            }),
        ));
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.curvas_tarde), (1, 0), "esperam pela volta 2");
        enviar_tudo(&d, &n);
        assert_eq!(n.medidas(), vec![(70_000, 99.0)]);
        assert_eq!(n.numeros().len(), 2);
    }

    #[test]
    fn se_a_cloud_nao_deixa_tirar_a_volta_antiga_as_medidas_da_nova_nao_vao_para_ela() {
        let d = fila("medida-recusa");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(2), b"velha").unwrap();
        enviar_tudo(&d, &n);
        desfazer_volta(&p, 2).unwrap();
        guardar_volta(&p, &meta(2), b"nova").unwrap();
        guardar_curvas(&p, 2, &com_vmin(99.0)).unwrap();
        n.falhas
            .borrow_mut()
            .insert(n.n.get(), Ok((403, String::new())));
        assert_eq!(enviar_tudo(&d, &n).recusadas, 1);
        enviar_tudo(&d, &n);
        assert!(n.medidas().is_empty());
        assert!(voltas(&p).is_empty() && voltas_com_curvas(&p).is_empty());
    }

    #[test]
    fn medidas_tardias_que_nao_seguem_nao_atrasam_o_resumo_nem_as_outras_sessoes() {
        let d = fila("tarde-503");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_curvas(&p, 1, &com_vmin(70.0)).unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        parar_sessao(&p).unwrap();
        let p2 = guardar_sessao(&d, "s2", UID, &sessao()).unwrap();
        guardar_volta(&p2, &meta(1), b"b").unwrap();
        // Sessão, ficheiro, linha, id e medidas (o 4): só as medidas falham.
        n.falhas.borrow_mut().insert(4, Ok((503, String::new())));
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.enviadas, r.resumos, r.curvas_tarde), (2, 1, 0));
        assert!(r.adiado.is_some() && !r.parou);
        // A sessão fechada só sai da fila com as medidas entregues.
        fechar_sessao(&p).unwrap();
        assert!(p.is_dir());
        assert_eq!(enviar_tudo(&d, &n).curvas_tarde, 1);
        assert_eq!(n.medidas(), vec![(80_001, 70.0)]);
        assert!(!p.exists() && p2.is_dir());
    }

    #[test]
    fn medidas_feitas_com_o_jogo_parado_ha_muito_seguem_e_nao_reabrem_a_sessao() {
        let d = fila("tarde-parada");
        let n = Nuvem::default();
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        guardar_volta(&p, &meta(1), b"a").unwrap();
        guardar_resumo(&p, &resumo()).unwrap();
        enviar_tudo(&d, &n);
        // A ordem da app: as medidas, e só depois "acabou".
        guardar_curvas(&p, 1, &com_vmin(70.0)).unwrap();
        parar_sessao(&p).unwrap();
        let r = enviar_tudo(&d, &n);
        assert_eq!((r.curvas_tarde, r.resumos), (1, 1));
        assert!(p.join(PARADA).is_file() && p.is_dir());
        // Ao voltar, a volta nova e as medidas dela vão para a mesma sessão.
        guardar_volta(&p, &meta(2), b"b").unwrap();
        guardar_curvas(&p, 2, &com_vmin(80.0)).unwrap();
        fechar_sessao(&p).unwrap();
        enviar_tudo(&d, &n);
        assert_eq!(n.sessoes.borrow().len(), 1);
        assert_eq!(n.medidas(), vec![(80_001, 70.0), (80_002, 80.0)]);
        assert!(!p.exists());
    }
}
