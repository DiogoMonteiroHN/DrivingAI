//! As frases do engenheiro em corrida que juntam pedaços já gravados, e o que cada frase da voz
//! manda o piloto fazer ([`Manda`]).
//!
//! Uma só tabela, do texto para os pedaços e para a marca. Quem escreve uma frase usa o texto da
//! tabela ([`com_numero`]) e não precisa de saber de pedaços nem de marcas: o árbitro lê a marca no
//! momento de dizer ([`crate::Arbiter::poll_at`]).
//!
//! ⚠️ Ninguém ouviu ainda estas junções nas 4 línguas. "Acelera com suavidade à saída.", "Menos
//! volante na entrada." e "Acelera um pouco mais tarde." foram gravadas como frases inteiras, não
//! como fim de outras.

use super::number;

/// O que uma frase manda o piloto fazer: diz quando se cala com carros à volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Manda {
    /// Informa, ou pede uma coisa geral que ele cumpre quando puder. Pode dizer-se sempre.
    #[default]
    Nada,
    /// Travar, acelerar, mudança, volante ou modo de energia: não com um carro ao lado.
    Conduzir,
    /// Levantar o pé: nem com um carro ao lado, nem com um logo atrás.
    LevantarOPe,
}

/// Uma linha da tabela: o texto (`{}` é o número da curva ou da volta), os pedaços gravados, com o
/// mesmo número, e o que a frase manda.
struct Frase(&'static str, &'static [&'static str], Manda);

pub const PERDESTE_MAIS: &str = "Onde perdeste mais tempo foi na curva {}.";
pub const IGUAL_A_REFERENCIA: &str = "Curva {}: muito bem, igual à referência.";
pub const BOA_TRAVAGEM: &str = "Boa travagem.";
pub const ISSO_MESMO: &str = "Isso mesmo.";
pub const BOA_VOLTA_MAS: &str = "Boa volta! Mas ainda há tempo na travagem da curva {}.";
pub const OVERTAKE: &str = "Overtake disponível.";
pub const OVERTAKE_A_SAIDA: &str = "Overtake disponível. Usa-o à saída da curva {}.";
pub const OVERTAKE_FECHADO: &str = "Overtake indisponível.";
pub const TEMPERATURA_DA_PISTA: &str = "Pista a {} graus.";
pub const MODO_MEDIO: &str = "Volta ao modo de energia médio.";
pub const GUARDA_ENERGIA: &str = "Guarda energia na reta para a saída da curva {}.";
pub const MODO_MAXIMO: &str = "Modo de energia máximo a partir da curva {}.";
pub const LEVANTA_O_PE: &str = "Levanta o pé antes da curva {}.";
pub const BATERIA_BAIXA: &str = "Bateria baixa, recupera energia.";
pub const BATERIA_CHEIA: &str = "Bateria cheia, podes gastar.";
pub const VOLTA_DE_SAIDA: &str = "Volta de saída, aquece os pneus.";
pub const PNEUS_BEM: &str = "Os pneus estão bem.";
pub const BOX_NESTA_VOLTA: &str = "Box nesta volta.";
pub const FICA_FORA: &str = "Fica fora.";
pub const PARAMOS_NA_VOLTA: &str = "Paramos na volta {}.";
pub const SEM_VOLTA_VALIDA: &str = "Ainda não tens nenhuma volta válida.";
pub const LONGE_DO_DA_FRENTE: &str = "Estás a mais de dez segundos do carro da frente.";
pub const LONGE_DO_DE_TRAS: &str = "Estás a mais de dez segundos do carro de trás.";
pub const VER_PAINEL: &str = "Tens os detalhes no painel.";
pub const PARAGEM_NO_JOGO: &str = "Entendido. A paragem pede-se no jogo.";
pub const BATERIA_A_MEIO: &str = "Bateria a meio.";
pub const SUAVE_A_SAIDA: &str = "A seguir, curva {}: acelera com suavidade à saída.";
pub const MENOS_VOLANTE: &str = "A seguir, curva {}: menos volante na entrada.";
pub const ACELERA_MAIS_TARDE: &str = "A seguir, curva {}: acelera um pouco mais tarde.";
pub const MAIS_VELOCIDADE: &str = "Curva {}: leva mais velocidade.";
pub const MAIS_VELOCIDADE_A_SEGUIR: &str = "A seguir, curva {}: leva mais velocidade.";

/// Combinações com todo o áudio gravado nas 4 línguas.
const FRASES: &[Frase] = &[
    Frase(
        PERDESTE_MAIS,
        &["summary.lost_most", "corner.end.{}"],
        Manda::Nada,
    ),
    Frase(
        IGUAL_A_REFERENCIA,
        &["corner.{}", "corner.good"],
        Manda::Nada,
    ),
    Frase(BOA_TRAVAGEM, &["praise.good_braking"], Manda::Nada),
    Frase(ISSO_MESMO, &["praise.thats_it"], Manda::Nada),
    Frase(
        BOA_VOLTA_MAS,
        &["praise.good_lap", "praise.more_in_braking", "corner.end.{}"],
        Manda::Nada,
    ),
    Frase(OVERTAKE, &["energy.overtake_available"], Manda::Conduzir),
    Frase(
        OVERTAKE_A_SAIDA,
        &[
            "energy.overtake_available",
            "energy.overtake_use_exit",
            "corner.end.{}",
        ],
        Manda::Conduzir,
    ),
    Frase(
        OVERTAKE_FECHADO,
        &["energy.overtake_unavailable"],
        Manda::Nada,
    ),
    Frase(TEMPERATURA_DA_PISTA, &["track.temp.{}"], Manda::Nada),
    Frase(MODO_MEDIO, &["energy.medium"], Manda::Conduzir),
    Frase(
        GUARDA_ENERGIA,
        &["energy.save_for", "corner.end.{}"],
        Manda::Conduzir,
    ),
    Frase(
        MODO_MAXIMO,
        &["energy.max_from", "corner.end.{}"],
        Manda::Conduzir,
    ),
    Frase(
        LEVANTA_O_PE,
        &["energy.harvest_before", "corner.end.{}"],
        Manda::LevantarOPe,
    ),
    Frase(BATERIA_BAIXA, &["energy.battery_low"], Manda::Nada),
    Frase(BATERIA_CHEIA, &["energy.battery_full"], Manda::Nada),
    Frase(VOLTA_DE_SAIDA, &["session.out_lap"], Manda::Nada),
    Frase(PNEUS_BEM, &["tyres.ok"], Manda::Nada),
    Frase(BOX_NESTA_VOLTA, &["pit.box_this_lap"], Manda::Nada),
    Frase(FICA_FORA, &["pit.stay_out"], Manda::Nada),
    Frase(PARAMOS_NA_VOLTA, &["pit.on_lap", "lap.end.{}"], Manda::Nada),
    Frase(SEM_VOLTA_VALIDA, &["voice.no_valid_lap"], Manda::Nada),
    Frase(
        LONGE_DO_DA_FRENTE,
        &["gap.start", "gap.ahead.many"],
        Manda::Nada,
    ),
    Frase(
        LONGE_DO_DE_TRAS,
        &["gap.start", "gap.behind.many"],
        Manda::Nada,
    ),
    Frase(VER_PAINEL, &["summary.see_panel"], Manda::Nada),
    Frase(PARAGEM_NO_JOGO, &["pit.ask_in_game"], Manda::Nada),
    Frase(BATERIA_A_MEIO, &["energy.battery_half"], Manda::Nada),
    Frase(
        SUAVE_A_SAIDA,
        &["corner.next.{}", "rain.smooth_throttle"],
        Manda::Conduzir,
    ),
    Frase(
        MENOS_VOLANTE,
        &["corner.next.{}", "limits.tip_less_steer"],
        Manda::Conduzir,
    ),
    Frase(
        ACELERA_MAIS_TARDE,
        &["corner.next.{}", "limits.tip_throttle_later"],
        Manda::Conduzir,
    ),
    Frase(
        MAIS_VELOCIDADE,
        &["corner.{}", "speed.more"],
        Manda::Conduzir,
    ),
    Frase(
        MAIS_VELOCIDADE_A_SEGUIR,
        &["corner.next.{}", "speed.more"],
        Manda::Conduzir,
    ),
];

pub const ASA_MAIS_UM: &str = "Asa da frente mais um.";
pub const ASA_MENOS_UM: &str = "Asa da frente menos um.";
pub const PASSAGEM_TARDE: &str = "Travaste tarde.";
pub const PASSAGEM_CEDO: &str = "Travaste cedo.";
pub const PASSAGEM_DEVAGAR: &str = "Passaste devagar.";
pub const PASSAGEM_ACELERADOR: &str = "Aceleraste tarde.";
pub const POUPA_MAIS: &str = "Assim não chegas ao fim. Poupa mais combustível.";
pub const COMBUSTIVEL_A_JUSTA: &str = "Tens combustível à justa.";
pub const PNEUS_NAO_AGUENTAM: &str = "Os pneus não aguentam até ao fim.";
pub const JA_PARASTE: &str = "Já paraste.";
pub const EM_PRIMEIRO: &str = "Vais em primeiro.";
pub const MAIS_DE_METADE: &str = "Ainda tens mais de metade da bateria.";
pub const MENOS_DE_METADE: &str = "Tens menos de metade da bateria.";

/// Escritas antes de haver áudio. O das duas da asa, que ainda ninguém diz, e o dos quatro fins de
/// [`passagem`] já está gravado nas 4 línguas; o que vem a seguir ainda está por gravar. Sem o pedaço na
/// biblioteca, [`super::Recorded`] diz que não e ninguém as ouve.
const POR_GRAVAR: &[Frase] = &[
    Frase(ASA_MAIS_UM, &["wing.front_more"], Manda::Nada),
    Frase(ASA_MENOS_UM, &["wing.front_less"], Manda::Nada),
    Frase(PASSAGEM_TARDE, &["pass.late"], Manda::Nada),
    Frase(PASSAGEM_CEDO, &["pass.early"], Manda::Nada),
    Frase(PASSAGEM_DEVAGAR, &["pass.slow"], Manda::Nada),
    Frase(PASSAGEM_ACELERADOR, &["pass.throttle"], Manda::Nada),
    Frase(POUPA_MAIS, &["fuel.still_short"], Manda::Nada),
    Frase(COMBUSTIVEL_A_JUSTA, &["fuel.just_enough"], Manda::Nada),
    Frase(PNEUS_NAO_AGUENTAM, &["tyres.not_to_end"], Manda::Nada),
    Frase(JA_PARASTE, &["pit.already"], Manda::Nada),
    Frase(EM_PRIMEIRO, &["gap.leading"], Manda::Nada),
    Frase(MAIS_DE_METADE, &["energy.above_half"], Manda::Nada),
    Frase(MENOS_DE_METADE, &["energy.below_half"], Manda::Nada),
];

/// "mais uma décima." a "mais nove décimas.", com o número por extenso como na gravação.
const DECIMAS: [&str; 9] = [
    "uma décima",
    "duas décimas",
    "três décimas",
    "quatro décimas",
    "cinco décimas",
    "seis décimas",
    "sete décimas",
    "oito décimas",
    "nove décimas",
];
/// Até que curva há gravação.
const CORNER_MAX: u32 = 30;

/// "A tua última volta foi de 1:23,456.": o tempo diz-se como na volta-alvo ([`crate::target`]).
const ULTIMA_VOLTA: &str = "A tua última volta foi de";
/// Até que volta há gravação ("volta sessenta.").
const LAP_END_MAX: u32 = 60;

/// Um texto da tabela com o número da curva ou da volta.
pub fn com_numero(modelo: &str, n: u8) -> String {
    modelo.replace("{}", &n.to_string())
}

/// "A tua última volta foi de 1:23,456.", ou `None` se o tempo não se puder dizer.
pub fn ultima_volta(time_ms: u32) -> Option<String> {
    let alvo = crate::target::target_call(time_ms)?;
    let tempo = alvo.strip_prefix(crate::target::TODAY)?;
    Some(format!("{ULTIMA_VOLTA}{tempo}"))
}

/// "Curva 8: mais três décimas. Travaste tarde." `causa` é um dos quatro fins; as décimas são de 1 a 9.
pub fn passagem(curva: u8, decimas: usize, causa: &str) -> String {
    let quanto = DECIMAS[decimas.clamp(1, DECIMAS.len()) - 1];
    format!("Curva {curva}: mais {quanto}. {causa}")
}

/// "Curva 8: mais três décimas.", quando não se vê a causa.
pub fn so_o_tempo(curva: u8, decimas: usize) -> String {
    let quanto = DECIMAS[decimas.clamp(1, DECIMAS.len()) - 1];
    format!("Curva {curva}: mais {quanto}.")
}

/// Os pedaços de uma [`passagem`], com ou sem a causa ([`so_o_tempo`]).
fn pedacos_da_passagem(text: &str) -> Option<Vec<String>> {
    let text = text.strip_prefix("Curva ")?;
    let (curva, resto) = [": mais ", ", mais "]
        .iter()
        .find_map(|sep| text.split_once(sep))?;
    let (quanto, causa) = match resto.split_once(". ") {
        Some((quanto, causa)) => (quanto, Some(causa)),
        None => (resto.strip_suffix('.')?, None),
    };
    let n = number(curva).filter(|n| !curva.starts_with('0') && (1..=CORNER_MAX).contains(n))?;
    let decimas = DECIMAS.iter().position(|d| *d == quanto)? + 1;
    let fim = match causa {
        Some(PASSAGEM_TARDE) => Some("pass.late"),
        Some(PASSAGEM_CEDO) => Some("pass.early"),
        Some(PASSAGEM_DEVAGAR) => Some("pass.slow"),
        Some(PASSAGEM_ACELERADOR) => Some("pass.throttle"),
        Some(_) => return None,
        None => None,
    };
    let mut ids = vec![format!("corner.{n}"), format!("delta.plus.{decimas}")];
    ids.extend(fim.map(String::from));
    Some(ids)
}

/// O número escrito em `text`, se for o texto `modelo` (`Some(None)`: não tem número). Depois do
/// número da curva tanto serve ":" como ",".
fn casa(text: &str, modelo: &str) -> Option<Option<u32>> {
    let Some((antes, depois)) = modelo.split_once("{}") else {
        return (text == modelo).then_some(None);
    };
    let resto = text.strip_prefix(antes)?;
    let n = match (resto.strip_suffix(depois), depois.strip_prefix(':')) {
        (Some(n), _) => n,
        (None, Some(d)) => resto.strip_suffix(d)?.strip_suffix(',')?,
        (None, None) => return None,
    };
    // Sem zeros à esquerda: o mesmo número escreve-se de uma só maneira.
    (!n.starts_with('0')).then_some(())?;
    number(n).map(Some)
}

/// A linha da tabela com este texto, e o número dele.
fn linha(text: &str) -> Option<(&'static Frase, Option<u32>)> {
    FRASES
        .iter()
        .chain(POR_GRAVAR)
        .find_map(|f| Some((f, casa(text, f.0)?)))
}

/// Os pedaços de uma frase desta tabela, ou `None` se não for uma delas.
pub fn pieces(text: &str) -> Option<Vec<String>> {
    if let Some(tempo) = text.strip_prefix(ULTIMA_VOLTA) {
        let mut out = crate::target::pieces(&format!("{}{tempo}", crate::target::TODAY))?;
        *out.first_mut()? = "voice.last_lap".into();
        return Some(out);
    }
    if let Some(ids) = pedacos_da_passagem(text) {
        return Some(ids);
    }
    let (f, n) = linha(text)?;
    let com = |id: &&str| match n {
        Some(n) => id.replace("{}", &n.to_string()),
        None => (*id).to_string(),
    };
    Some(f.1.iter().map(com).collect())
}

/// Os pedaços que só estas frases usam (os números das curvas são os de [`super::in_catalog`]).
pub fn in_catalog(id: &str) -> bool {
    id == "voice.last_lap"
        || FRASES
            .iter()
            .chain(POR_GRAVAR)
            .any(|f| f.1.contains(&id) && !id.contains("{}"))
        || id
            .strip_prefix("lap.end.")
            .and_then(number)
            .is_some_and(|n| (1..=LAP_END_MAX).contains(&n))
        || id
            .strip_prefix("delta.plus.")
            .and_then(number)
            .is_some_and(|n| (1..=DECIMAS.len() as u32).contains(&n))
}

/// O que esta frase manda o piloto fazer. As desta tabela têm-no na linha delas; as outras tiram-no
/// dos pedaços. De um conselho de curva sem pedaços (sem biblioteca de voz, lê-o o Windows) conta-se
/// que manda conduzir.
pub fn marca(text: &str) -> Manda {
    let text = text.trim();
    if let Some((f, _)) = linha(text) {
        return f.2;
    }
    match super::pieces(text) {
        Some(ids) => ids
            .iter()
            .filter_map(|id| marca_do_pedaco(id))
            .max()
            .unwrap_or_default(),
        None if text.starts_with("Curva ") || text.starts_with("A seguir, curva ") => {
            Manda::Conduzir
        }
        None => Manda::Nada,
    }
}

/// O que manda cada pedaço das frases que não são desta tabela. `None`: pedaço que ninguém
/// classificou (um teste percorre os manifestos e não deixa passar nenhum).
fn marca_do_pedaco(id: &str) -> Option<Manda> {
    let familia = match id.rsplit_once('.') {
        Some((f, n)) if number(n).is_some() => f,
        _ => id,
    };
    Some(match familia {
        "brake.current" | "brake.last" | "brake.target" | "brake.near" | "brake.later"
        | "brake.earlier" | "throttle.earlier" | "speed.carry" | "speed.insteadof" | "gear.do"
        | "corner.lose_time" | "brief.brake" | "brief.brake.m" | "gear.brief" | "speed.apex" => {
            Manda::Conduzir
        }
        // Pedidos gerais, para cumprir quando puder: não são para um sítio da pista.
        "mode.save_fuel" | "mode.save_tyres" | "tyres.rear_exit" | "tyres.hot" | "tyres.cold" => {
            Manda::Nada
        }
        // Segurança e regras: nunca se calam por causa de um carro. "Com esta chuva, trava mais
        // cedo." e "Evita as zebras e a linha pintada." são o aviso da chuva, não de uma curva.
        "rain.brake_earlier" | "rain.avoid_kerbs" | "rain.starting" | "rain.heavy"
        | "rain.drying" | "rain.in" | "limits.count" | "damage.front_wing" => Manda::Nada,
        "corner" | "corner.next" | "corner.end" | "gap.start" | "gap.ahead" | "gap.behind"
        | "fuel.laps" | "track.temp" | "tyres.worn" | "summary.best_lap" | "praise.good_lap" => {
            Manda::Nada
        }
        // O que uma curva custou é um facto: não pede nada.
        "delta.plus" | "pass.late" | "pass.early" | "pass.slow" | "pass.throttle" => Manda::Nada,
        f if [
            "spot.",
            "flag.",
            "penalty.",
            "plan.",
            "prefs.",
            "programa.",
            "fatigue.",
            "duel.",
            "target.",
            "time.",
        ]
        .iter()
        .any(|p| f.starts_with(p)) =>
        {
            Manda::Nada
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
