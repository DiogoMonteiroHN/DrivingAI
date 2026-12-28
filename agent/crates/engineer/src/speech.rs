//! Das frases do engenheiro para os pedaços de voz gravados (passo 7).
//!
//! O engenheiro escreve frases curtas com números ("Curva 1: trava 15 metros mais tarde."). A voz
//! não as lê com um TTS genérico: junta pedaços gravados da biblioteca
//! (`agent/voice/<língua>/`), cada um com um id que é o mesmo em todas as línguas (`corner.1`,
//! `brake.later.15`). Este módulo converte a frase nesses ids. Se alguma parte não tiver pedaço
//! conhecido, devolve `None` e a voz diz a frase inteira com a voz gerada na hora (nunca meia
//! frase gravada e meia gerada). Em pista só se diz o que está todo gravado ([`Recorded`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

pub mod corrida;

type HasPieces = Arc<dyn Fn(&str) -> bool + Send + Sync>;
type HowLong = Arc<dyn Fn(&str) -> Option<u32> + Send + Sync>;
type Missing = Arc<dyn Fn() + Send + Sync>;

/// Quanto demora a dizer cada letra (ms), quando não se sabe quanto dura a gravação.
pub const MS_PER_CHAR: u32 = 65;

/// Diz se uma frase tem todos os pedaços gravados na língua da voz. O treinador e o árbitro
/// perguntam antes de escolher: em pista, uma frase por gravar não se diz, não gasta a vez de
/// outra e não conta como dita. Por defeito (sem voz ligada), todas servem.
///
/// Diz também quanto dura a frase ([`Self::ms`]). As cópias partilham a velocidade da voz: muda-se
/// numa ([`Self::set_rate`]) e muda em todas.
#[derive(Clone, Default)]
pub struct Recorded {
    has: Option<HasPieces>,
    missing: Option<Missing>,
    ms: Option<HowLong>,
    /// Velocidade da voz (%); 0: ainda ninguém a disse, é a normal.
    rate: Arc<AtomicU8>,
}

impl Recorded {
    pub fn new(has: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self {
            has: Some(Arc::new(has)),
            ..Self::default()
        }
    }

    /// Chama-se isto sempre que [`Self::has`] responde que não: uma frase que era para sair ficou
    /// calada por não estar gravada.
    pub fn on_missing(mut self, missing: impl Fn() + Send + Sync + 'static) -> Self {
        self.missing = Some(Arc::new(missing));
        self
    }

    /// Quanto dura cada frase na voz de agora, à velocidade normal (ms); `None`: não se sabe.
    pub fn with_ms(mut self, ms: impl Fn(&str) -> Option<u32> + Send + Sync + 'static) -> Self {
        self.ms = Some(Arc::new(ms));
        self
    }

    /// A frase vai para a fila: está gravada?
    pub fn has(&self, text: &str) -> bool {
        let has = self.can_say(text);
        if !has && let Some(missing) = &self.missing {
            missing();
        }
        has
    }

    /// Só para saber o que se pode dizer (escolher entre duas frases, anunciar um pedido): igual a
    /// [`Self::has`], mas uma resposta negativa não conta como frase calada.
    pub fn can_say(&self, text: &str) -> bool {
        self.has.as_ref().is_none_or(|f| f(text))
    }

    /// O piloto mudou a velocidade da voz (%, 80 a 150).
    pub fn set_rate(&self, pct: u8) {
        self.rate.store(pct, Ordering::Relaxed);
    }

    /// Quanto dura esta frase, na voz e à velocidade de agora (ms). Sem medida, estima-se pelo
    /// número de letras ([`MS_PER_CHAR`]).
    pub fn ms(&self, text: &str) -> u32 {
        let normal = self.ms.as_ref().and_then(|f| f(text)).unwrap_or_else(|| {
            u32::try_from(text.chars().count())
                .unwrap_or(u32::MAX)
                .saturating_mul(MS_PER_CHAR)
        });
        let rate = match self.rate.load(Ordering::Relaxed) {
            0 => 100,
            r => u64::from(r.clamp(80, 150)),
        };
        u32::try_from((u64::from(normal) * 100).div_ceil(rate)).unwrap_or(u32::MAX)
    }
}

impl std::fmt::Debug for Recorded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Recorded({}, {})", self.has.is_some(), self.ms.is_some())
    }
}

/// O texto de uma frase noutra língua, a partir dos seus pedaços gravados: os textos de cada
/// pedaço nessa língua (`texto` de cada id, ex.: `Library::get(id).text`), juntos e com a 1.ª
/// letra maiúscula. `None` se a frase não tiver pedaços ou se faltar o texto de algum.
pub fn translated(text: &str, texto_de: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let partes = pieces(text)?
        .iter()
        .map(|id| texto_de(id).map(|t| t.trim().to_string()))
        .collect::<Option<Vec<_>>>()?;
    let junto = partes.join(" ");
    let mut c = junto.chars();
    let primeira = c.next()?;
    Some(primeira.to_uppercase().chain(c).collect())
}

/// Um conselho (escrito em PT-PT) na língua da voz: em PT-PT tal como está; nas outras, os
/// textos dos pedaços gravados nessa língua ([`translated`]). Sem pedaços (ou sem o texto de
/// algum): uma voz que lê português (`voz_le_pt`, PT-BR) diz o texto original; ES e EN não
/// dizem nada (nunca uma voz estrangeira a ler português). Um tempo de volta fica com as
/// milésimas, como em PT-PT ("Target lap for today: 1:23.456."): os pedaços só dizem a décima.
/// As observações do diretor desportivo que não têm gravação trazem a tradução escrita: são só
/// para o ecrã ([`Recorded`] não as deixa dizer).
pub fn advice_in(
    text: &str,
    lingua: crate::Lingua,
    voz_le_pt: bool,
    texto_de: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    if lingua == crate::Lingua::PtPt {
        return Some(text.to_string());
    }
    crate::steward::noutra_lingua(text, lingua)
        .or_else(|| com_tempo(text, lingua, texto_de))
        .or_else(|| translated(text, texto_de))
        .or_else(|| voz_le_pt.then(|| text.to_string()))
}

/// Uma frase que acaba num tempo de volta (volta-alvo, melhor volta): o texto gravado do início
/// e o tempo tal como foi escrito, com o separador decimal da língua.
fn com_tempo(
    text: &str,
    lingua: crate::Lingua,
    texto_de: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let ids = pieces(text)?;
    ids.last().filter(|id| id.starts_with("time."))?;
    let (_, tempo) = text.trim().rsplit_once(' ')?;
    let tempo = tempo.replace(',', &lingua.decimal().to_string());
    Some(format!("{} {tempo}", texto_de(&ids[0])?.trim()))
}

/// Ids dos pedaços de voz que dizem esta frase, ou `None` se não for uma frase conhecida
/// ou se algum número estiver fora do que o catálogo grava (ver [`in_catalog`]).
pub fn pieces(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let out = if let Some(id) = fixed(text) {
        vec![id.to_string()]
    } else if let Some(&(_, id)) = PLAN.iter().find(|(t, _)| *t == text) {
        vec![id.to_string()]
    } else if let Some(&(_, id)) = crate::spotter::PHRASES
        .iter()
        .chain(crate::steward::PHRASES.iter())
        .chain(crate::tyres::PHRASES.iter())
        .chain(crate::car_health::PHRASES.iter())
        .chain(crate::stint::PHRASES.iter())
        .find(|(t, _)| *t == text)
    {
        vec![id.to_string()]
    } else if let Some(&(_, id)) = PROGRAMA.iter().find(|(t, _)| *t == text) {
        vec![id.to_string()]
    } else if let Some(&(_, id)) = crate::target::PHRASES.iter().find(|(t, _)| *t == text) {
        vec![id.to_string()]
    } else if let Some(p) = crate::target::pieces(text) {
        p
    } else if let Some(p) = crate::stint::pieces(text) {
        p
    } else if let Some(p) = crate::voice_request::best_lap_pieces(text) {
        p
    } else if let Some(p) = corrida::pieces(text) {
        p
    } else if let Some(f) = fatigue(text) {
        f
    } else if let Some(r) = rain_in(text) {
        vec![r]
    } else {
        let (head, rest) = corner_prefix(text)?;
        let mut out = vec![head];
        out.extend(corner_body(rest)?);
        out
    };
    out.iter().all(|id| in_catalog(id)).then_some(out)
}

/// Frases inteiras gravadas como um só pedaço: as respostas aos pedidos por voz
/// (`prefs::DriverPrefs::apply_command`).
const FIXED: [(&str, &str); 33] = [
    (
        "Entendido, digo-te antes de cada curva.",
        "prefs.before_corner",
    ),
    ("Entendido, digo-te à saída da curva.", "prefs.after_corner"),
    ("Falo mais devagar.", "prefs.slower"),
    ("Falo mais depressa.", "prefs.faster"),
    ("Volume mais alto.", "prefs.louder"),
    ("Volume mais baixo.", "prefs.quieter"),
    ("Só o essencial a partir de agora.", "prefs.essential"),
    ("Dou-te mais detalhe.", "prefs.more_detail"),
    ("Combinado, deixo de falar disso.", "prefs.muted"),
    (
        "Combinado, deixo de falar disso. Bandeiras, segurança e limites de pista continuo a avisar.",
        "prefs.muted_safety_kept",
    ),
    ("Combinado, volto a falar disso.", "prefs.unmuted"),
    (
        "Isso não posso desligar: é segurança e regras. Digo só o essencial.",
        "prefs.cant_mute_safety",
    ),
    ("Não percebi, podes repetir?", "prefs.not_understood"),
    ("Um momento.", "prefs.one_moment"),
    ("Entendido.", "prefs.ok"),
    ("Entendido, só falo nas retas.", "prefs.straights_only"),
    ("Entendido, também falo nas curvas.", "prefs.corners_too"),
    ("Modo qualificação.", "prefs.mode.qualificacao"),
    ("Modo corrida.", "prefs.mode.corrida"),
    ("Modo poupar pneus.", "prefs.mode.poupar_pneus"),
    ("Modo poupar combustível.", "prefs.mode.poupar_combustivel"),
    ("Modo atacar.", "prefs.mode.atacar"),
    ("Modo defender.", "prefs.mode.defender"),
    // Condições (`conditions`).
    ("Safety Car.", "flag.safety_car"),
    ("Virtual Safety Car.", "flag.vsc"),
    ("Bandeira verde.", "flag.green"),
    ("Começa a chover.", "rain.starting"),
    ("Chuva forte.", "rain.heavy"),
    ("A pista está a secar.", "rain.drying"),
    ("Com esta chuva, trava mais cedo.", "rain.brake_earlier"),
    ("Evita as zebras e a linha pintada.", "rain.avoid_kerbs"),
    // Elogios (`praise`).
    (crate::praise::GOOD_LAP, "praise.good_lap"),
    (crate::praise::IN_RHYTHM, "fatigue.in_rhythm"),
];

/// Briefing do programa de treino do dia (passo 3.4), dito parado nas boxes no início de um
/// treino: uma frase gravada por programa (os ids de `meu_programa_do_dia` na cloud, mais
/// "feitos"). Gravadas nas 4 línguas pela Conta B (#278; pneus e combustível no #326;
/// travagem, setup A/B e chuva no ramo `voz/programas-extra`).
pub const PROGRAMA: [(&str, &str); 10] = [
    (
        "Programa de hoje: reconhecimento da pista. Três voltas válidas.",
        "programa.reconhecimento",
    ),
    (
        "Programa de hoje: limites de pista. Cinco voltas válidas seguidas.",
        "programa.limites",
    ),
    (
        "Programa de hoje: consistência. Cinco voltas válidas seguidas, todas a menos de três décimas da média.",
        "programa.consistencia",
    ),
    (
        "Programa de hoje: volta de qualificação. A tua melhor volta a menos de três décimas da volta ideal.",
        "programa.qualificacao",
    ),
    (
        "Programa de hoje: simulação de corrida. Dez voltas seguidas, pelo menos oito válidas.",
        "programa.simulacao",
    ),
    (
        "Programa de hoje: gestão de pneus e combustível. Cinco voltas válidas seguidas a gastar menos do que as outras, sem perder mais de um segundo por volta.",
        "programa.pneus",
    ),
    (
        "Programa de hoje: calibração da travagem. Escolhe uma curva e trava um pouco mais tarde em cada volta: cinco voltas válidas seguidas, pelo menos dez metros mais tarde no fim.",
        "programa.travagem",
    ),
    (
        "Programa de hoje: teste de setup. Três voltas válidas com o teu setup; depois muda só uma coisa, por exemplo um ponto de asa da frente, e faz mais três.",
        "programa.setup_ab",
    ),
    (
        "Programa de hoje: treino à chuva. Escolhe uma sessão com chuva e faz cinco voltas válidas seguidas com pneus intermédios ou de chuva.",
        "programa.chuva",
    ),
    (
        "Já fizeste todos os programas de treino. Hoje é treino livre.",
        "programa.feitos",
    ),
];

/// A frase do programa do dia pelo id que a cloud devolve ("consistencia", "feitos"…).
/// O setup A/B chega como "setupAB" e a frase gravada é `programa.setup_ab` (o catálogo só
/// usa minúsculas).
pub fn program_briefing(id: &str) -> Option<&'static str> {
    let id = if id == "setupAB" { "setup_ab" } else { id };
    PROGRAMA
        .iter()
        .find(|(_, p)| p.strip_prefix("programa.") == Some(id))
        .map(|(t, _)| *t)
}

fn fixed(text: &str) -> Option<&'static str> {
    FIXED.iter().find(|(t, _)| *t == text).map(|(_, id)| *id)
}

/// "Chuva dentro de 5 minutos." → `rain.in.5` (`conditions`).
fn rain_in(text: &str) -> Option<String> {
    if text == "Chuva dentro de 1 minuto." {
        return Some("rain.in.1".into());
    }
    let n = number(
        text.strip_prefix("Chuva dentro de ")?
            .strip_suffix(" minutos.")?,
    )?;
    (n > 1).then(|| format!("rain.in.{n}"))
}

/// Cansaço (`fatigue::fatigue_call`): "Nas últimas 5 voltas os tempos estão a variar mais
/// 1,4 segundos do que antes. Que tal 5 minutos de pausa e água?" → `fatigue.last5`,
/// `fatigue.var.14`, `fatigue.break`. Sem número ([`crate::fatigue::IRREGULAR`]):
/// `fatigue.irregular`, `fatigue.break`.
fn fatigue(text: &str) -> Option<Vec<String>> {
    if text == crate::fatigue::IRREGULAR {
        return Some(vec!["fatigue.irregular".into(), "fatigue.break".into()]);
    }
    if text == crate::fatigue::OFF_TRACK {
        return Some(vec!["fatigue.off_track".into(), "fatigue.break".into()]);
    }
    let v = text
        .strip_prefix("Nas últimas 5 voltas os tempos estão a variar mais ")?
        .strip_suffix(" segundos do que antes. Que tal 5 minutos de pausa e água?")?;
    let (s, d) = v.split_once(',')?;
    if d.len() != 1 {
        return None;
    }
    let tenths = number(s)?.checked_mul(10)?.checked_add(number(d)?)?;
    Some(vec![
        "fatigue.last5".into(),
        format!("fatigue.var.{tenths}"),
        "fatigue.break".into(),
    ])
}

/// Frases do plano de corrida em pista ([`crate::race_follow`]), cada uma um pedaço gravado.
const PLAN: [(&str, &str); 4] = [
    (crate::race_follow::WINDOW_OPEN, "plan.pit_window_open"),
    (crate::race_follow::WINDOW_LAST, "plan.pit_window_last"),
    (crate::race_follow::SC_PIT, "plan.sc_pit"),
    (crate::race_follow::RAIN_INTERS, "plan.rain_inters"),
];

/// Os pedaços que o catálogo de cada língua tem de gravar (`agent/voice/catalog/`).
/// Fora disto, a frase vai inteira para a voz gerada na hora (e não para a lista de
/// pedaços a gravar).
pub fn in_catalog(id: &str) -> bool {
    let Some((family, n)) = id.rsplit_once('.') else {
        return false;
    };
    if matches!(
        id,
        "corner.lose_time"
            | "fatigue.last5"
            | "fatigue.irregular"
            | "fatigue.off_track"
            | "fatigue.break"
            | "duel.mate_gains"
    ) || FIXED.iter().any(|(_, f)| *f == id)
        || PLAN.iter().any(|(_, f)| *f == id)
        || crate::spotter::PHRASES.iter().any(|(_, f)| *f == id)
        || crate::steward::PHRASES.iter().any(|(_, f)| *f == id)
        || crate::tyres::PHRASES.iter().any(|(_, f)| *f == id)
        || crate::car_health::PHRASES.iter().any(|(_, f)| *f == id)
        || crate::stint::PHRASES.iter().any(|(_, f)| *f == id)
        || PROGRAMA.iter().any(|(_, f)| *f == id)
        || crate::target::PHRASES.iter().any(|(_, f)| *f == id)
        || matches!(id, "target.today" | "gap.start")
        || corrida::in_catalog(id)
    {
        return true;
    }
    let Ok(n) = n.parse::<u32>() else {
        return false;
    };
    let step = |lo: u32, hi: u32, s: u32| (lo..=hi).contains(&n) && n % s == 0;
    match family {
        "corner" | "corner.next" | "corner.end" => step(1, 30, 1),
        "brake.current" | "brake.last" | "brake.target" | "brake.near" | "brief.brake" => {
            matches!(n, 50 | 100 | 150 | 200)
        }
        "brake.later" | "brake.earlier" | "throttle.earlier" => step(5, 100, 5),
        "brief.brake.m" => step(10, 250, 10),
        "speed.carry" | "speed.insteadof" | "speed.apex" => step(40, 340, 5),
        "gear.do" | "gear.brief" => step(1, 8, 1),
        // Décimas de segundo (0,3 a 3,0 s), como em `fatigue::fatigue_call`.
        "fatigue.var" => step(3, 30, 1),
        // Duelo: décimas de 0,1 a 3,0 s (`duel::duel_call`).
        "duel.gain" => step(crate::duel::MIN_TENTHS, crate::duel::MAX_TENTHS, 1),
        // Voltas de combustível e distâncias em décimas (`stint`).
        "fuel.laps" => step(1, 60, 1),
        "gap.ahead" | "gap.behind" => step(1, 100, 1),
        "rain.in" => crate::conditions::MINUTOS_GRAVADOS.contains(&u8::try_from(n).unwrap_or(0)),
        // Temperatura da pista, a quem pergunta.
        "track.temp" => step(10, 60, 1),
        // Tempo de volta dito (volta-alvo): minutos 1 a 9, segundos 0 a 59, algarismos.
        "time.min" => step(1, 9, 1),
        "time.sec" => n <= 59,
        "time.dig" | "time.end" => n <= 9,
        // Resposta a "qual é a minha melhor volta?" (gravado com o resumo, #149).
        "summary.best_lap" => step(1, 120, 1),
        _ => false,
    }
}

/// "Curva 3: …" → `corner.3`; "A seguir, curva 3: …" → `corner.next.3`.
fn corner_prefix(text: &str) -> Option<(String, &str)> {
    let (kind, after) = if let Some(r) = text.strip_prefix("A seguir, curva ") {
        ("corner.next.", r)
    } else {
        ("corner.", text.strip_prefix("Curva ")?)
    };
    let (n, rest) = after.split_once(": ").or_else(|| after.split_once(':'))?;
    let n = number(n)?;
    Some((format!("{kind}{n}"), rest.trim()))
}

fn number(s: &str) -> Option<u32> {
    let s = s.trim();
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// Lê "<prefixo><número><sufixo>" e devolve o número.
fn between(s: &str, prefix: &str, suffix: &str) -> Option<u32> {
    number(s.strip_prefix(prefix)?.strip_suffix(suffix)?)
}

/// Ordinal da mudança ("3.ª") → 3.
fn gear(s: &str) -> Option<u32> {
    number(s.strip_suffix(".ª")?)
}

fn corner_body(rest: &str) -> Option<Vec<String>> {
    let one = |id: String| Some(vec![id]);
    if rest == "perdes tempo aqui, segue a linha da referência." {
        return one("corner.lose_time".into());
    }
    // Duelo (`duel::duel_call`): "o teu colega ganha-te 0,2 segundos."
    if let Some(v) = rest
        .strip_prefix(crate::duel::MATE_GAINS)
        .and_then(|r| r.strip_prefix(' '))
        .and_then(|r| r.strip_suffix(" segundos."))
        && let Some((s, d)) = v.split_once(',')
        && d.len() == 1
    {
        let tenths = number(s)?.checked_mul(10)?.checked_add(number(d)?)?;
        return Some(vec![
            "duel.mate_gains".into(),
            format!("duel.gain.{tenths}"),
        ]);
    }
    // As placas ainda não se dizem (ver `corners::message`): as frases estão gravadas, por usar.
    // Duas frases: placa onde travou + placa onde travar.
    for (start, id) in [
        ("estás a travar na placa dos ", "brake.current"),
        ("da última vez travaste na placa dos ", "brake.last"),
    ] {
        if let Some((a, b)) = rest.split_once(". Trava nos ")
            && let Some(a) = a.strip_prefix(start).and_then(number)
            && let Some(b) = b.strip_suffix('.').and_then(number)
        {
            return Some(vec![format!("{id}.{a}"), format!("brake.target.{b}")]);
        }
    }
    if let Some((x, b)) = rest.split_once(" metros mais tarde, perto da placa dos ")
        && let Some(x) = x.strip_prefix("trava ").and_then(number)
        && let Some(b) = b.strip_suffix('.').and_then(number)
    {
        return Some(vec![format!("brake.later.{x}"), format!("brake.near.{b}")]);
    }
    if let Some(x) = between(rest, "trava ", " metros mais tarde.") {
        return one(format!("brake.later.{x}"));
    }
    if let Some(x) = between(rest, "trava ", " metros mais cedo.") {
        return one(format!("brake.earlier.{x}"));
    }
    if let Some(x) = between(rest, "acelera a fundo ", " metros mais cedo.") {
        return one(format!("throttle.earlier.{x}"));
    }
    if let Some((t, m)) = rest.split_once(" km/h no meio em vez de ")
        && let Some(t) = t.strip_prefix("leva mais velocidade, ").and_then(number)
        && let Some(m) = m.strip_suffix('.').and_then(number)
    {
        return Some(vec![
            format!("speed.carry.{t}"),
            format!("speed.insteadof.{m}"),
        ]);
    }
    if let Some(g) = rest
        .strip_prefix("faz a curva em ")
        .and_then(|g| g.strip_suffix('.'))
        .and_then(gear)
    {
        return one(format!("gear.do.{g}"));
    }
    brief(rest)
}

/// Briefing: "em 3.ª, 125 km/h no meio." (a mudança é opcional; "trava nos 100," no início está
/// gravado, mas ainda não se diz).
fn brief(rest: &str) -> Option<Vec<String>> {
    let body = rest.strip_suffix(" km/h no meio.")?;
    let mut parts: Vec<&str> = body.split(", ").collect();
    let speed = number(parts.pop()?)?;
    let mut out = Vec::new();
    for p in parts {
        if let Some(b) = p.strip_prefix("trava nos ").and_then(number) {
            out.push(format!("brief.brake.{b}"));
        } else if let Some(m) = between(p, "trava a ", " metros") {
            out.push(format!("brief.brake.m.{m}"));
        } else {
            let g = p.strip_prefix("em ").and_then(gear)?;
            out.push(format!("gear.brief.{g}"));
        }
    }
    out.push(format!("speed.apex.{speed}"));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str) -> Vec<String> {
        pieces(text).unwrap_or_else(|| panic!("sem pedaços: {text}"))
    }

    #[test]
    fn how_long_a_phrase_takes_follows_the_voice_and_its_speed() {
        let r = Recorded::default().with_ms(|t| (t == "Box nesta volta.").then_some(1_200));
        assert_eq!(r.ms("Box nesta volta."), 1_200);
        // Sem medida: 65 ms por letra (letras, não bytes).
        assert_eq!(r.ms("À saída."), 8 * 65);
        assert_eq!(Recorded::default().ms("Box nesta volta."), 16 * 65);
        assert_eq!(r.ms(""), 0);
        // O treinador e o árbitro têm cópias: a velocidade é a mesma para os dois.
        let copia = r.clone();
        copia.set_rate(150);
        assert_eq!(r.ms("Box nesta volta."), 800);
        r.set_rate(80);
        assert_eq!(copia.ms("Box nesta volta."), 1_500);
        // Fora do que a voz faz.
        r.set_rate(255);
        assert_eq!(r.ms("Box nesta volta."), 800);
        r.set_rate(1);
        assert_eq!(r.ms("Box nesta volta."), 1_500);
        assert_eq!(
            Recorded::default().with_ms(|_| Some(u32::MAX)).ms("x"),
            u32::MAX
        );
    }

    #[test]
    fn asking_whether_a_phrase_can_be_said_does_not_count_as_a_silenced_one() {
        use std::sync::atomic::AtomicU32;
        let caladas = Arc::new(AtomicU32::new(0));
        let c = Arc::clone(&caladas);
        let r = Recorded::new(|t| t != "por gravar").on_missing(move || {
            c.fetch_add(1, Ordering::Relaxed);
        });
        let n = || caladas.load(Ordering::Relaxed);
        assert!(!r.can_say("por gravar") && r.can_say("gravada") && r.has("gravada"));
        assert_eq!(n(), 0);
        assert!(!r.has("por gravar") && !r.clone().has("por gravar"));
        assert_eq!(n(), 2);
    }

    #[test]
    fn braking_with_boards() {
        assert_eq!(
            p("Curva 1: estás a travar na placa dos 100. Trava nos 50."),
            ["corner.1", "brake.current.100", "brake.target.50"]
        );
        assert_eq!(
            p("A seguir, curva 4: da última vez travaste na placa dos 150. Trava nos 100."),
            ["corner.next.4", "brake.last.150", "brake.target.100"]
        );
        assert_eq!(
            p("Curva 9: trava 20 metros mais tarde, perto da placa dos 100."),
            ["corner.9", "brake.later.20", "brake.near.100"]
        );
        assert_eq!(
            p("Curva 2: trava 15 metros mais cedo."),
            ["corner.2", "brake.earlier.15"]
        );
    }

    #[test]
    fn speed_throttle_gear_and_line() {
        assert_eq!(
            p("Curva 7: leva mais velocidade, 125 km/h no meio em vez de 110."),
            ["corner.7", "speed.carry.125", "speed.insteadof.110"]
        );
        assert_eq!(
            p("Curva 3: acelera a fundo 15 metros mais cedo."),
            ["corner.3", "throttle.earlier.15"]
        );
        assert_eq!(
            p("Curva 12: faz a curva em 3.ª."),
            ["corner.12", "gear.do.3"]
        );
        assert_eq!(
            p("Curva 5: perdes tempo aqui, segue a linha da referência."),
            ["corner.5", "corner.lose_time"]
        );
    }

    #[test]
    fn briefings() {
        assert_eq!(
            p("Curva 1: trava nos 50, em 2.ª, 90 km/h no meio."),
            [
                "corner.1",
                "brief.brake.50",
                "gear.brief.2",
                "speed.apex.90"
            ]
        );
        assert_eq!(
            p("Curva 6: em 7.ª, 245 km/h no meio."),
            ["corner.6", "gear.brief.7", "speed.apex.245"]
        );
        assert_eq!(
            p("Curva 6: 245 km/h no meio."),
            ["corner.6", "speed.apex.245"]
        );
        assert_eq!(
            p("Curva 2: trava a 20 metros, em 4.ª, 160 km/h no meio."),
            [
                "corner.2",
                "brief.brake.m.20",
                "gear.brief.4",
                "speed.apex.160"
            ]
        );
    }

    /// Cada tipo de frase do engenheiro, com os números a percorrer o intervalo que se
    /// diz em corrida, dá pedaços do catálogo (`message` e `corner_brief` chamados à mão).
    #[test]
    fn every_engineer_phrase_maps_to_pieces() {
        use crate::corners::message;
        use crate::{Corner, Finding, corner_brief};
        let corner = |n: u8, v: f32, g: i8| Corner {
            number: n,
            apex_m: 1_050.0,
            min_speed_kmh: v,
            apex_gear: g,
            brake_m: 900.0,
            braked: true,
            throttle_m: 1_150.0,
            window_m: (800.0, 1_200.0),
        };
        let mut texts = Vec::new();
        let mut by_kind = std::collections::BTreeMap::<&str, usize>::new();
        let mut add = |kind: &'static str, t: String| {
            *by_kind.entry(kind).or_default() += 1;
            texts.push(t);
        };
        for n in [1u8, 7, 15, 30] {
            for v in (50..=330).step_by(7) {
                let v = v as f32 + 0.4;
                for g in 0i8..=8 {
                    add("briefing", corner_brief(&corner(n, v, g)));
                }
                let tgt = corner(n, v, 3);
                let mine = corner(n, v - 9.7, 3);
                add(
                    "velocidade",
                    message(&tgt, &mine, Some(&Finding::SlowApex { by_kmh: 9.7 })),
                );
            }
            for by in [5.0f32, 12.0, 37.0, 66.0, 98.0] {
                let c = corner(n, 100.0, 3);
                add(
                    "travar mais tarde",
                    message(&c, &c, Some(&Finding::BrakesEarly { by_m: by })),
                );
                add(
                    "travar mais cedo",
                    message(&c, &c, Some(&Finding::BrakesLate { by_m: by })),
                );
                add(
                    "acelerar",
                    message(&c, &c, Some(&Finding::LateThrottle { by_m: by })),
                );
            }
            for g in 1i8..=8 {
                let c = corner(n, 100.0, g);
                add(
                    "mudança",
                    message(
                        &c,
                        &c,
                        Some(&Finding::Gear {
                            target: g,
                            yours: g + 1,
                        }),
                    ),
                );
            }
            let c = corner(n, 100.0, 3);
            add("linha", message(&c, &c, None));
        }
        // Também ditas antes da curva, na volta seguinte.
        let before: Vec<String> = texts
            .iter()
            .filter(|t| !t.ends_with(" km/h no meio."))
            .map(|t| t.replacen("Curva ", "A seguir, curva ", 1))
            .collect();
        texts.extend(before);
        let mut ids = std::collections::BTreeSet::new();
        for t in &texts {
            ids.extend(pieces(t).unwrap_or_else(|| panic!("sem pedaços: {t}")));
        }
        // Nada de placas nem de distância até à curva, enquanto nenhuma pista tiver as posições
        // reais das placas (ver `corners::message`).
        for ate_a_curva in [
            "brake.current.",
            "brake.last.",
            "brake.target.",
            "brake.near.",
            "brief.brake.",
        ] {
            let ditas: Vec<_> = ids.iter().filter(|i| i.starts_with(ate_a_curva)).collect();
            assert!(ditas.is_empty(), "{ditas:?}");
        }
        // E está tudo gravado nas 4 línguas: o pedaço no manifesto e o `.ogg` no disco.
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
        for lingua in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
            let m = std::fs::read_to_string(voz.join(lingua).join("manifest.json")).unwrap();
            for id in &ids {
                assert!(m.contains(&format!("\"{id}\": {{")), "{id} em {lingua}");
                let som = voz.join(lingua).join(format!("{id}.ogg"));
                assert!(som.is_file(), "{}", som.display());
            }
        }
        // Cada tipo apareceu muitas vezes (não só "perdes tempo").
        for kind in [
            "briefing",
            "velocidade",
            "travar mais tarde",
            "travar mais cedo",
            "acelerar",
            "mudança",
            "linha",
        ] {
            assert!(
                by_kind.get(kind).copied().unwrap_or(0) >= 4,
                "{kind}: {by_kind:?}"
            );
        }
    }

    #[test]
    fn numbers_outside_the_catalog_go_to_the_generated_voice() {
        for t in [
            "Curva 31: trava 15 metros mais cedo.",
            "Curva 2: trava 105 metros mais tarde.",
            "Curva 2: leva mais velocidade, 35 km/h no meio em vez de 30.",
            "Curva 2: leva mais velocidade, 345 km/h no meio em vez de 340.",
            "Curva 2: leva mais velocidade, 162 km/h no meio em vez de 140.",
            "Curva 2: faz a curva em 9.ª.",
            "Curva 2: trava a 0 metros, 90 km/h no meio.",
            "Curva 2: estás a travar na placa dos 75. Trava nos 50.",
        ] {
            assert_eq!(pieces(t), None, "{t}");
        }
        assert!(in_catalog("corner.30") && !in_catalog("corner.0"));
        assert!(in_catalog("corner.lose_time") && !in_catalog("corner.lose"));
    }

    /// Cada resposta aos pedidos por voz dá um pedaço gravado (nada vai para a voz gerada).
    #[test]
    fn every_preference_reply_maps_to_a_piece() {
        use crate::prefs::{DriverPrefs, DrivingMode, PrefChange};
        let mut comandos: Vec<String> = [
            "diz-me antes da curva",
            "diz-me à saída da curva",
            "fala só nas retas",
            "fala comigo nas curvas também",
            "não fales nas curvas",
            "fala mais devagar",
            "fala mais depressa",
            "fala mais alto",
            "fala mais baixo",
            "fala menos",
            "quero mais detalhe",
            "não me fales dos pneus",
            "não me fales de energia nem de bandeiras",
            "não me fales das bandeiras",
            "volta a falar dos pneus",
        ]
        .map(String::from)
        .to_vec();
        comandos.extend(DrivingMode::ALL.map(|m| format!("modo {}", m.label().to_lowercase())));
        let mut vistas = 0;
        for c in &comandos {
            let mut p = DriverPrefs::default();
            p.apply_command("não me fales dos pneus"); // para "volta a falar" ter efeito
            match p.apply_command(c) {
                PrefChange::Applied(t) | PrefChange::Refused(t) => {
                    vistas += 1;
                    assert!(pieces(&t).is_some(), "{c} → {t}");
                }
                PrefChange::NotUnderstood => {}
            }
        }
        assert_eq!(
            vistas,
            comandos.len(),
            "todos os comandos têm de ser entendidos"
        );
        assert_eq!(p("Modo poupar pneus."), ["prefs.mode.poupar_pneus"]);
        assert_eq!(pieces("Modo inventado."), None);
    }

    /// As frases inteiras (`FIXED` e as do plano em pista, `PLAN`) estão gravadas em todas as
    /// línguas da biblioteca (o `manifest.json` de cada uma).
    #[test]
    fn fixed_pieces_are_recorded_in_every_language() {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
        for lingua in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
            let m = std::fs::read_to_string(voz.join(lingua).join("manifest.json"))
                .unwrap_or_else(|e| panic!("{lingua}: {e}"));
            let plan = PLAN.iter().map(|(_, id)| *id);
            let programa = PROGRAMA.iter().map(|(_, id)| *id);
            let alvo = crate::target::PHRASES
                .iter()
                .map(|(_, id)| *id)
                .chain(["target.today"]);
            for id in FIXED
                .iter()
                .map(|(_, id)| *id)
                .chain(plan)
                .chain(programa)
                .chain(alvo)
            {
                assert!(
                    m.contains(&format!("\"{id}\": {{")),
                    "{id} falta em {lingua}"
                );
            }
            // O tempo da volta-alvo (`target::pieces`).
            let tempos = (1..=9)
                .map(|n| format!("time.min.{n}"))
                .chain((0..=59).map(|n| format!("time.sec.{n}")))
                .chain((0..=9).flat_map(|n| [format!("time.dig.{n}"), format!("time.end.{n}")]))
                // A resposta a "qual é a minha melhor volta?" (`voice_request`).
                .chain((1..=120).map(|n| format!("summary.best_lap.{n}")))
                // Pneus, combustível e distâncias em corrida (`stint`).
                .chain(crate::stint::PHRASES.iter().map(|(_, id)| id.to_string()))
                .chain(["gap.start".to_string()])
                .chain((1..=60).map(|n| format!("fuel.laps.{n}")))
                .chain((1..=100).map(|n| format!("gap.ahead.{n}")))
                .chain((1..=100).map(|n| format!("gap.behind.{n}")));
            for id in tempos {
                assert!(
                    m.contains(&format!("\"{id}\": {{")),
                    "{id} falta em {lingua}"
                );
            }
        }
    }

    /// Os metros que um conselho pode dizer (5 a 100, ver `corners::MAX_GAP_ADVICE_M`) estão
    /// gravados em todas as línguas: o pedaço no manifesto e o `.ogg` no disco.
    #[test]
    fn metres_up_to_a_hundred_are_recorded_in_every_language() {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
        for lingua in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
            let m = std::fs::read_to_string(voz.join(lingua).join("manifest.json")).unwrap();
            for frase in [
                "trava N metros mais tarde.",
                "trava N metros mais cedo.",
                "acelera a fundo N metros mais cedo.",
            ] {
                for n in (5..=100).step_by(5) {
                    let texto = format!("Curva 1: {}", frase.replace('N', &n.to_string()));
                    for id in pieces(&texto).unwrap_or_else(|| panic!("{texto}")) {
                        assert!(m.contains(&format!("\"{id}\": {{")), "{id} em {lingua}");
                        let som = voz.join(lingua).join(format!("{id}.ogg"));
                        assert!(som.is_file(), "{}", som.display());
                    }
                }
            }
        }
    }

    #[test]
    fn advice_in_each_language() {
        use crate::Lingua;
        let m = "Curva 2: trava 20 metros mais tarde.";
        let ids = pieces(m).expect("conselho com pedaços");
        let todos = |id: &str| Some(format!("<{id}>"));
        let nenhum = |_: &str| None;
        // PT-PT: tal como está, mesmo sem biblioteca.
        assert_eq!(
            advice_in(m, Lingua::PtPt, true, &nenhum).as_deref(),
            Some(m)
        );
        // ES/EN: os textos gravados, juntos; sem eles, nada.
        let es = advice_in(m, Lingua::EsEs, false, &todos).unwrap();
        assert_eq!(es, format!("<{}>", ids.join("> <")));
        assert_eq!(advice_in(m, Lingua::EnGb, false, &nenhum), None);
        // Falta o texto de um pedaço: nada em EN; o original em PT-BR.
        let falta_um = |id: &str| (id != ids[0]).then(|| "x".to_string());
        assert_eq!(advice_in(m, Lingua::EnGb, false, &falta_um), None);
        assert_eq!(
            advice_in(m, Lingua::PtBr, true, &falta_um).as_deref(),
            Some(m)
        );
        // Frase sem pedaços: idem.
        assert_eq!(advice_in("Frase solta.", Lingua::EsEs, false, &todos), None);
        assert_eq!(
            advice_in("Frase solta.", Lingua::PtBr, true, &todos).as_deref(),
            Some("Frase solta.")
        );
    }

    #[test]
    fn program_briefings_map_to_their_pieces() {
        for id in [
            "reconhecimento",
            "limites",
            "consistencia",
            "qualificacao",
            "simulacao",
            "pneus",
            "travagem",
            "chuva",
            "feitos",
        ] {
            let t = program_briefing(id).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(pieces(t).unwrap(), [format!("programa.{id}")]);
        }
        let t = program_briefing("setupAB").unwrap();
        assert_eq!(pieces(t).unwrap(), ["programa.setup_ab"]);
        assert_eq!(program_briefing("setup_ab"), Some(t));
        assert_eq!(program_briefing("inventado"), None);
        assert_eq!(program_briefing("programa.limites"), None);
    }

    #[test]
    fn race_plan_phrases_map_to_their_pieces() {
        for (t, id) in PLAN {
            assert_eq!(pieces(t).unwrap(), [id]);
        }
    }

    #[test]
    fn irregular_fatigue_phrase_maps_to_pieces() {
        assert_eq!(
            pieces(crate::fatigue::IRREGULAR).unwrap(),
            ["fatigue.irregular", "fatigue.break"]
        );
        assert_eq!(
            pieces(crate::fatigue::OFF_TRACK).unwrap(),
            ["fatigue.off_track", "fatigue.break"]
        );
    }

    #[test]
    fn fatigue_phrase_maps_to_pieces() {
        use crate::testlaps::{make_lap, track};
        assert_eq!(
            p(
                "Nas últimas 5 voltas os tempos estão a variar mais 1,4 segundos do que antes. Que tal 5 minutos de pausa e água?"
            ),
            ["fatigue.last5", "fatigue.var.14", "fatigue.break"]
        );
        // A frase que o engenheiro diz mesmo, em todo o intervalo, dá sempre pedaços.
        for extra in [0_u32, 1_000, 4_000] {
            let times = [
                90_000,
                90_100,
                89_950,
                90_050,
                90_000,
                90_000,
                90_400 + extra / 2,
                94_800,
                96_000 - extra / 4,
                90_000,
            ];
            let laps: Vec<_> = times
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    let mut l = make_lap(i as u8 + 1, &track());
                    l.time_ms = t;
                    l
                })
                .collect();
            if let Some(f) = crate::fatigue::fatigue_call(&laps.iter().collect::<Vec<_>>()) {
                assert!(pieces(&f).is_some(), "{f}");
            }
        }
        for t in [
            "Nas últimas 5 voltas os tempos estão a variar mais 0,2 segundos do que antes. Que tal 5 minutos de pausa e água?",
            "Nas últimas 5 voltas os tempos estão a variar mais 3,1 segundos do que antes. Que tal 5 minutos de pausa e água?",
            "Nas últimas 5 voltas os tempos estão a variar mais 1,45 segundos do que antes. Que tal 5 minutos de pausa e água?",
        ] {
            assert_eq!(pieces(t), None, "{t}");
        }
        for v in 3..=30 {
            assert!(in_catalog(&format!("fatigue.var.{v}")));
        }
    }

    #[test]
    fn unknown_phrases_have_no_pieces() {
        for t in [
            "",
            "Olá.",
            "Curva x: trava nos 50.",
            "Curva 1: trava nos -50, 90 km/h no meio.",
            "Curva 1: estás a travar na placa dos 100. Trava já.",
            "Curva 1: algo novo que ainda não foi gravado.",
        ] {
            assert_eq!(pieces(t), None, "{t}");
        }
    }
}
