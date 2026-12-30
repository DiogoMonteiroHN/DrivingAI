//! Preferências do piloto: como e quando o engenheiro fala.
//!
//! O piloto manda no estilo (quando ouvir, quanto detalhe, de que temas) e a escolha fica
//! guardada na memória do perfil, como tudo o resto. O que é segurança ou regra (bandeiras,
//! penalizações, limites de pista, perigo na pista) não se pode desligar.

use std::collections::BTreeSet;

use crate::Lingua;
use crate::voice_request::desligar;

pub(crate) mod temas;

/// Quando dizer o conselho de uma curva.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CallTiming {
    /// Logo à saída da curva, sobre o que acabou de acontecer.
    #[default]
    AfterCorner,
    /// Na volta seguinte, antes de chegar à curva ("a seguir, curva 4: trava 15 metros mais cedo").
    BeforeCorner,
}

/// Quanto o engenheiro fala.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Detail {
    /// Só o essencial: no máximo um conselho por volta.
    Minimal,
    #[default]
    Normal,
    /// Mais conselhos e mais números.
    Full,
}

/// Modo de condução (PLANO §4.2): muda o que o engenheiro pede ao piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrivingMode {
    /// Volta no limite: todos os conselhos (o que o engenheiro fazia até aqui).
    #[default]
    Qualifying,
    /// Consistência: só os erros que custam mesmo tempo, menos conselhos por volta.
    Race,
    /// Sem patinar nem bloquear: nada de "trava mais tarde" nem "acelera mais cedo".
    SaveTyres,
    /// Levantar o pé e deixar correr: travar cedo e mudar cedo deixam de ser erros.
    SaveFuel,
    /// Ataque: como a qualificação (as linhas de ultrapassagem chegam com os dados dos
    /// outros carros).
    Attack,
    /// Defesa: como a corrida (proteger o interior chega com os dados dos outros carros).
    Defend,
}

impl DrivingMode {
    pub const ALL: [DrivingMode; 6] = [
        DrivingMode::Qualifying,
        DrivingMode::Race,
        DrivingMode::SaveTyres,
        DrivingMode::SaveFuel,
        DrivingMode::Attack,
        DrivingMode::Defend,
    ];

    /// Nome curto (janela, ecrã ao vivo, rádio).
    pub fn label(self) -> &'static str {
        match self {
            DrivingMode::Qualifying => "Qualificação",
            DrivingMode::Race => "Corrida",
            DrivingMode::SaveTyres => "Poupar pneus",
            DrivingMode::SaveFuel => "Poupar combustível",
            DrivingMode::Attack => "Atacar",
            DrivingMode::Defend => "Defender",
        }
    }

    /// Identificador estável (comandos da janela, perfil na cloud).
    pub fn id(self) -> &'static str {
        match self {
            DrivingMode::Qualifying => "qualificacao",
            DrivingMode::Race => "corrida",
            DrivingMode::SaveTyres => "poupar-pneus",
            DrivingMode::SaveFuel => "poupar-combustivel",
            DrivingMode::Attack => "atacar",
            DrivingMode::Defend => "defender",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Corrida, defesa e a poupar: o piloto tem mais em que pensar do que a volta perfeita.
    pub fn is_busy(self) -> bool {
        !matches!(self, DrivingMode::Qualifying | DrivingMode::Attack)
    }

    /// Este problema vale um conselho neste modo?
    pub fn wants(self, f: &crate::corners::Finding) -> bool {
        use crate::corners::Finding as F;
        match self {
            DrivingMode::Qualifying
            | DrivingMode::Attack
            | DrivingMode::Race
            | DrivingMode::Defend => true,
            // Pedir travagem mais tardia ou acelerar mais cedo gasta pneus.
            DrivingMode::SaveTyres => !matches!(f, F::BrakesEarly { .. } | F::LateThrottle { .. }),
            // Travar cedo (levantar e deixar correr) e mudar diferente fazem parte de poupar.
            DrivingMode::SaveFuel => !matches!(f, F::BrakesEarly { .. } | F::Gear { .. }),
        }
    }

    /// Perda mínima numa curva para valer um conselho (ms).
    pub fn min_loss_ms(self) -> f32 {
        match self {
            DrivingMode::Qualifying | DrivingMode::Attack => 0.0,
            // Em corrida, ganhos pequenos não valem o risco: só o que custa mesmo.
            DrivingMode::Race | DrivingMode::Defend => 150.0,
            DrivingMode::SaveTyres | DrivingMode::SaveFuel => 100.0,
        }
    }
}

/// Temas de conversa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Braking,
    CornerSpeed,
    Throttle,
    Gears,
    Energy,
    Tyres,
    Fuel,
    Gaps,
    /// Sugestões de pausa quando a condução fica irregular (PLANO §4.19).
    Fatigue,
    /// Segurança e regras: nunca se desliga.
    Safety,
    TrackLimits,
}

impl Topic {
    pub const ALL: [Topic; 11] = [
        Topic::Braking,
        Topic::CornerSpeed,
        Topic::Throttle,
        Topic::Gears,
        Topic::Energy,
        Topic::Tyres,
        Topic::Fuel,
        Topic::Gaps,
        Topic::Fatigue,
        Topic::Safety,
        Topic::TrackLimits,
    ];

    /// Temas que o piloto não pode silenciar.
    pub fn mandatory(self) -> bool {
        matches!(self, Topic::Safety | Topic::TrackLimits)
    }

    /// Identificador estável (ficheiro de preferências, perfil na cloud).
    pub fn id(self) -> &'static str {
        match self {
            Topic::Braking => "travagem",
            Topic::CornerSpeed => "velocidade-curva",
            Topic::Throttle => "acelerador",
            Topic::Gears => "mudancas",
            Topic::Energy => "energia",
            Topic::Tyres => "pneus",
            Topic::Fuel => "combustivel",
            Topic::Gaps => "diferencas",
            Topic::Fatigue => "cansaco",
            Topic::Safety => "seguranca",
            Topic::TrackLimits => "limites-pista",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }
}

/// Preferências guardadas no perfil do piloto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverPrefs {
    /// Em treino e qualificação.
    pub timing: CallTiming,
    /// O momento do conselho da prioridade do stint, em corrida. À saída, sai logo depois da curva,
    /// para a volta seguinte.
    pub race_timing: CallTiming,
    pub detail: Detail,
    pub mode: DrivingMode,
    /// `false` (por defeito): só fala nas retas e zonas calmas. `true`: também nas curvas.
    pub speak_in_corners: bool,
    muted: BTreeSet<Topic>,
    /// Velocidade da voz em % (80–150, ou seja 0,8× a 1,5×, como no PLANO) e volume em % (0–100).
    pub voice_rate_pct: u8,
    pub voice_volume_pct: u8,
}

impl Default for DriverPrefs {
    fn default() -> Self {
        Self {
            timing: CallTiming::default(),
            race_timing: CallTiming::BeforeCorner,
            detail: Detail::default(),
            mode: DrivingMode::default(),
            speak_in_corners: false,
            muted: BTreeSet::new(),
            voice_rate_pct: 100,
            voice_volume_pct: 80,
        }
    }
}

/// Resultado de um pedido do piloto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefChange {
    /// Aplicado; frase curta de confirmação para o rádio.
    Applied(String),
    /// Recusado (ex.: desligar avisos de segurança); frase a explicar.
    Refused(String),
    /// Não é um pedido de preferência.
    NotUnderstood,
}

/// Tamanho máximo do ficheiro de preferências (o resto ignora-se).
pub const MAX_PREFS_TEXT: usize = 4096;

impl DriverPrefs {
    /// Para guardar no PC (e, mais tarde, no perfil): linhas `chave=valor`. O modo de
    /// condução não vai (segue a sessão, a menos que o piloto o escolha nessa sessão).
    pub fn to_text(&self) -> String {
        let muted: Vec<&str> = self.muted.iter().map(|t| t.id()).collect();
        let when = |t: CallTiming| match t {
            CallTiming::AfterCorner => "depois",
            CallTiming::BeforeCorner => "antes",
        };
        format!(
            "versao=1\nquando={}\nquando_corrida={}\ndetalhe={}\ncurvas={}\ncalados={}\nvoz_velocidade={}\nvoz_volume={}\n",
            when(self.timing),
            when(self.race_timing),
            match self.detail {
                Detail::Minimal => "minimo",
                Detail::Normal => "normal",
                Detail::Full => "completo",
            },
            u8::from(self.speak_in_corners),
            muted.join(","),
            self.voice_rate_pct,
            self.voice_volume_pct,
        )
    }

    /// Lê o que [`Self::to_text`] escreveu. Parte do padrão e só aplica valores válidos
    /// (um ficheiro estragado ou de outra versão nunca impede a app de arrancar). Os temas
    /// de segurança nunca ficam calados.
    pub fn from_text(text: &str) -> Self {
        let mut p = Self::default();
        let text = match text.char_indices().nth(MAX_PREFS_TEXT) {
            Some((i, _)) => &text[..i],
            None => text,
        };
        for line in text.lines().take(32) {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                k @ ("quando" | "quando_corrida") => {
                    let t = match v {
                        "depois" => CallTiming::AfterCorner,
                        "antes" => CallTiming::BeforeCorner,
                        _ => continue,
                    };
                    if k == "quando" {
                        p.timing = t;
                    } else {
                        p.race_timing = t;
                    }
                }
                "detalhe" => match v {
                    "minimo" => p.detail = Detail::Minimal,
                    "normal" => p.detail = Detail::Normal,
                    "completo" => p.detail = Detail::Full,
                    _ => {}
                },
                "curvas" => match v {
                    "0" => p.speak_in_corners = false,
                    "1" => p.speak_in_corners = true,
                    _ => {}
                },
                "calados" => {
                    for t in v
                        .split(',')
                        .take(Topic::ALL.len())
                        .filter_map(Topic::from_id)
                    {
                        p.mute(t);
                    }
                }
                "voz_velocidade" => {
                    if let Ok(n) = v.parse::<u8>() {
                        p.voice_rate_pct = n.clamp(80, 150);
                    }
                }
                "voz_volume" => {
                    if let Ok(n) = v.parse::<u8>() {
                        p.voice_volume_pct = n.min(100);
                    }
                }
                _ => {}
            }
        }
        p
    }

    /// Máximo de conselhos de curva por volta, conforme o detalhe.
    /// (Numa sessão de corrida quem manda é o orçamento: [`crate::budget`].)
    pub fn max_corner_calls_per_lap(&self) -> usize {
        let n: usize = match self.detail {
            Detail::Minimal => 1,
            Detail::Normal => 2,
            Detail::Full => 4,
        };
        if self.mode.is_busy() {
            n.saturating_sub(1).max(1)
        } else {
            n
        }
    }

    pub fn is_muted(&self, t: Topic) -> bool {
        !t.mandatory() && self.muted.contains(&t)
    }

    pub fn mute(&mut self, t: Topic) -> bool {
        if t.mandatory() {
            return false;
        }
        self.muted.insert(t);
        true
    }

    pub fn unmute(&mut self, t: Topic) {
        self.muted.remove(&t);
    }

    pub fn muted(&self) -> impl Iterator<Item = Topic> + '_ {
        self.muted.iter().copied()
    }

    /// Entende pedidos simples ditos ao rádio (já convertidos em texto), em PT-PT/PT-BR.
    /// Os pedidos mais livres vão para a IA na cloud, que devolve uma destas alterações.
    /// Perguntas ("porque estou mais lento na curva 3?") não mudam nada: vão para o
    /// engenheiro responder.
    ///
    /// **Uma queixa nunca muda nada:** "os pneus não têm aderência" não cala os pneus (ver
    /// [`temas`]). Se vier com um pedido ("…, fala mais devagar"), só o pedido conta.
    pub fn apply_command(&mut self, text: &str) -> PrefChange {
        self.apply(text, false)
    }

    /// Como [`Self::apply_command`], pedido em corrida: "diz-me à saída" e "diz-me antes da curva"
    /// mudam o momento do conselho em corrida ([`Self::race_timing`]).
    pub fn apply_command_racing(&mut self, text: &str) -> PrefChange {
        self.apply(text, true)
    }

    fn set_timing(&mut self, t: CallTiming, racing: bool) {
        if racing {
            self.race_timing = t;
        } else {
            self.timing = t;
        }
    }

    fn apply(&mut self, text: &str, racing: bool) -> PrefChange {
        if text.trim_end().ends_with('?') {
            return PrefChange::NotUnderstood;
        }
        // "Não me fales dos pneus nem das bandeiras": cala os pneus e explica que as bandeiras
        // ficam.
        let calar = temas::calar(text, Lingua::PtPt);
        if !calar.is_empty() {
            for t in temas::ligar(text, Lingua::PtPt) {
                self.unmute(t);
            }
            return self.mute_all(&calar);
        }
        match temas::sem_queixas(text, Lingua::PtPt) {
            None => self.apply_request(text, racing),
            Some(partes) => partes
                .iter()
                .map(|p| self.apply_request(p, racing))
                .find(|r| *r != PrefChange::NotUnderstood)
                .unwrap_or(PrefChange::NotUnderstood),
        }
    }

    /// Cala os temas que se podem calar e diz o que fez.
    fn mute_all(&mut self, temas: &[Topic]) -> PrefChange {
        let calados = temas.iter().filter(|t| self.mute(**t)).count();
        if calados == 0 {
            PrefChange::Refused(
                "Isso não posso desligar: é segurança e regras. Digo só o essencial.".into(),
            )
        } else if calados < temas.len() {
            PrefChange::Applied(
                "Combinado, deixo de falar disso. Bandeiras, segurança e limites de pista continuo a avisar.".into(),
            )
        } else {
            PrefChange::Applied("Combinado, deixo de falar disso.".into())
        }
    }

    /// Um pedido, já sem queixas nem temas para calar.
    fn apply_request(&mut self, text: &str, racing: bool) -> PrefChange {
        let t = normalize(text);
        let words: Vec<&str> = t
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let has = |phrases: &[&str]| phrases.iter().any(|x| t.contains(x));
        let word = |ws: &[&str]| words.iter().any(|w| ws.contains(w));
        let negated = word(&["nao", "sem", "chega", "pare"]) || has(&["para de "]);
        let request = word(&[
            "diz", "dizes", "digas", "diga", "avisa", "avises", "avise", "fala", "fales", "fale",
            "prefiro", "quero", "podes", "pode",
        ]);

        // Modo de condução: "modo corrida", "vamos poupar pneus", "agora ataca". Negado
        // ("chega de poupar pneus") não muda nada e não silencia o tema dos pneus: pede-se
        // de novo, de forma clara.
        // "não te preocupes com os pneus, ataca": não é pedir para calar os pneus.
        let worry = words.iter().any(|w| w.starts_with("preocup"));
        // "ataca sem medo": o "sem" não nega a ordem.
        let negated_order = (negated && !worry)
            && !(words.contains(&"sem")
                && words.contains(&"medo")
                && !word(&["nao", "chega", "pare"]));
        // "Desliga o modo atacar, modo corrida": só conta o que ele quer.
        let resto = desligar::sem_o_modo_desligado(text, Lingua::PtPt).map(|r| normalize(&r));
        let mode = match &resto {
            Some(r) => mode_in(r, &r.split(' ').collect::<Vec<_>>()),
            None => mode_in(&t, &words),
        };
        if let Some(m) = mode {
            if negated_order || desligar::pergunta(text) {
                return PrefChange::NotUnderstood;
            }
            self.mode = m;
            return PrefChange::Applied(format!("Modo {}.", m.label().to_lowercase()));
        }

        // "Volta a falar dos pneus", "podes falar dos pneus outra vez".
        let ligar = temas::ligar(text, Lingua::PtPt);
        if !ligar.is_empty() {
            ligar.iter().for_each(|t| self.unmute(*t));
            return PrefChange::Applied("Combinado, volto a falar disso.".into());
        }

        if request && has(&["antes da curva", "antes de chegar", "antes da travagem"]) {
            self.set_timing(CallTiming::BeforeCorner, racing);
            return PrefChange::Applied("Entendido, digo-te antes de cada curva.".into());
        }
        if request
            && has(&[
                "depois da curva",
                "saida da curva",
                "na saida",
                "depois de passar",
            ])
        {
            self.set_timing(CallTiming::AfterCorner, racing);
            return PrefChange::Applied("Entendido, digo-te à saída da curva.".into());
        }

        // "fala/podes falar (comigo) (também) nas curvas" — o verbo de falar tem de estar
        // logo antes, para "onde perco tempo nas curvas" não mudar nada.
        if let Some(neg) = speak_where(&words, &["curvas", "curva"]) {
            self.speak_in_corners = !neg;
            return PrefChange::Applied(if neg {
                "Entendido, só falo nas retas.".into()
            } else {
                "Entendido, também falo nas curvas.".into()
            });
        }
        if has(&["so nas retas", "apenas nas retas"])
            && speak_where(&words, &["retas"]) == Some(false)
        {
            self.speak_in_corners = false;
            return PrefChange::Applied("Entendido, só falo nas retas.".into());
        }

        let voice = word(&["fala", "fale", "falas", "voz", "falar"]);
        if voice && word(&["devagar", "lento", "lenta", "calma"]) {
            self.voice_rate_pct = self.voice_rate_pct.saturating_sub(10).max(80);
            return PrefChange::Applied("Falo mais devagar.".into());
        }
        if voice && word(&["depressa", "rapido", "rapida"]) {
            self.voice_rate_pct = self.voice_rate_pct.saturating_add(10).min(150);
            return PrefChange::Applied("Falo mais depressa.".into());
        }
        let louder = (voice && word(&["alto"]))
            || has(&["aumenta o volume", "sobe o volume", "nao te ouco"]);
        let quieter = (voice && word(&["baixo"])) || has(&["baixa o volume", "diminui o volume"]);
        if louder {
            self.voice_volume_pct = self.voice_volume_pct.saturating_add(10).min(100);
            return PrefChange::Applied("Volume mais alto.".into());
        }
        if quieter {
            self.voice_volume_pct = self.voice_volume_pct.saturating_sub(10);
            return PrefChange::Applied("Volume mais baixo.".into());
        }

        if has(&[
            "fala menos",
            "menos conversa",
            "so o essencial",
            "menos avisos",
        ]) || (temas::pede_silencio(text, Lingua::PtPt)
            && has(&["fala mais", "fales mais", "falar mais"]))
        {
            self.detail = Detail::Minimal;
            return PrefChange::Applied("Só o essencial a partir de agora.".into());
        }
        if !negated
            && has(&[
                "mais detalhe",
                "fala mais",
                "mais informacao",
                "mais avisos",
            ])
        {
            self.detail = Detail::Full;
            return PrefChange::Applied("Dou-te mais detalhe.".into());
        }
        PrefChange::NotUnderstood
    }
}

/// Modo de condução pedido ao rádio (texto já normalizado, sem acentos, em palavras).
///
/// Só pedidos claros: "modo (de) corrida", "vamos poupar pneus", "agora ataca",
/// "segura a posição". Conversa de rádio ("o carro de trás está a atacar-me", "ele está a
/// poupar os pneus", "qual foi a minha volta rápida", "ataca a corda da curva 5",
/// "sai do modo ataque") não muda o modo.
fn mode_in(t: &str, words: &[&str]) -> Option<DrivingMode> {
    const QUESTION: [&str; 14] = [
        "qual", "quais", "quanto", "quantos", "como", "porque", "onde", "quando", "quem", "que",
        "sera", "devo", "devia", "deveria",
    ];
    if words.iter().any(|w| QUESTION.contains(w)) {
        return None;
    }
    let at = |i: usize| words.get(i).copied().unwrap_or("");
    // "modo (de|da|do) X" em qualquer sítio, menos "sai/esquece/acabou o modo X".
    if let Some(i) = words.iter().position(|w| *w == "modo") {
        let leaving = words[i.saturating_sub(3)..i].iter().any(|w| {
            [
                "sai", "sair", "esquece", "acabou", "acabar", "deixa", "larga",
            ]
            .contains(w)
        });
        if leaving {
            return None;
        }
        let mut j = i + 1;
        if matches!(at(j), "de" | "da" | "do") {
            j += 1;
        }
        let m = match at(j) {
            "qualificacao" | "quali" | "qualy" => Some(DrivingMode::Qualifying),
            "corrida" => Some(DrivingMode::Race),
            "ataque" | "atacar" => Some(DrivingMode::Attack),
            "defesa" | "defender" => Some(DrivingMode::Defend),
            "poupar" | "poupanca" | "gestao" => {
                let k = if at(j + 1) == "de" { j + 2 } else { j + 1 };
                save_target(at(k))
            }
            _ => None,
        };
        if m.is_some() {
            return m;
        }
    }
    if t.contains("lift and coast") {
        return Some(DrivingMode::SaveFuel);
    }
    // Poupar: imperativo ("poupa", "gere"), ou infinitivo depois de "vamos", "temos de",
    // "bora"… — não "está a poupar" (é sobre outro piloto) nem "devo poupar" (pergunta).
    const IMPERATIVE: [&str; 7] = [
        "poupa",
        "poupe",
        "poupem",
        "gere",
        "gira",
        "economiza",
        "economize",
    ];
    const INFINITIVE: [&str; 4] = ["poupar", "gerir", "economizar", "poupamos"];
    for (i, w) in words.iter().enumerate() {
        let asked = IMPERATIVE.contains(w)
            || (INFINITIVE.contains(w)
                && (*w == "poupamos"
                    || (i > 0
                        && ["vamos", "de", "bora", "agora", "toca"].contains(&words[i - 1]))));
        if !asked {
            continue;
        }
        let mut j = i + 1;
        if matches!(at(j), "me" | "bem") {
            j += 1;
        }
        if matches!(at(j), "os" | "o" | "a" | "as") {
            j += 1;
        }
        if let Some(m) = save_target(at(j)) {
            return Some(m);
        }
    }
    // Atacar/defender: ordem no início da frase ou de uma parte dela ("pronto, agora
    // ataca"), não dica sobre uma curva ("ataca a corda", "ataque na curva 3").
    const TIP: [&str; 13] = [
        "a", "o", "os", "as", "na", "no", "nas", "nos", "da", "do", "em", "pela", "pelo",
    ];
    const ATTACK: [&str; 4] = ["ataca", "atacar", "ataque", "atacamos"];
    const DEFEND: [&str; 4] = ["defende", "defender", "defendemos", "segura"];
    for (i, w) in words.iter().enumerate() {
        let kind = if ATTACK.contains(w) {
            DrivingMode::Attack
        } else if DEFEND.contains(w) {
            DrivingMode::Defend
        } else {
            continue;
        };
        let prev = if i == 0 { "" } else { words[i - 1] };
        let starts = matches!(
            prev,
            "" | "agora"
                | "vamos"
                | "ok"
                | "entao"
                | "pronto"
                | "bora"
                | "la"
                | "ao"
                | "e"
                | "pneus"
        );
        if !starts || matches!(at(i + 1), "me" | "te") {
            continue;
        }
        let next = at(i + 1);
        // "segura/defende a posição" é ordem; "defende o interior na curva 1" é dica.
        let about_position = matches!(at(i + 2), "posicao" | "lugar") && matches!(next, "a" | "o");
        if TIP.contains(&next) && !about_position {
            continue;
        }
        if *w == "segura" && !about_position {
            continue;
        }
        return Some(kind);
    }
    None
}

/// Pneus ou combustível, depois de um verbo de poupar.
fn save_target(w: &str) -> Option<DrivingMode> {
    match w {
        "pneus" | "pneu" | "borracha" => Some(DrivingMode::SaveTyres),
        "combustivel" | "gasolina" | "fuel" => Some(DrivingMode::SaveFuel),
        _ => None,
    }
}

/// Procura "fala(r)/fale(s) [comigo|me|so|apenas|tambem] (nas|na|durante a|a meio da) <onde>".
/// Devolve `Some(true)` se o verbo vem negado logo antes ("não fales…", "não me fales…"),
/// `Some(false)` se não, e `None` se a frase não é um pedido sobre onde falar.
fn speak_where(words: &[&str], places: &[&str]) -> Option<bool> {
    const VERB: [&str; 6] = ["fala", "fale", "falar", "fales", "falas", "falem"];
    const FILL: [&str; 9] = [
        "comigo", "me", "so", "apenas", "tambem", "a", "meio", "da", "durante",
    ];
    for (i, w) in words.iter().enumerate() {
        if !VERB.contains(w) {
            continue;
        }
        let mut j = i + 1;
        while j < words.len()
            && j <= i + 4
            && (FILL.contains(&words[j]) || words[j] == "nas" || words[j] == "na")
        {
            j += 1;
        }
        if j < words.len() && places.contains(&words[j]) && j > i + 1 {
            let neg = (i >= 1 && words[i - 1] == "nao")
                || (i >= 2 && words[i - 2] == "nao" && words[i - 1] == "me");
            return Some(neg);
        }
    }
    None
}

/// Minúsculas e sem acentos, para comparar frases ditas de formas diferentes.
fn normalize(s: &str) -> String {
    s.chars()
        .take(500)
        .flat_map(char::to_lowercase)
        .map(crate::voice_request::sem_acento)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_suggestions_can_be_muted_by_voice() {
        let mut p = DriverPrefs::default();
        p.apply_command("não me fales de pausas");
        assert!(p.is_muted(Topic::Fatigue));
        assert!(DriverPrefs::from_text(&p.to_text()).is_muted(Topic::Fatigue));
        // Desabafar não cala o aviso.
        let mut p = DriverPrefs::default();
        p.apply_command("chega, estou cansado");
        assert!(!p.is_muted(Topic::Fatigue));
    }

    #[test]
    fn prefs_survive_a_restart_and_bad_files_never_break_the_app() {
        let mut p = DriverPrefs {
            timing: CallTiming::BeforeCorner,
            race_timing: CallTiming::AfterCorner,
            detail: Detail::Full,
            speak_in_corners: true,
            voice_rate_pct: 120,
            voice_volume_pct: 55,
            mode: DrivingMode::Race,
            ..DriverPrefs::default()
        };
        p.mute(Topic::Gears);
        p.mute(Topic::Fuel);
        let lida = DriverPrefs::from_text(&p.to_text());
        // Tudo menos o modo (segue a sessão).
        assert_eq!(lida.mode, DrivingMode::default());
        assert_eq!(
            DriverPrefs {
                mode: p.mode,
                ..lida
            },
            p
        );
        // Estragado, vazio ou de outra versão: o padrão, sem pânico.
        assert_eq!(DriverPrefs::from_text(""), DriverPrefs::default());
        assert_eq!(
            DriverPrefs::from_text("\u{0}lixo\n==\n"),
            DriverPrefs::default()
        );
        let estranho = DriverPrefs::from_text(
            "voz_velocidade=999\nvoz_volume=250\ndetalhe=tudo\ncalados=seguranca,limites-pista,xyz,pneus\n",
        );
        // 999 não é um u8: a velocidade fica no padrão; 250 é, e o volume corta para 100.
        assert_eq!(
            estranho.voice_rate_pct,
            DriverPrefs::default().voice_rate_pct
        );
        assert_eq!(estranho.voice_volume_pct, 100);
        assert_eq!(estranho.detail, Detail::Normal);
        // Segurança e limites de pista nunca ficam calados.
        assert!(!estranho.is_muted(Topic::Safety));
        assert!(!estranho.is_muted(Topic::TrackLimits));
        assert!(estranho.is_muted(Topic::Tyres));
        // Ficheiro enorme: lê-se só o princípio, sem rebentar.
        let enorme = format!("voz_volume=10\n{}", "x".repeat(1_000_000));
        assert_eq!(DriverPrefs::from_text(&enorme).voice_volume_pct, 10);
        for t in Topic::ALL {
            assert_eq!(Topic::from_id(t.id()), Some(t));
        }
    }

    /// Em corrida o conselho vem antes da curva, até o piloto pedir outra coisa. O que ele pede num
    /// treino não muda a corrida; o que pede em corrida responde com a verdade.
    #[test]
    fn the_race_has_its_own_timing() {
        let mut p = DriverPrefs::default();
        assert_eq!(p.race_timing, CallTiming::BeforeCorner);
        p.apply_command("diz-me à saída da curva");
        assert_eq!(p.race_timing, CallTiming::BeforeCorner);
        assert!(matches!(
            p.apply_command_racing("diz-me à saída da curva"),
            PrefChange::Applied(_)
        ));
        assert_eq!(p.race_timing, CallTiming::AfterCorner);
        assert_eq!(DriverPrefs::from_text(&p.to_text()), p);
        p.apply_command_racing("diz-me antes da curva");
        assert_eq!(
            (p.race_timing, p.timing),
            (CallTiming::BeforeCorner, CallTiming::AfterCorner),
            "o de fora de corrida não muda"
        );
        // Os ficheiros de antes, e um valor que não existe: antes da curva.
        for t in [
            "quando=depois\n",
            "quando_corrida=nunca\n",
            "quando_corrida=\n",
        ] {
            assert_eq!(
                DriverPrefs::from_text(t).race_timing,
                CallTiming::BeforeCorner
            );
        }
        // O resto dos pedidos é igual em corrida.
        let mut q = p.clone();
        assert_eq!(
            p.apply_command("fala menos"),
            q.apply_command_racing("fala menos")
        );
        assert_eq!(p, q);
    }

    #[test]
    fn timing_by_voice() {
        let mut p = DriverPrefs::default();
        assert_eq!(p.timing, CallTiming::AfterCorner);
        assert!(matches!(
            p.apply_command("Prefiro que me digas ANTES da curva"),
            PrefChange::Applied(_)
        ));
        assert_eq!(p.timing, CallTiming::BeforeCorner);
        p.apply_command("diz-me à saída da curva");
        assert_eq!(p.timing, CallTiming::AfterCorner);
    }

    #[test]
    fn mute_and_unmute_topics() {
        let mut p = DriverPrefs::default();
        p.apply_command("não me fales dos pneus");
        assert!(p.is_muted(Topic::Tyres));
        p.apply_command("podes falar dos pneus outra vez");
        assert!(!p.is_muted(Topic::Tyres));
    }

    #[test]
    fn safety_and_track_limits_cannot_be_muted() {
        let mut p = DriverPrefs::default();
        assert!(matches!(
            p.apply_command("não me fales das bandeiras"),
            PrefChange::Refused(_)
        ));
        assert!(matches!(
            p.apply_command("não me digas nada dos limites de pista"),
            PrefChange::Refused(_)
        ));
        assert!(!p.mute(Topic::Safety));
        assert!(!p.is_muted(Topic::TrackLimits));
    }

    #[test]
    fn questions_and_unrelated_sentences_do_not_change_settings() {
        let mut p = DriverPrefs::default();
        let before = p.clone();
        for q in [
            "porque estou mais lento na curva 3?",
            "estou mais rápido que na volta anterior",
            "chega de conversa sobre isso",
            "a volta atrás foi melhor",
            "antes da curva 4 há um buraco",
        ] {
            p.apply_command(q);
        }
        assert!(!p.is_muted(Topic::Energy), "'conversa' não é 'ers'");
        assert_eq!(p.voice_rate_pct, before.voice_rate_pct);
        assert_eq!(p.timing, before.timing);
    }

    #[test]
    fn negation_wins_and_several_topics_at_once() {
        let mut p = DriverPrefs::default();
        p.apply_command("não quero saber dos pneus");
        assert!(p.is_muted(Topic::Tyres));
        p.apply_command("não fala mais dos pneus");
        assert_eq!(p.detail, Detail::Normal);
        let r = p.apply_command("não me fales de energia nem de bandeiras");
        assert!(p.is_muted(Topic::Energy));
        assert!(matches!(r, PrefChange::Applied(m) if m.contains("Bandeiras")));
        p.apply_command("volta a falar dos pneus");
        assert!(!p.is_muted(Topic::Tyres));
    }

    #[test]
    fn where_to_speak_is_the_drivers_choice() {
        let mut p = DriverPrefs::default();
        assert!(!p.speak_in_corners);
        p.apply_command("podes falar nas curvas");
        assert!(p.speak_in_corners);
        p.apply_command("não fales nas curvas");
        assert!(!p.speak_in_corners);
        p.apply_command("fala comigo nas curvas também");
        assert!(p.speak_in_corners);
        p.apply_command("fala só nas retas");
        assert!(!p.speak_in_corners);
    }

    #[test]
    fn rev_para_is_not_a_negation() {
        let mut p = DriverPrefs::default();
        p.apply_command("podes falar nas curvas para me ajudar");
        assert!(p.speak_in_corners);
    }

    #[test]
    fn rev_dont_talk_on_straights_is_not_only_straights() {
        let mut p = DriverPrefs {
            speak_in_corners: true,
            ..Default::default()
        };
        p.apply_command("não fales nas retas");
        assert!(p.speak_in_corners);
    }

    #[test]
    fn rev_info_request_without_question_mark() {
        let mut p = DriverPrefs::default();
        p.apply_command("diz-me onde perco tempo nas curvas");
        assert!(!p.speak_in_corners);
    }

    #[test]
    fn rev_complaint_does_not_switch_pref_off() {
        let mut p = DriverPrefs {
            speak_in_corners: true,
            ..Default::default()
        };
        p.apply_command("não tenho aderência nas curvas, diz-me o que fazer");
        assert!(p.speak_in_corners);
    }

    #[test]
    fn detail_and_voice() {
        let mut p = DriverPrefs::default();
        p.apply_command("fala menos");
        assert_eq!(p.max_corner_calls_per_lap(), 1);
        p.apply_command("quero mais detalhe");
        assert_eq!(p.max_corner_calls_per_lap(), 4);
        for _ in 0..20 {
            p.apply_command("fala mais devagar");
        }
        assert_eq!(p.voice_rate_pct, 80);
        for _ in 0..20 {
            p.apply_command("fala mais depressa");
        }
        assert_eq!(p.voice_rate_pct, 150);
        for _ in 0..20 {
            p.apply_command("fala mais alto");
        }
        assert_eq!(p.voice_volume_pct, 100);
        assert_eq!(p.apply_command("box box"), PrefChange::NotUnderstood);
    }

    #[test]
    fn driving_mode_by_radio_and_ids() {
        let mut p = DriverPrefs::default();
        assert_eq!(p.mode, DrivingMode::Qualifying);
        for (cmd, m) in [
            ("modo corrida", DrivingMode::Race),
            ("vamos poupar os pneus", DrivingMode::SaveTyres),
            ("temos de poupar combustível", DrivingMode::SaveFuel),
            ("agora ataca", DrivingMode::Attack),
            ("defende a posição", DrivingMode::Defend),
            ("modo qualificação", DrivingMode::Qualifying),
        ] {
            assert_eq!(
                p.apply_command(cmd),
                PrefChange::Applied(format!("Modo {}.", m.label().to_lowercase())),
                "{cmd}"
            );
            assert_eq!(p.mode, m, "{cmd}");
        }
        // "Não me fales dos pneus" silencia o tema, não muda o modo.
        p.apply_command("não me fales dos pneus");
        assert_eq!(p.mode, DrivingMode::Qualifying);
        assert!(p.is_muted(Topic::Tyres));
        for m in DrivingMode::ALL {
            assert_eq!(DrivingMode::from_id(m.id()), Some(m));
        }
        assert_eq!(DrivingMode::from_id("../x"), None);
        p.mode = DrivingMode::Race;
        assert_eq!(p.max_corner_calls_per_lap(), 1);
    }

    #[test]
    fn review7b_enough_saving_tyres_does_not_mute_tyres() {
        let mut p = DriverPrefs {
            mode: DrivingMode::SaveTyres,
            ..Default::default()
        };
        p.apply_command("chega de poupar pneus, ataca");
        assert!(!p.is_muted(Topic::Tyres), "deixou de falar dos pneus");
        let mut p = DriverPrefs::default();
        p.apply_command("não precisas de poupar os pneus");
        assert!(!p.is_muted(Topic::Tyres), "deixou de falar dos pneus");
    }

    #[test]
    fn review7b_radio_chatter_does_not_change_mode() {
        for cmd in [
            "o carro de trás está a atacar-me",
            "o ataque da travagem na curva três está mau",
            "qual foi a minha volta rápida",
            "poupa-me os avisos dos pneus",
        ] {
            let mut p = DriverPrefs {
                mode: DrivingMode::Race,
                ..Default::default()
            };
            p.apply_command(cmd);
            assert_eq!(p.mode, DrivingMode::Race, "{cmd}");
        }
    }
}

#[cfg(test)]
mod review7c_tests {
    use super::*;

    fn mode_after(start: DrivingMode, cmd: &str) -> DrivingMode {
        let mut p = DriverPrefs {
            mode: start,
            ..Default::default()
        };
        p.apply_command(cmd);
        p.mode
    }

    /// "modo de X" é a forma mais natural em PT-PT; o código antigo percebia-a.
    #[test]
    fn review7c_modo_de_x_is_understood() {
        assert_eq!(
            mode_after(DrivingMode::Qualifying, "muda para modo de corrida"),
            DrivingMode::Race
        );
        assert_eq!(
            mode_after(DrivingMode::Race, "modo de qualificação"),
            DrivingMode::Qualifying
        );
        assert_eq!(
            mode_after(DrivingMode::Race, "passa ao modo de ataque"),
            DrivingMode::Attack
        );
    }

    /// Sair de um modo não pode entrar nele.
    #[test]
    fn review7c_leaving_a_mode_does_not_enter_it() {
        for cmd in ["sai do modo ataque", "esquece o modo ataque"] {
            assert_ne!(
                mode_after(DrivingMode::Race, cmd),
                DrivingMode::Attack,
                "{cmd}"
            );
        }
    }

    /// Conversa sobre outros pilotos ou perguntas sem "?" (o reconhecimento de voz não
    /// põe pontuação) não mudam o modo.
    #[test]
    fn review7c_statements_and_questions_do_not_change_mode() {
        for cmd in [
            "ele está a poupar os pneus",
            "o da frente está a poupar pneus",
            "será que devo poupar os pneus",
            "o que é o modo de qualificação",
        ] {
            assert_eq!(
                mode_after(DrivingMode::Race, cmd),
                DrivingMode::Race,
                "{cmd}"
            );
        }
    }

    /// Regressão: o código anterior percebia "fuel" e "lift and coast".
    #[test]
    fn review7c_fuel_phrases_still_work() {
        for cmd in ["vamos poupar fuel", "faz lift and coast"] {
            assert_eq!(
                mode_after(DrivingMode::Race, cmd),
                DrivingMode::SaveFuel,
                "{cmd}"
            );
        }
    }

    /// "não te preocupes com os pneus, ataca" não pode silenciar os avisos dos pneus.
    #[test]
    fn review7c_dont_worry_about_tyres_does_not_mute_tyres() {
        let mut p = DriverPrefs::default();
        p.apply_command("não te preocupes com os pneus, ataca");
        assert!(!p.is_muted(Topic::Tyres));
    }
}
