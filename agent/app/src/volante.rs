//! Botão do volante para falar no iRacing e no ACC (passos 5.1 e 5.2): lido diretamente do
//! volante pelo crate `drivingai-wheel` (HID do Windows, só leitura), numa thread própria.
//! No F1 25 o botão continua a chegar pela UDP Action (o pipeline ignora este).
//!
//! Sem botão escolhido não se abre nenhum volante (a thread fica à espera de uma ordem, sem
//! gastar CPU). Com botão, abre-se só esse volante; ao escolher, abrem-se todos durante
//! [`ESPERA_ESCOLHA`].

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_wheel::{Choice, DeviceKey, HidButtons, Input, Learner, Watcher};

/// Tempo para o piloto carregar no botão depois de "Escolher".
pub const ESPERA_ESCOLHA: Duration = Duration::from_secs(10);
/// De quanto em quanto tempo se procura o volante (ligado depois de a app abrir, ou
/// desligado e ligado outra vez).
const PROCURAR: Duration = Duration::from_secs(5);
/// Enquanto se escolhe, procura-se mais vezes (o piloto pode ligar o volante agora).
const PROCURAR_A_ESCOLHER: Duration = Duration::from_secs(2);
/// Espera máxima por um relatório antes de olhar outra vez para as ordens e o relógio.
const ESPERA: Duration = Duration::from_millis(200);

/// O botão como a janela o guarda e mostra.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BotaoVolante {
    /// Fabricante e modelo (`vvvv:pppp`).
    pub dispositivo: String,
    pub nome: String,
    pub botao: u16,
}

impl From<Choice> for BotaoVolante {
    fn from(c: Choice) -> Self {
        Self {
            dispositivo: c.device.as_str().to_string(),
            nome: c.name,
            botao: c.button,
        }
    }
}

impl BotaoVolante {
    fn escolha(&self) -> Option<Choice> {
        Some(Choice {
            device: DeviceKey::parse(&self.dispositivo)?,
            name: self.nome.clone(),
            button: self.botao,
        })
    }
}

enum Ordem {
    Usar(Option<Choice>),
    Escolher(Sender<Result<BotaoVolante, String>>),
}

/// A thread do volante. Largar isto pára-a.
pub struct Volante {
    ordens: Sender<Ordem>,
}

impl Volante {
    /// `ao_mudar(carregado)` é chamado quando o botão escolhido muda.
    pub fn arrancar(ao_mudar: impl Fn(bool) + Send + 'static) -> Self {
        let (ordens, rx) = mpsc::channel();
        thread::Builder::new()
            .name("volante".into())
            .spawn(move || correr(&rx, &ao_mudar))
            .ok();
        Self { ordens }
    }

    /// Passa a seguir este botão (`None`: nenhum; deixa de ler o volante). `Err` se o botão
    /// guardado não se perceber.
    pub fn usar(&self, b: Option<&BotaoVolante>) -> Result<(), String> {
        let escolha = match b {
            Some(b) => Some(b.escolha().ok_or("Botão do volante inválido.")?),
            None => None,
        };
        self.ordens
            .send(Ordem::Usar(escolha))
            .map_err(|_| "A leitura do volante parou.".to_string())
    }

    /// Espera que o piloto carregue num botão de um volante (até [`ESPERA_ESCOLHA`]). Não
    /// muda o botão em uso: quem chama decide (com [`Self::usar`]).
    pub fn escolher(&self) -> Result<BotaoVolante, String> {
        let (tx, rx) = mpsc::channel();
        self.ordens
            .send(Ordem::Escolher(tx))
            .map_err(|_| "A leitura do volante parou.".to_string())?;
        rx.recv_timeout(ESPERA_ESCOLHA + Duration::from_secs(5))
            .unwrap_or_else(|_| Err("A leitura do volante não respondeu.".into()))
    }
}

struct AEscolher {
    learner: Learner,
    ate: Instant,
    resposta: Sender<Result<BotaoVolante, String>>,
}

fn correr(rx: &Receiver<Ordem>, ao_mudar: &dyn Fn(bool)) {
    let mut hid = HidButtons::new();
    let mut watcher: Option<Watcher> = None;
    let mut escolher: Option<AEscolher> = None;
    let mut procurado: Option<Instant> = None;
    loop {
        // Sem nada para fazer: fecha o volante e espera por uma ordem.
        let ordem = if watcher.is_none() && escolher.is_none() {
            hid.close();
            procurado = None;
            match rx.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            }
        } else {
            match rx.try_recv() {
                Ok(o) => Some(o),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        };
        match ordem {
            Some(Ordem::Usar(c)) => {
                if watcher.as_ref().is_some_and(Watcher::is_down) {
                    ao_mudar(false);
                }
                watcher = c.map(Watcher::new);
                procurado = None;
            }
            Some(Ordem::Escolher(resposta)) => {
                if let Some(antiga) = escolher.take() {
                    let _ = antiga
                        .resposta
                        .send(Err("Escolha substituída por outra.".into()));
                }
                escolher = Some(AEscolher {
                    learner: Learner::new(),
                    ate: Instant::now() + ESPERA_ESCOLHA,
                    resposta,
                });
                procurado = None;
            }
            None => {}
        }
        // Procurar volantes: todos enquanto se escolhe; só o escolhido no resto do tempo.
        let cada = if escolher.is_some() {
            PROCURAR_A_ESCOLHER
        } else {
            PROCURAR
        };
        if procurado.is_none_or(|t| t.elapsed() >= cada) {
            procurado = Some(Instant::now());
            let so = if escolher.is_some() {
                None
            } else {
                watcher.as_ref().map(|w| &w.choice().device)
            };
            for i in hid.rescan(so) {
                tratar(&i, &mut watcher, &mut escolher, ao_mudar);
            }
        }
        if let Some(e) = escolher.as_ref()
            && Instant::now() >= e.ate
        {
            let msg = if hid.devices().is_empty() {
                "Não encontrei nenhum volante ligado."
            } else {
                "Não carregaste em nenhum botão a tempo."
            };
            let _ = e.resposta.send(Err(msg.into()));
            escolher = None;
            procurado = None;
        }
        if let Some(i) = hid.next(ESPERA) {
            tratar(&i, &mut watcher, &mut escolher, ao_mudar);
        }
    }
}

fn tratar(
    i: &Input,
    watcher: &mut Option<Watcher>,
    escolher: &mut Option<AEscolher>,
    ao_mudar: &dyn Fn(bool),
) {
    let mudou = match i {
        Input::Report(r) => {
            if let Some(e) = escolher.as_mut()
                && let Some(c) = e.learner.on_report(r)
            {
                let _ = e.resposta.send(Ok(c.into()));
                *escolher = None;
            }
            watcher.as_mut().and_then(|w| w.on_report(r))
        }
        Input::Lost(k) => watcher.as_mut().and_then(|w| w.on_lost(k)),
    };
    if let Some(down) = mudou {
        ao_mudar(down);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_button_is_read_back() {
        let b = BotaoVolante {
            dispositivo: "046d:c24f".into(),
            nome: "Volante".into(),
            botao: 7,
        };
        let c = b.escolha().unwrap();
        assert_eq!((c.device.as_str(), c.button), ("046d:c24f", 7));
        assert_eq!(BotaoVolante::from(c), b);
        let mau = BotaoVolante {
            dispositivo: "volante".into(),
            ..b
        };
        assert!(mau.escolha().is_none());
    }

    #[test]
    fn without_a_wheel_choosing_says_so() {
        let v = Volante::arrancar(|_| {});
        assert!(v.usar(None).is_ok());
        let t = Instant::now();
        let r = v.escolher();
        assert_eq!(r, Err("Não encontrei nenhum volante ligado.".into()));
        assert!(t.elapsed() >= ESPERA_ESCOLHA);
    }
}
