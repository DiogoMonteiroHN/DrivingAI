//! Botão do volante para falar, igual em todos os jogos: lido diretamente do volante pelo
//! crate `drivingai-wheel` (HID do Windows, só leitura), numa thread própria. No F1 25 a UDP
//! Action só conta sem botão escolhido ou com o volante desligado (ver [`Estado`]).
//!
//! Sem botão escolhido não se abre nenhum volante (a thread fica à espera de uma ordem, sem
//! gastar CPU). Com botão, abre-se só esse volante; ao escolher, abrem-se todos durante
//! [`ESPERA_ESCOLHA`].

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_pipeline::{Pipeline, TalkSource};
use drivingai_wheel::{Choice, DeviceKey, HidButtons, Input, Learner, Watcher};

/// Tempo para o piloto carregar no botão depois de "Escolher".
pub const ESPERA_ESCOLHA: Duration = Duration::from_secs(10);
/// De quanto em quanto tempo se procura o volante (ligado depois de a app abrir, ou
/// desligado e ligado outra vez).
const PROCURAR: Duration = Duration::from_secs(5);
/// Enquanto se escolhe, procura-se mais vezes (o piloto pode ligar o volante agora); e com
/// o botão carregado também (um volante desligado assim deixa o engenheiro calado até se
/// dar por isso).
const PROCURAR_DEPRESSA: Duration = Duration::from_secs(1);
/// Espera máxima por um relatório antes de olhar outra vez para as ordens e o relógio.
const ESPERA: Duration = Duration::from_millis(200);

/// O que a thread do volante diz ao agente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aviso {
    /// O botão escolhido passou a carregado ou a largado.
    Botao(bool),
    /// Umas vezes por segundo com o botão carregado: a passagem do tempo do "segurar =
    /// falar", quando o jogo não manda pacotes.
    Tique,
    Estado(Estado),
}

impl Aviso {
    /// Passa-o ao pipeline. É aqui que o estado do volante decide de onde vem o botão para
    /// falar: do volante enquanto se lê; sem ele, da UDP Action (F1 25).
    pub fn aplicar(self, pipe: &mut Pipeline, now_ms: u64) {
        match self {
            Self::Botao(down) => pipe.on_wheel_button(down, now_ms),
            Self::Tique => pipe.tick_wheel_button(now_ms),
            Self::Estado(e) => pipe.set_talk_source(match e {
                Estado::Ligado => TalkSource::Wheel,
                Estado::AEscolher => TalkSource::Choosing,
                Estado::SemBotao | Estado::Desligado => TalkSource::UdpAction,
            }),
        }
    }
}

/// Como está o botão do volante: decide de onde vem o botão para falar e o que a janela diz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Estado {
    /// Nenhum botão escolhido.
    #[default]
    SemBotao,
    /// O piloto está a escolher: nenhum botão fala com o engenheiro.
    AEscolher,
    /// Botão escolhido e o volante está a ser lido.
    Ligado,
    /// Botão escolhido, mas o volante não está ligado (ou o Windows não o deixa ler).
    Desligado,
}

impl Estado {
    /// O id para a janela.
    pub fn id(self) -> &'static str {
        match self {
            Self::SemBotao => "semBotao",
            Self::AEscolher => "aEscolher",
            Self::Ligado => "ligado",
            Self::Desligado => "desligado",
        }
    }
}

/// Porque não se escolheu um botão. A janela diz o texto na língua dela
/// (`volante.erro.<erro>` em `docs/localizacao/textos-app.md`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Falha {
    pub erro: &'static str,
    /// Os volantes e comandos que o Windows deixou abrir (só os nomes dos modelos).
    pub volantes: Vec<String>,
}

impl Falha {
    fn so(erro: &'static str) -> Self {
        Self {
            erro,
            volantes: Vec::new(),
        }
    }

    /// A thread do volante não responde.
    pub fn parou() -> Self {
        Self::so("parou")
    }
}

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
    Escolher(Sender<Result<BotaoVolante, Falha>>),
}

/// A thread do volante. Largar isto pára-a.
pub struct Volante {
    ordens: Sender<Ordem>,
}

impl Volante {
    pub fn arrancar(ao_mudar: impl Fn(Aviso) + Send + 'static) -> Self {
        Self::com(HidButtons::new, Tempos::default(), ao_mudar)
    }

    fn com<L: Leitor>(
        abrir: impl FnOnce() -> L + Send + 'static,
        tempos: Tempos,
        ao_mudar: impl Fn(Aviso) + Send + 'static,
    ) -> Self {
        let (ordens, rx) = mpsc::channel();
        thread::Builder::new()
            .name("volante".into())
            .spawn(move || {
                let corre = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    correr(&rx, &mut abrir(), &tempos, &ao_mudar);
                }));
                // Sem a leitura do volante, conta a UDP Action e a janela avisa.
                if corre.is_err() {
                    ao_mudar(Aviso::Estado(Estado::Desligado));
                }
            })
            .ok();
        Self { ordens }
    }

    /// Passa a seguir este botão (`None`: nenhum; deixa de ler o volante). `Err` se o botão
    /// guardado não se perceber.
    pub fn usar(&self, b: Option<&BotaoVolante>) -> Result<(), Falha> {
        let escolha = match b {
            Some(b) => Some(b.escolha().ok_or(Falha::so("invalido"))?),
            None => None,
        };
        self.ordens
            .send(Ordem::Usar(escolha))
            .map_err(|_| Falha::parou())
    }

    /// Espera que o piloto carregue num botão de um volante (até [`ESPERA_ESCOLHA`]). Não
    /// muda o botão em uso: quem chama decide (com [`Self::usar`]).
    pub fn escolher(&self) -> Result<BotaoVolante, Falha> {
        let (tx, rx) = mpsc::channel();
        self.ordens
            .send(Ordem::Escolher(tx))
            .map_err(|_| Falha::parou())?;
        rx.recv_timeout(ESPERA_ESCOLHA + Duration::from_secs(5))
            .unwrap_or_else(|_| Err(Falha::parou()))
    }
}

/// O que a thread precisa de quem lê os volantes (os testes usam um a fingir).
trait Leitor {
    fn devices(&self) -> Vec<(DeviceKey, String)>;
    fn rescan(&mut self, only: Option<&DeviceKey>) -> Vec<Input>;
    fn next(&mut self, timeout: Duration) -> Option<Input>;
    fn close(&mut self);
}

impl Leitor for HidButtons {
    fn devices(&self) -> Vec<(DeviceKey, String)> {
        Self::devices(self)
    }
    fn rescan(&mut self, only: Option<&DeviceKey>) -> Vec<Input> {
        Self::rescan(self, only)
    }
    fn next(&mut self, timeout: Duration) -> Option<Input> {
        Self::next(self, timeout)
    }
    fn close(&mut self) {
        Self::close(self);
    }
}

/// Os tempos da thread (mais curtos nos testes).
struct Tempos {
    escolha: Duration,
    procurar: Duration,
    depressa: Duration,
    espera: Duration,
}

impl Default for Tempos {
    fn default() -> Self {
        Self {
            escolha: ESPERA_ESCOLHA,
            procurar: PROCURAR,
            depressa: PROCURAR_DEPRESSA,
            espera: ESPERA,
        }
    }
}

struct AEscolher {
    learner: Learner,
    ate: Instant,
    resposta: Sender<Result<BotaoVolante, Falha>>,
}

fn correr(rx: &Receiver<Ordem>, hid: &mut impl Leitor, tempos: &Tempos, ao_mudar: &dyn Fn(Aviso)) {
    // Só se diz um estado quando muda.
    let mut dito: Option<Estado> = None;
    let mut dizer = |e: Estado| {
        if dito != Some(e) {
            dito = Some(e);
            ao_mudar(Aviso::Estado(e));
        }
    };
    let mut watcher: Option<Watcher> = None;
    let mut escolher: Option<AEscolher> = None;
    let mut procurado: Option<Instant> = None;
    loop {
        // Sem nada para fazer: fecha o volante e espera por uma ordem.
        let ordem = if watcher.is_none() && escolher.is_none() {
            hid.close();
            procurado = None;
            dizer(Estado::SemBotao);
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
                    ao_mudar(Aviso::Botao(false));
                }
                watcher = c.map(Watcher::new);
                procurado = None;
            }
            Some(Ordem::Escolher(resposta)) => {
                // Enquanto se escolhe, o botão em uso não fala com o engenheiro.
                if let Some(w) = watcher.as_mut()
                    && w.is_down()
                {
                    let k = w.choice().device.clone();
                    if w.on_lost(&k) == Some(false) {
                        ao_mudar(Aviso::Botao(false));
                    }
                }
                // Já, antes de procurar os volantes: a UDP Action no mesmo botão também não
                // fala enquanto se escolhe.
                dizer(Estado::AEscolher);
                if let Some(antiga) = escolher.take() {
                    let _ = antiga.resposta.send(Err(Falha::so("outra")));
                }
                escolher = Some(AEscolher {
                    learner: Learner::new(),
                    ate: Instant::now() + tempos.escolha,
                    resposta,
                });
                procurado = None;
            }
            None => {}
        }
        // Procurar volantes: todos enquanto se escolhe; só o escolhido no resto do tempo.
        let carregado = watcher.as_ref().is_some_and(Watcher::is_down);
        let cada = if escolher.is_some() || carregado {
            tempos.depressa
        } else {
            tempos.procurar
        };
        if procurado.is_none_or(|t| t.elapsed() >= cada) {
            procurado = Some(Instant::now());
            let so = if escolher.is_some() {
                None
            } else {
                watcher.as_ref().map(|w| &w.choice().device)
            };
            for i in hid.rescan(so) {
                if tratar(&i, &mut watcher, &mut escolher, ao_mudar) {
                    procurado = None;
                }
            }
            if escolher.is_none()
                && let Some(w) = watcher.as_ref()
            {
                let k = &w.choice().device;
                dizer(if hid.devices().iter().any(|(d, _)| d == k) {
                    Estado::Ligado
                } else {
                    Estado::Desligado
                });
            }
        }
        if let Some(e) = escolher.as_ref()
            && Instant::now() >= e.ate
        {
            let mut volantes: Vec<String> = hid.devices().into_iter().map(|(_, n)| n).collect();
            volantes.sort();
            volantes.dedup();
            let erro = if volantes.is_empty() {
                "semVolante"
            } else {
                "semBotao"
            };
            let _ = e.resposta.send(Err(Falha { erro, volantes }));
            escolher = None;
            procurado = None;
        }
        if watcher.as_ref().is_some_and(Watcher::is_down) {
            ao_mudar(Aviso::Tique);
        }
        if let Some(i) = hid.next(tempos.espera)
            && (tratar(&i, &mut watcher, &mut escolher, ao_mudar) || matches!(i, Input::Lost(_)))
        {
            // Já: a escolha está feita (abre-se só o volante escolhido), ou um volante saiu
            // (se já voltou, abre-se outra vez; se não, avisa-se).
            procurado = None;
        }
    }
}

/// Trata um relatório; `true` se acabou uma escolha.
fn tratar(
    i: &Input,
    watcher: &mut Option<Watcher>,
    escolher: &mut Option<AEscolher>,
    ao_mudar: &dyn Fn(Aviso),
) -> bool {
    let mut escolhido = false;
    let mudou = match i {
        Input::Report(r) => {
            if let Some(e) = escolher.as_mut() {
                if let Some(c) = e.learner.on_report(r) {
                    let _ = e.resposta.send(Ok(c.into()));
                    *escolher = None;
                    escolhido = true;
                }
                // A escolher, os botões não falam com o engenheiro (um toque no botão em uso
                // seria um "repete"); só se larga o que estava carregado.
                watcher
                    .as_mut()
                    .and_then(|w| w.on_lost(&r.device))
                    .filter(|d| !d)
            } else {
                watcher.as_mut().and_then(|w| w.on_report(r))
            }
        }
        Input::Lost(k) => watcher.as_mut().and_then(|w| w.on_lost(k)),
    };
    if let Some(down) = mudou {
        ao_mudar(Aviso::Botao(down));
    }
    escolhido
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivingai_wheel::Report;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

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

    /// A janela diz cada falha na língua dela: tem de haver texto nas 4.
    #[test]
    fn every_failure_has_a_text_in_the_window() {
        let js = include_str!("../ui/textos.js");
        for erro in ["semVolante", "semBotao", Falha::parou().erro] {
            let chave = format!("\"volante.erro.{erro}\": \"");
            assert_eq!(js.matches(&chave).count(), 4, "{erro}");
        }
    }

    /// Volantes a fingir: os que estão ligados agora e os relatórios por ler.
    #[derive(Default)]
    struct Mundo {
        ligados: Vec<(DeviceKey, String)>,
        /// O que chega a quem está a ler (nada, se o volante não estiver aberto).
        chega: VecDeque<Input>,
    }

    struct Falso {
        mundo: Arc<Mutex<Mundo>>,
        abertos: Vec<(DeviceKey, String)>,
    }

    impl Leitor for Falso {
        fn devices(&self) -> Vec<(DeviceKey, String)> {
            self.abertos.clone()
        }
        fn rescan(&mut self, only: Option<&DeviceKey>) -> Vec<Input> {
            let agora: Vec<_> = self
                .mundo
                .lock()
                .unwrap()
                .ligados
                .iter()
                .filter(|(k, _)| only.is_none_or(|o| o == k))
                .cloned()
                .collect();
            let foram = std::mem::replace(&mut self.abertos, agora);
            foram
                .into_iter()
                .filter(|d| !self.abertos.contains(d))
                .map(|(k, _)| Input::Lost(k))
                .collect()
        }
        fn next(&mut self, _: Duration) -> Option<Input> {
            thread::sleep(Duration::from_millis(1));
            let i = self.mundo.lock().unwrap().chega.pop_front()?;
            let k = match &i {
                Input::Report(r) => &r.device,
                Input::Lost(k) => k,
            };
            let n = self.abertos.iter().position(|(a, _)| a == k)?;
            if matches!(i, Input::Lost(_)) {
                self.abertos.remove(n);
            }
            Some(i)
        }
        fn close(&mut self) {
            self.abertos.clear();
        }
    }

    const G29: &str = "046d:c24f";

    fn aparelho() -> (DeviceKey, String) {
        (DeviceKey::parse(G29).unwrap(), "G29".to_string())
    }

    /// A thread com volantes a fingir, tempos curtos e tudo o que ela disse.
    struct Banco {
        v: Volante,
        mundo: Arc<Mutex<Mundo>>,
        ditos: Arc<Mutex<Vec<Aviso>>>,
    }

    impl Banco {
        /// `escolha`: quanto espera por um botão (curto só onde não chega nenhum).
        fn novo(ligado: bool, escolha: Duration) -> Self {
            Self::a_procurar(ligado, escolha, Duration::from_millis(20))
        }

        fn a_procurar(ligado: bool, escolha: Duration, procurar: Duration) -> Self {
            let mundo = Arc::new(Mutex::new(Mundo::default()));
            if ligado {
                mundo.lock().unwrap().ligados.push(aparelho());
            }
            let ditos = Arc::new(Mutex::new(Vec::new()));
            let (m, d) = (mundo.clone(), ditos.clone());
            let v = Volante::com(
                move || Falso {
                    mundo: m,
                    abertos: Vec::new(),
                },
                Tempos {
                    escolha,
                    procurar,
                    depressa: Duration::from_millis(10),
                    espera: Duration::from_millis(1),
                },
                // Os tiques são muitos: não interessam aqui.
                move |a| {
                    if a != Aviso::Tique {
                        d.lock().unwrap().push(a);
                    }
                },
            );
            Self { v, mundo, ditos }
        }

        fn carregar(&self, botoes: &[u16]) {
            let (device, name) = aparelho();
            let pressed = botoes.iter().copied().collect();
            self.mundo
                .lock()
                .unwrap()
                .chega
                .push_back(Input::Report(Report {
                    device,
                    name,
                    pressed,
                }));
        }

        /// O Windows avisa que o volante saiu (já pode ter voltado: ver `ligados`).
        fn saiu(&self) {
            let i = Input::Lost(aparelho().0);
            self.mundo.lock().unwrap().chega.push_back(i);
        }

        /// Espera que o último aviso seja este; devolve (e esquece) tudo o que se disse.
        fn ate(&self, ultimo: Aviso) -> Vec<Aviso> {
            let t = Instant::now();
            loop {
                {
                    let mut d = self.ditos.lock().unwrap();
                    if d.last() == Some(&ultimo) {
                        return std::mem::take(&mut d);
                    }
                    assert!(t.elapsed() < Duration::from_secs(10), "{ultimo:?}: {d:?}");
                }
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    fn botao(n: u16) -> BotaoVolante {
        BotaoVolante {
            dispositivo: G29.into(),
            nome: "G29".into(),
            botao: n,
        }
    }

    #[test]
    fn a_wheel_unplugged_while_talking_releases_and_says_so() {
        use Aviso::{Botao, Estado as E};
        let b = Banco::novo(true, ESPERA_ESCOLHA);
        b.v.usar(Some(&botao(5))).unwrap();
        b.ate(E(Estado::Ligado));
        b.carregar(&[5]);
        assert_eq!(b.ate(Botao(true)), [Botao(true)]);
        // Desligado com o botão carregado: larga primeiro e só depois diz que não o encontra.
        b.mundo.lock().unwrap().ligados.clear();
        assert_eq!(
            b.ate(E(Estado::Desligado)),
            [Botao(false), E(Estado::Desligado)]
        );
        // Ligado outra vez: volta a contar sozinho.
        b.mundo.lock().unwrap().ligados.push(aparelho());
        assert_eq!(b.ate(E(Estado::Ligado)), [E(Estado::Ligado)]);
        b.carregar(&[5]);
        b.ate(Botao(true));
        // "Deixar de usar" com o botão carregado também larga.
        b.v.usar(None).unwrap();
        assert_eq!(
            b.ate(E(Estado::SemBotao)),
            [Botao(false), E(Estado::SemBotao)]
        );
    }

    /// Um mau contacto no cabo: o volante sai e volta entre duas procuras. O que estava
    /// aberto já não manda nada; abre-se outra vez logo, sem esperar pela próxima procura.
    #[test]
    fn a_wheel_that_drops_and_returns_between_scans_works_again() {
        use Aviso::{Botao, Estado as E};
        let b = Banco::a_procurar(true, ESPERA_ESCOLHA, Duration::from_secs(3_600));
        b.v.usar(Some(&botao(5))).unwrap();
        b.ate(E(Estado::Ligado));
        b.carregar(&[5]);
        b.ate(Botao(true));
        b.saiu();
        assert_eq!(b.ate(Botao(false)), [Botao(false)]);
        // Espera-se que volte a ser aberto: o primeiro relatório que chega já conta.
        let t = Instant::now();
        while b.ditos.lock().unwrap().is_empty() {
            assert!(t.elapsed() < Duration::from_secs(10), "o botão ficou mudo");
            b.carregar(&[5]);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(b.ate(Botao(true)), [Botao(true)]);
        // Saiu e não voltou: avisa já.
        b.mundo.lock().unwrap().ligados.clear();
        b.saiu();
        assert_eq!(
            b.ate(E(Estado::Desligado)),
            [Botao(false), E(Estado::Desligado)]
        );
    }

    /// Do volante ao engenheiro, no F1 25: com o volante a ser lido conta só ele; sem ele
    /// (nenhum escolhido, ou desligado) conta a UDP Action; a escolher, nenhum.
    #[test]
    fn the_wheel_state_decides_which_button_talks_in_f1() {
        let mut p = Pipeline::new(
            drivingai_live::LiveHub::new(),
            drivingai_engineer::DriverPrefs::default(),
            25,
        );
        assert_eq!(p.source().game, drivingai_pipeline::Game::F1_25);
        // Evento BUTN do jogo, com a UDP Action 1 carregada ou largada.
        let udp = |carregada: bool| {
            let mut b = vec![0_u8; 45];
            b[..2].copy_from_slice(&2026_u16.to_le_bytes());
            b[2..7].copy_from_slice(&[25, 1, 20, 1, 3]);
            b[28] = 255;
            b[29..33].copy_from_slice(b"BUTN");
            let acao = if carregada { 0x0010_0000_u32 } else { 0 };
            b[33..37].copy_from_slice(&acao.to_le_bytes());
            b
        };
        for (estado, fala_volante, fala_udp) in [
            (Estado::SemBotao, false, true),
            (Estado::Ligado, true, false),
            (Estado::Desligado, false, true),
            (Estado::AEscolher, false, false),
        ] {
            Aviso::Estado(estado).aplicar(&mut p, 0);
            Aviso::Botao(true).aplicar(&mut p, 0);
            assert_eq!(p.talk_pressed(), fala_volante, "volante, {estado:?}");
            Aviso::Botao(false).aplicar(&mut p, 0);
            p.on_datagram(&udp(true), 0);
            assert_eq!(p.talk_pressed(), fala_udp, "UDP Action, {estado:?}");
            p.on_datagram(&udp(false), 0);
            assert!(!p.talk_pressed(), "{estado:?}");
        }
    }

    #[test]
    fn the_wheel_missing_at_start_is_said_and_found_later() {
        let b = Banco::novo(false, ESPERA_ESCOLHA);
        b.v.usar(Some(&botao(5))).unwrap();
        b.ate(Aviso::Estado(Estado::Desligado));
        b.mundo.lock().unwrap().ligados.push(aparelho());
        b.ate(Aviso::Estado(Estado::Ligado));
    }

    #[test]
    fn while_choosing_the_button_does_not_talk() {
        let b = Banco::novo(true, ESPERA_ESCOLHA);
        b.v.usar(Some(&botao(5))).unwrap();
        b.ate(Aviso::Estado(Estado::Ligado));
        // O piloto escolhe outra vez o botão que já usa: não é um "repete".
        b.carregar(&[5]);
        b.ate(Aviso::Botao(true));
        let r = thread::scope(|s| {
            let h = s.spawn(|| b.v.escolher());
            assert_eq!(
                b.ate(Aviso::Estado(Estado::AEscolher)),
                [Aviso::Botao(false), Aviso::Estado(Estado::AEscolher)]
            );
            b.carregar(&[5, 7]);
            b.carregar(&[5]);
            h.join().unwrap()
        });
        assert_eq!(r, Ok(botao(7)));
        assert_eq!(
            b.ate(Aviso::Estado(Estado::Ligado)),
            [Aviso::Estado(Estado::Ligado)]
        );
    }

    #[test]
    fn choosing_without_a_wheel_or_without_a_press_says_which() {
        let b = Banco::novo(false, Duration::from_millis(100));
        assert_eq!(
            b.v.escolher(),
            Err(Falha {
                erro: "semVolante",
                volantes: vec![]
            })
        );
        let b = Banco::novo(true, Duration::from_millis(100));
        assert_eq!(
            b.v.escolher(),
            Err(Falha {
                erro: "semBotao",
                volantes: vec!["G29".into()]
            })
        );
        let mau = BotaoVolante {
            dispositivo: "volante".into(),
            ..botao(1)
        };
        assert_eq!(b.v.usar(Some(&mau)).unwrap_err().erro, "invalido");
    }
}
