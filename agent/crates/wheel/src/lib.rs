//! Botão do volante para falar, igual em todos os jogos (F1 25, iRacing, ACC…; PLANO §2). No
//! F1 25 há também a "UDP Action" do jogo, para quem a app não consiga ler o volante.
//!
//! Lê-se o volante (e caixas de botões) pela API oficial de HID do Windows
//! (`Windows.Devices.HumanInterfaceDevice`), **só para leitura**: o Windows dá os relatórios
//! do volante a todos os programas que os pedem, por isso o jogo continua a receber os
//! botões. Nunca se lê a memória do jogo nem se injeta nada. O Windows já interpreta cada
//! relatório: aqui só chega a lista de botões carregados (página HID 0x09, "Button", com o
//! número do botão).
//!
//! O piloto escolhe o botão carregando-o e largando-o (ver [`Learner`]): fica guardado o
//! volante (fabricante e modelo, [`DeviceKey`]) e o número do botão. Um botão preso (que
//! nunca larga) não conta.
//!
//! ⚠️ Escrito sem um volante: a confirmar no PC do Diogo que o Windows deixa abrir o volante a
//! uma app sem pacote (desktop) e que os relatórios chegam com o jogo em primeiro plano.

use std::collections::{BTreeSet, HashMap};

#[cfg(windows)]
mod hid;
#[cfg(windows)]
pub use hid::HidButtons;

/// Página HID dos botões ("Button Page", HID Usage Tables 1.5, §12).
pub const USAGE_PAGE_BUTTON: u16 = 0x09;
/// Página "Generic Desktop" e os tipos de aparelho que se abrem: joystick (0x04), comando
/// (0x05) e controlador multi-eixo (0x08). Os volantes e as caixas de botões dizem-se de um
/// destes três (HID Usage Tables 1.5, §4).
pub const USAGE_PAGE_GENERIC_DESKTOP: u16 = 0x01;
pub const DEVICE_USAGES: [u16; 3] = [0x04, 0x05, 0x08];

/// Identifica o volante entre arranques: fabricante e modelo USB (não o caminho do aparelho,
/// que muda com a porta USB). Dois volantes iguais ligados ao mesmo tempo contam como um.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceKey(String);

impl DeviceKey {
    pub fn from_ids(vendor_id: u16, product_id: u16) -> Self {
        Self(format!("{vendor_id:04x}:{product_id:04x}"))
    }

    /// Lê uma chave guardada (`vvvv:pppp`, hexadecimal). Outra coisa: `None`.
    pub fn parse(s: &str) -> Option<Self> {
        let (v, p) = s.split_once(':')?;
        let ok = |x: &str| x.len() == 4 && x.chars().all(|c| c.is_ascii_hexdigit());
        (ok(v) && ok(p)).then(|| Self(s.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// (fabricante, modelo)
    pub fn ids(&self) -> Option<(u16, u16)> {
        let (v, p) = self.0.split_once(':')?;
        Some((
            u16::from_str_radix(v, 16).ok()?,
            u16::from_str_radix(p, 16).ok()?,
        ))
    }
}

/// Um relatório de um volante: que botões estão carregados agora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub device: DeviceKey,
    /// Nome que o Windows dá ao aparelho (só para mostrar).
    pub name: String,
    pub pressed: BTreeSet<u16>,
}

/// O botão escolhido para falar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub device: DeviceKey,
    pub name: String,
    /// Número do botão no volante (1 = o primeiro, como no Windows).
    pub button: u16,
}

/// Escolher o botão: o primeiro botão que o piloto carrega **e larga** num volante. Não
/// depende de um relatório "antes" (um volante já aberto só volta a mandar relatório quando
/// um botão muda): um botão preso (ex.: uma patilha encravada) nunca larga, por isso nunca
/// é escolhido.
#[derive(Debug, Default)]
pub struct Learner {
    seen: HashMap<DeviceKey, BTreeSet<u16>>,
}

impl Learner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_report(&mut self, r: &Report) -> Option<Choice> {
        let before = self.seen.entry(r.device.clone()).or_default();
        let released = before.difference(&r.pressed).next().copied();
        *before = r.pressed.clone();
        released.map(|button| Choice {
            device: r.device.clone(),
            name: r.name.clone(),
            button,
        })
    }
}

/// Segue o botão escolhido: diz quando passa a carregado ou a largado.
#[derive(Debug)]
pub struct Watcher {
    choice: Choice,
    down: bool,
}

impl Watcher {
    pub fn new(choice: Choice) -> Self {
        Self {
            choice,
            down: false,
        }
    }

    pub fn choice(&self) -> &Choice {
        &self.choice
    }

    pub fn is_down(&self) -> bool {
        self.down
    }

    /// `Some(carregado)` quando o estado do botão muda.
    pub fn on_report(&mut self, r: &Report) -> Option<bool> {
        if r.device != self.choice.device {
            return None;
        }
        self.set(r.pressed.contains(&self.choice.button))
    }

    /// O volante desligou-se: um botão carregado conta como largado (o piloto não fica
    /// "a falar" para sempre).
    pub fn on_lost(&mut self, device: &DeviceKey) -> Option<bool> {
        if *device != self.choice.device {
            return None;
        }
        self.set(false)
    }

    fn set(&mut self, down: bool) -> Option<bool> {
        (down != self.down).then(|| {
            self.down = down;
            down
        })
    }
}

/// O que se lê dos volantes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Report(Report),
    /// O volante deixou de estar ligado.
    Lost(DeviceKey),
}

/// Sem Windows não há volante (os testes e o Linux): nunca encontra nenhum.
#[cfg(not(windows))]
#[derive(Debug, Default)]
pub struct HidButtons;

#[cfg(not(windows))]
impl HidButtons {
    pub fn new() -> Self {
        Self
    }

    /// Volantes abertos agora.
    pub fn devices(&self) -> Vec<(DeviceKey, String)> {
        Vec::new()
    }

    /// Procura volantes ligados ou desligados desde a última vez. Com `only`, abre só esse
    /// volante (e fecha os outros).
    pub fn rescan(&mut self, only: Option<&DeviceKey>) -> Vec<Input> {
        let _ = only;
        Vec::new()
    }

    /// Espera até `timeout` pelo próximo relatório.
    pub fn next(&mut self, timeout: std::time::Duration) -> Option<Input> {
        std::thread::sleep(timeout);
        None
    }

    /// Fecha todos os volantes (deixa de os ler).
    pub fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(p: u16) -> DeviceKey {
        DeviceKey::from_ids(0x046d, p)
    }

    fn rep(p: u16, pressed: &[u16]) -> Report {
        Report {
            device: key(p),
            name: format!("Volante {p}"),
            pressed: pressed.iter().copied().collect(),
        }
    }

    #[test]
    fn keys_are_vendor_and_product() {
        assert_eq!(key(0xc24f).as_str(), "046d:c24f");
        assert_eq!(key(0xc24f).ids(), Some((0x046d, 0xc24f)));
        assert_eq!(DeviceKey::parse("046D:C24F"), Some(key(0xc24f)));
        for mau in [
            "",
            "046d",
            "046d:c24",
            "xyzw:0000",
            "046d:c24f:1",
            "046d-c24f",
        ] {
            assert_eq!(DeviceKey::parse(mau), None, "{mau}");
        }
    }

    #[test]
    fn learns_the_first_button_pressed_and_released() {
        let mut l = Learner::new();
        // Um volante já aberto: o primeiro relatório que chega é a própria carga.
        assert_eq!(l.on_report(&rep(1, &[12])), None);
        // Outro volante com um botão preso: nunca larga, nunca conta.
        assert_eq!(l.on_report(&rep(2, &[3])), None);
        assert_eq!(l.on_report(&rep(2, &[3])), None);
        let c = l.on_report(&rep(1, &[])).expect("botão 12 largado");
        assert_eq!((c.device, c.button), (key(1), 12));
    }

    #[test]
    fn a_stuck_button_does_not_hide_the_one_pressed() {
        let mut l = Learner::new();
        l.on_report(&rep(1, &[7]));
        assert_eq!(l.on_report(&rep(1, &[4, 7])), None);
        assert_eq!(l.on_report(&rep(1, &[7])).map(|c| c.button), Some(4));
    }

    #[test]
    fn watcher_follows_only_the_chosen_button_and_device() {
        let mut w = Watcher::new(Choice {
            device: key(1),
            name: "Volante".into(),
            button: 5,
        });
        assert_eq!(w.on_report(&rep(1, &[2])), None, "outro botão");
        assert_eq!(w.on_report(&rep(2, &[5])), None, "outro volante");
        assert_eq!(w.on_report(&rep(1, &[2, 5])), Some(true));
        assert_eq!(w.on_report(&rep(1, &[5])), None, "continua carregado");
        assert!(w.is_down());
        assert_eq!(w.on_report(&rep(1, &[])), Some(false));
        assert_eq!(w.on_report(&rep(1, &[5])), Some(true));
        assert_eq!(w.on_lost(&key(2)), None);
        assert_eq!(w.on_lost(&key(1)), Some(false), "desligado = largado");
        assert_eq!(w.on_lost(&key(1)), None);
    }

    #[test]
    fn without_windows_there_is_no_wheel() {
        let mut h = HidButtons::new();
        assert!(h.devices().is_empty());
        assert!(h.rescan(None).is_empty());
        assert_eq!(h.next(std::time::Duration::from_millis(1)), None);
    }
}
