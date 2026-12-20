//! Regra das atualizações da app (decidido; ver `.claude/skills/release-windows`).
//!
//! - **Nunca atualiza sozinha:** quando há uma versão nova, **avisa** ("Há uma versão nova
//!   do LapsMate: o que mudou… [Atualizar agora] [Mais tarde]").
//! - **Nunca durante o jogo:** com uma sessão ativa (telemetria a chegar) não mostra o aviso
//!   nem instala; guarda-o para quando o jogo parar ou a app abrir.
//! - "Mais tarde" adia o aviso (volta a aparecer depois); uma versão marcada como correção
//!   de segurança obrigatória continua a ser só com o jogo parado e com aviso.
//!
//! Aqui fica só a decisão (sem rede nem instalação), para se testar sem o updater.

use std::cmp::Ordering;
use std::time::Duration;

/// Versão `MAIOR.MENOR.CORREÇÃO` (o resto, como `-beta.1`, conta como pré-versão).
#[derive(Debug, Clone)]
pub struct Version {
    pub parts: [u32; 3],
    /// Pré-versão (`beta.2` em `1.0.0-beta.2`); vazio numa versão final.
    pub pre: Vec<String>,
}

/// Compara pré-versões como no semver: partes numéricas por número, as outras por texto.
fn cmp_pre(a: &[String], b: &[String]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    for (x, y) in a.iter().zip(b) {
        let num = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
        let o = match (num(x), num(y)) {
            // Sem zeros à esquerda: mais dígitos é maior; com os mesmos, compara o texto.
            (true, true) => x.len().cmp(&y.len()).then_with(|| x.cmp(y)),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    a.len().cmp(&b.len())
}

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        // O texto vem da rede: só semver estrito e curto.
        let s = s.trim();
        if s.len() > MAX_VERSION_LEN {
            return None;
        }
        let s = s.strip_prefix('v').unwrap_or(s);
        // O que vem depois de `+` (build) não conta, mas tem de ser válido.
        let (s, build) = match s.split_once('+') {
            Some((v, b)) => (v, Some(b)),
            None => (s, None),
        };
        if let Some(b) = build
            && !b.split('.').all(valid_ident)
        {
            return None;
        }
        let (core, pre) = match s.split_once('-') {
            Some((c, rest)) => {
                let pre: Vec<String> = rest.split('.').map(str::to_string).collect();
                if !pre.iter().all(|p| valid_ident(p) && !leading_zero(p)) {
                    return None;
                }
                (c, pre)
            }
            None => (s, Vec::new()),
        };
        let mut it = core.split('.');
        let mut parts = [0u32; 3];
        for p in &mut parts {
            let t = it.next()?;
            if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) || leading_zero(t) {
                return None;
            }
            *p = t.parse().ok()?;
        }
        if it.next().is_some() {
            return None;
        }
        Some(Self { parts, pre })
    }
}

/// Comprimento máximo do texto de uma versão.
const MAX_VERSION_LEN: usize = 64;

/// Identificador semver: não vazio, só `[0-9A-Za-z-]`.
fn valid_ident(p: &str) -> bool {
    !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Número com zero à esquerda (`01`), proibido no semver.
fn leading_zero(p: &str) -> bool {
    p.len() > 1 && p.starts_with('0') && p.bytes().all(|b| b.is_ascii_digit())
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        // A versão final vem depois da pré-versão com o mesmo número.
        self.parts
            .cmp(&other.parts)
            .then_with(|| cmp_pre(&self.pre, &other.pre))
    }
}

/// O que o servidor diz que há.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Available {
    pub version: String,
    /// O que mudou, em linguagem simples (vem de `docs/novidades/`).
    pub notes: String,
    /// Correção de segurança crítica: o aviso não deixa adiar por muito tempo.
    pub security: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Nada a fazer (já está na versão mais recente, ou a resposta não serve).
    Nothing,
    /// Há uma versão nova, mas o piloto está a jogar: guardar para depois.
    HoldWhilePlaying,
    /// O piloto pediu para lembrar mais tarde e ainda não passou o tempo.
    Snoozed,
    /// Mostrar o aviso com o que mudou e os botões [Atualizar agora] [Mais tarde].
    Ask {
        version: String,
        notes: String,
        security: bool,
    },
}

/// Quanto tempo "Mais tarde" adia o aviso (uma correção de segurança adia menos).
pub const SNOOZE: Duration = Duration::from_secs(24 * 3600);
pub const SNOOZE_SECURITY: Duration = Duration::from_secs(3600);

/// Decide o que fazer com uma versão disponível.
/// - `current`: versão instalada;
/// - `playing`: há telemetria a chegar (sessão de jogo ativa);
/// - `snoozed_for`: há quanto tempo o piloto carregou em "Mais tarde" (se carregou).
pub fn decide(
    current: &str,
    available: Option<&Available>,
    playing: bool,
    snoozed_for: Option<Duration>,
) -> Decision {
    let Some(a) = available else {
        return Decision::Nothing;
    };
    let (Some(cur), Some(new)) = (Version::parse(current), Version::parse(&a.version)) else {
        return Decision::Nothing;
    };
    // Nunca oferece pré-versões a quem está numa versão final, nem versões mais antigas.
    if new <= cur || (!new.pre.is_empty() && cur.pre.is_empty()) {
        return Decision::Nothing;
    }
    if playing {
        return Decision::HoldWhilePlaying;
    }
    let wait = if a.security { SNOOZE_SECURITY } else { SNOOZE };
    if snoozed_for.is_some_and(|t| t < wait) {
        return Decision::Snoozed;
    }
    Decision::Ask {
        version: a.version.clone(),
        notes: a.notes.chars().take(2_000).collect(),
        security: a.security,
    }
}

/// Pode instalar agora? Só se o piloto carregou em "Atualizar agora" e não está a jogar.
pub fn may_install(user_confirmed: bool, playing: bool) -> bool {
    user_confirmed && !playing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avail(v: &str, security: bool) -> Available {
        Available {
            version: v.into(),
            notes: "Engenheiro: agora diz-te onde travar pelas placas.".into(),
            security,
        }
    }

    #[test]
    fn versions_compare_like_semver() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("1.0.0") > v("1.0.0-beta.2"));
        assert!(v("v1.10.0") > v("1.9.3"));
        assert_eq!(v("1.2.3+build5"), v("1.2.3"));
        assert!(v("1.0.0-beta.10") > v("1.0.0-beta.2"));
        assert!(v("1.0.0-rc.1") > v("1.0.0-beta.9"));
        for bad in ["", "1", "1.2", "1.2.3.4", "a.b.c", "1.-2.3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn never_during_a_game_and_always_asks() {
        let a = avail("0.2.0", false);
        assert_eq!(
            decide("0.1.0", Some(&a), true, None),
            Decision::HoldWhilePlaying
        );
        assert!(matches!(
            decide("0.1.0", Some(&a), false, None),
            Decision::Ask { .. }
        ));
        assert!(!may_install(false, false), "nunca sem o piloto confirmar");
        assert!(!may_install(true, true), "nunca durante o jogo");
        assert!(may_install(true, false));
    }

    #[test]
    fn later_snoozes_and_security_comes_back_sooner() {
        let a = avail("0.2.0", false);
        let hour = Duration::from_secs(3600);
        assert_eq!(
            decide("0.1.0", Some(&a), false, Some(hour)),
            Decision::Snoozed
        );
        assert!(matches!(
            decide("0.1.0", Some(&a), false, Some(25 * hour)),
            Decision::Ask { .. }
        ));
        let s = avail("0.2.0", true);
        assert!(matches!(
            decide("0.1.0", Some(&s), false, Some(2 * hour)),
            Decision::Ask { security: true, .. }
        ));
        // Mesmo de segurança: nunca durante o jogo.
        assert_eq!(
            decide("0.1.0", Some(&s), true, None),
            Decision::HoldWhilePlaying
        );
    }

    #[test]
    fn nothing_for_same_older_bad_or_prerelease() {
        for v in ["0.1.0", "0.0.9", "lixo", "0.2.0-beta.1"] {
            assert_eq!(
                decide("0.1.0", Some(&avail(v, false)), false, None),
                Decision::Nothing,
                "{v}"
            );
        }
        assert_eq!(decide("0.1.0", None, false, None), Decision::Nothing);
        // Quem já está numa pré-versão recebe a seguinte.
        assert!(matches!(
            decide(
                "0.2.0-beta.1",
                Some(&avail("0.2.0-beta.2", false)),
                false,
                None
            ),
            Decision::Ask { .. }
        ));
    }

    /// Revisão: pré-versões só com `[0-9A-Za-z-]`, sem partes vazias e com tamanho
    /// limitado (o texto vem da rede e vai para o aviso); sem zeros à esquerda.
    #[test]
    fn rejects_invalid_semver() {
        let accepted: Vec<&str> = [
            "1.0.0-beta..1",
            "1.0.0-<img src=x onerror=alert(1)>",
            "01.2.3",
            "vv1.2.3",
        ]
        .into_iter()
        .filter(|bad| Version::parse(bad).is_some())
        .collect();
        assert!(accepted.is_empty(), "aceites: {accepted:?}");
        let long = format!("1.0.0-{}", "a".repeat(10_000));
        assert_eq!(Version::parse(&long), None, "pré-versão enorme");
    }

    /// Revisão: `Eq` tem de concordar com `Ord`.
    #[test]
    fn eq_agrees_with_ord() {
        let a = Version::parse("1.0.0-1").unwrap();
        let b = Version::parse("1.0.0-01");
        if let Some(b) = b {
            assert_eq!(a.cmp(&b) == Ordering::Equal, a == b);
        }
    }
}
