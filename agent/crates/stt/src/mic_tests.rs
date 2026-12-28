use super::*;

/// O que o microfone falso faz, e o que lhe fizeram.
#[derive(Default)]
pub(crate) struct Card {
    rate: u32,
    hands_free: bool,
    /// O microfone padrão de agora (0: não há nenhum).
    pub device: u32,
    /// Quanto demora a abrir.
    pub slow: Duration,
    /// O que ainda falta falhar: ao abrir, ao ligar, e ao ligar mas só a seguir (como no Windows).
    fail_open: u32,
    fail_play: u32,
    fail_later: u32,
    /// Rebenta ao escolher, ou só ao dizer se é de mãos livres (um erro interno da biblioteca).
    panics: bool,
    no_description: bool,
    pub opened: u32,
    played: u32,
    /// As capturas abertas agora, e se estão ligadas.
    open: Vec<(u64, bool, Arc<Sink>)>,
}

#[derive(Clone, Default)]
pub(crate) struct Fake(Arc<Mutex<Card>>);

struct FakeMic {
    card: Fake,
    device: u32,
    id: Option<u64>,
}

impl Fake {
    /// Um microfone normal, ligado.
    pub fn new(rate: u32) -> Self {
        let f = Self::default();
        f.lock().rate = rate;
        f.lock().device = 1;
        f
    }

    pub fn lock(&self) -> MutexGuard<'_, Card> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// O microfone ouve isto: chega às capturas ligadas. Diz a quantas.
    pub fn sound(&self, data: &[f32]) -> usize {
        let on: Vec<_> = {
            let c = self.lock();
            c.open.iter().filter(|o| o.1).map(|o| o.2.clone()).collect()
        };
        for s in &on {
            s.push(data, 1);
        }
        on.len()
    }

    /// Todas as capturas falham (o microfone desligou-se).
    pub fn unplug(&self) {
        let sinks: Vec<_> = self.lock().open.iter().map(|o| o.2.clone()).collect();
        for s in sinks {
            s.broke("desligado".into());
        }
    }

    /// Quantas capturas estão abertas, e quantas ligadas.
    fn state(&self) -> (usize, usize) {
        let c = self.lock();
        (c.open.len(), c.open.iter().filter(|o| o.1).count())
    }

    pub fn wait_for(&self, state: (usize, usize)) {
        until(&format!("{state:?}"), || self.state() == state);
    }
}

fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(5), "nunca chegou: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Host for Fake {
    fn choose(&self) -> Result<Box<dyn Mic>, MicError> {
        let c = self.lock();
        assert!(!c.panics, "erro interno de propósito");
        if c.device == 0 {
            return Err(MicError::NoDevice);
        }
        Ok(Box::new(FakeMic {
            card: self.clone(),
            device: c.device,
            id: None,
        }))
    }
}

impl Mic for FakeMic {
    fn rate(&self) -> u32 {
        self.card.lock().rate
    }

    fn hands_free(&self) -> bool {
        let c = self.card.lock();
        assert!(!c.no_description, "erro interno de propósito");
        c.hands_free
    }

    fn still_default(&self) -> bool {
        self.card.lock().device == self.device
    }

    fn open(&mut self, sink: Sink) -> Result<(), MicError> {
        let slow = self.card.lock().slow;
        std::thread::sleep(slow);
        let mut c = self.card.lock();
        if c.fail_open > 0 {
            c.fail_open -= 1;
            return Err(MicError::Open("ocupado".into()));
        }
        c.opened += 1;
        let id = u64::from(c.opened);
        self.id = Some(id);
        c.open.push((id, false, Arc::new(sink)));
        Ok(())
    }

    fn play(&mut self) -> Result<(), MicError> {
        let mut c = self.card.lock();
        if c.fail_play > 0 {
            c.fail_play -= 1;
            return Err(MicError::Open("não liga".into()));
        }
        if c.fail_later > 0 {
            c.fail_later -= 1;
            let o = c.open.iter().find(|o| Some(o.0) == self.id).unwrap();
            o.2.broke("mudou".into());
            return Ok(());
        }
        c.played += 1;
        let o = c.open.iter_mut().find(|o| Some(o.0) == self.id).unwrap();
        o.1 = true;
        Ok(())
    }
}

impl Drop for FakeMic {
    fn drop(&mut self) {
        self.card.lock().open.retain(|o| Some(o.0) != self.id);
    }
}

type Got = (Result<Audio, MicError>, String);

fn mic(card: &Fake) -> (Microphone, mpsc::Receiver<Got>) {
    let (tx, rx) = mpsc::channel();
    let m = Microphone::with(
        Arc::new(card.clone()),
        Arc::new(move |a, code, _| {
            let _ = tx.send((a, code));
        }),
    );
    (m, rx)
}

fn next(rx: &mpsc::Receiver<Got>) -> Result<Audio, MicError> {
    let (a, code) = rx.recv_timeout(Duration::from_secs(5)).expect("a pergunta");
    assert_eq!(code, "pt-PT");
    a
}

fn nothing(rx: &mpsc::Receiver<Got>) {
    assert!(rx.recv_timeout(TAIL + Duration::from_millis(100)).is_err());
}

/// A hora da pergunta é a do botão largado, e não a de quando o microfone acabou: com ele preso a abrir, o que
/// se disse já pode não valer (ver `TOO_LATE`, no ouvinte).
#[test]
fn a_question_counts_from_the_button_not_from_the_microphone() {
    let card = Fake::new(48_000);
    let preso = Duration::from_millis(400);
    card.lock().slow = preso;
    let (tx, rx) = mpsc::channel();
    let mut m = Microphone::with(
        Arc::new(card.clone()),
        Arc::new(move |_, _, released: Instant| {
            let _ = tx.send(released);
        }),
    );
    m.press();
    let antes = Instant::now();
    m.release("pt-PT");
    let depois = Instant::now();
    let released = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!((antes..=depois).contains(&released));
    assert!(released.elapsed() >= preso - Duration::from_millis(50));
}

#[test]
fn captured_mixes_channels_and_stops_at_the_limit() {
    let (tx, _rx) = mpsc::channel();
    let buf = Arc::new(Mutex::new(Captured {
        on: true,
        max: 3,
        ..Captured::default()
    }));
    let s = Sink {
        buf: Arc::clone(&buf),
        stream: 1,
        tx,
    };
    let mono = || buf.lock().unwrap().mono.clone();
    s.push(&[1.0f32, 0.0, 0.5, 0.5], 2);
    assert_eq!(mono(), vec![0.5, 0.5]);
    s.push(&[i16::MAX, i16::MAX, 0, 0, 0, 0], 2);
    assert_eq!(mono().len(), 3);
    assert!((mono()[2] - 1.0).abs() < 1e-3);
    s.push(&[0.0f32], 0);
    assert_eq!(mono().len(), 3);
    // Com o botão largado não se guarda nada.
    buf.lock().unwrap().on = false;
    buf.lock().unwrap().max = 100;
    s.push(&[1.0f32; 10], 1);
    assert_eq!(mono().len(), 3);
}

#[test]
fn in_a_race_it_is_ready_but_hears_nothing_until_the_button() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    card.wait_for((1, 0));
    assert_eq!(card.sound(&[0.9; 480]), 0, "parado: não ouve nada");
    // O mesmo que ouvisse não se guardava.
    let sink = card.lock().open[0].2.clone();
    sink.push(&[0.9f32; 480], 1);

    m.press();
    card.wait_for((1, 1));
    assert_eq!(card.lock().opened, 1, "é a que já estava preparada");
    assert_eq!(card.sound(&[0.1; 4_800]), 1);
    m.release("pt-PT");
    let a = next(&rx).unwrap();
    assert_eq!((a.mono.len(), a.mono[0], a.rate), (4_800, 0.1, 48_000));
    assert!(a.prepared && a.error.is_none() && a.gaps == 0);
    assert!(a.first_sound.is_some());

    // A seguinte tem outra captura: nada da primeira lá chega.
    until("outra", || {
        card.lock().opened == 2 && card.state() == (1, 0)
    });
    sink.push(&[0.9f32; 480], 1);
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.2; 10]);
    m.release("pt-PT");
    assert_eq!(next(&rx).unwrap().mono, vec![0.2; 10]);

    // Acabou a corrida: larga tudo.
    until("a terceira", || card.lock().opened == 3);
    m.keep_ready(false);
    card.wait_for((0, 0));
}

#[test]
fn outside_races_it_opens_with_the_button_and_closes_after() {
    let card = Fake::new(44_100);
    let (mut m, rx) = mic(&card);
    assert_eq!(card.state(), (0, 0));
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 100]);
    m.release("pt-PT");
    let a = next(&rx).unwrap();
    assert_eq!((a.mono.len(), a.prepared), (100, false));
    card.wait_for((0, 0));
    assert_eq!(card.lock().opened, 1);
}

#[test]
fn it_hears_a_little_more_after_the_button_and_no_more_than_that() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 100]);
    let t = Instant::now();
    m.release("pt-PT");
    assert!(t.elapsed() < Duration::from_millis(150), "nunca espera");
    // Ainda está a ouvir a última palavra.
    assert_eq!(card.sound(&[0.2; 50]), 1);
    let a = next(&rx).unwrap();
    assert!(t.elapsed() >= TAIL);
    assert_eq!(a.mono.len(), 150);
    card.wait_for((0, 0));
}

#[test]
fn it_stops_at_once_when_the_engineer_speaks() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.press();
    card.wait_for((1, 1));
    // Com o botão carregado, o engenheiro (um aviso crítico) não acaba com a pergunta.
    m.hush();
    card.sound(&[0.1; 100]);
    let t = Instant::now();
    m.release("pt-PT");
    m.hush();
    assert_eq!(next(&rx).unwrap().mono.len(), 100);
    assert!(t.elapsed() < TAIL, "{:?}", t.elapsed());
    card.wait_for((0, 0));
    assert_eq!(card.sound(&[0.9; 100]), 0);
}

#[test]
fn a_tap_or_a_stuck_button_throws_the_sound_away_at_once() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    card.wait_for((1, 0));
    m.press();
    card.wait_for((1, 1));
    let sink = card.lock().open[0].2.clone();
    card.sound(&[0.1; 100]);
    let t = Instant::now();
    m.cancel();
    until("fechou e preparou outra", || {
        card.state() == (1, 0) && card.lock().opened == 2
    });
    assert!(t.elapsed() < TAIL);
    assert!(sink.buf.lock().unwrap().mono.is_empty());
    nothing(&rx);
}

#[test]
fn a_new_question_right_after_does_not_mix_with_the_last() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 100]);
    m.release("pt-PT");
    m.press();
    assert_eq!(next(&rx).unwrap().mono, vec![0.1; 100]);
    until("a segunda", || {
        card.lock().played == 2 && card.state() == (1, 1)
    });
    card.sound(&[0.2; 70]);
    m.release("pt-PT");
    assert_eq!(next(&rx).unwrap().mono, vec![0.2; 70]);
}

#[test]
fn released_before_it_opens_it_never_listens() {
    let card = Fake::new(48_000);
    card.lock().slow = Duration::from_millis(400);
    let (mut m, rx) = mic(&card);
    let t = Instant::now();
    m.press();
    m.release("pt-PT");
    assert!(t.elapsed() < Duration::from_millis(150), "nunca espera");
    let a = next(&rx).unwrap();
    assert_eq!((a.mono.len(), a.first_sound), (0, None));
    assert_eq!(card.lock().played, 0);
    // Um toque, a mesma coisa.
    m.press();
    m.cancel();
    until("abriu", || card.lock().opened == 2);
    card.wait_for((0, 0));
    assert_eq!(card.lock().played, 0);
    nothing(&rx);
}

/// Uns auscultadores Bluetooth abertos põem o som do jogo em qualidade de chamada.
#[test]
fn a_hands_free_microphone_is_chosen_but_never_kept_open() {
    let card = Fake::new(16_000);
    card.lock().hands_free = true;
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!((card.state(), card.lock().opened), ((0, 0), 0));
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 100]);
    m.release("pt-PT");
    let a = next(&rx).unwrap();
    assert_eq!((a.mono.len(), a.rate, a.prepared), (100, 16_000, false));
    // Fecha-se outra vez entre perguntas.
    card.wait_for((0, 0));
    // Ligou outro microfone entretanto: ouve-se esse.
    std::thread::sleep(Duration::from_millis(50));
    card.lock().device = 2;
    card.lock().rate = 48_000;
    m.press();
    card.wait_for((1, 1));
    assert_eq!(card.lock().opened, 2, "não abriu o antigo");
    m.cancel();

    use InterfaceType::{Bluetooth, BuiltIn, Unknown, Usb, Virtual};
    for rate in [8_000, 16_000, 32_000] {
        assert!(hands_free(rate, Usb, "Headset"));
    }
    // Uns de mãos livres a 48 kHz e sem o nome: a ligação que a cpal não conhece chega.
    for link in [Bluetooth, Unknown, Virtual] {
        assert!(hands_free(48_000, link, "Headset"), "{link:?}");
    }
    assert!(hands_free(48_000, BuiltIn, "X (Hands-Free AG Audio)"));
    assert!(!hands_free(48_000, Usb, "Microfone"));
    assert!(!hands_free(44_100, BuiltIn, "Microfone"));
}

#[test]
fn a_prepared_one_that_goes_away_is_prepared_again() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    card.wait_for((1, 0));
    card.unplug();
    card.wait_for((0, 0));
    until("outra vez", || card.state() == (1, 0));
    assert_eq!(card.lock().opened, 2);
    // Um que falha sempre não fica a tentar para sempre.
    for _ in 0..MAX_TRIES {
        card.wait_for((1, 0));
        card.unplug();
        card.wait_for((0, 0));
    }
    std::thread::sleep(PREPARE_AGAIN + Duration::from_millis(200));
    assert_eq!(card.state(), (0, 0));
    // Mas o botão abre-o na hora, e a seguir volta a ficar preparado.
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 10]);
    m.release("pt-PT");
    assert!(!next(&rx).unwrap().prepared);
    card.wait_for((1, 0));
}

#[test]
fn if_the_prepared_one_does_not_start_it_opens_as_before() {
    for later in [false, true] {
        let card = Fake::new(48_000);
        let (mut m, rx) = mic(&card);
        m.keep_ready(true);
        card.wait_for((1, 0));
        if later {
            card.lock().fail_later = 1;
        } else {
            card.lock().fail_play = 1;
        }
        m.press();
        card.wait_for((1, 1));
        assert_eq!(card.lock().opened, 2);
        card.sound(&[0.1; 10]);
        m.release("pt-PT");
        let a = next(&rx).unwrap();
        assert_eq!((a.mono.len(), a.prepared, a.error), (10, false, None));
    }
}

/// O microfone padrão mudou antes do primeiro som, e o novo demora a abrir. O antigo continua a ouvir, por isso
/// larga-se já: com o botão largado nada está ligado.
#[test]
fn the_old_one_does_not_go_on_listening_while_the_new_one_opens() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    card.wait_for((1, 0));
    let old = card.lock().open[0].2.clone();
    card.lock().slow = Duration::from_millis(600);
    m.press();
    card.wait_for((1, 1));
    card.unplug();
    std::thread::sleep(Duration::from_millis(100));
    m.release("pt-PT");
    for _ in 0..40 {
        assert_eq!(card.sound(&[0.7; 48]), 0, "ligado com o botão largado");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(old.buf.lock().unwrap().mono.is_empty());
    assert!(next(&rx).unwrap().mono.is_empty());
}

#[test]
fn if_it_cannot_be_prepared_the_button_still_opens_it() {
    let card = Fake::new(48_000);
    card.lock().fail_open = 1;
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    until("tentou", || card.lock().fail_open == 0);
    m.press();
    card.wait_for((1, 1));
    m.release("pt-PT");
    assert!(next(&rx).is_ok());

    // Outra app tem-no só para ela, ou não há microfone: diz-se porquê.
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    card.lock().fail_open = 1;
    m.press();
    m.release("pt-PT");
    assert_eq!(next(&rx), Err(MicError::Open("ocupado".into())));
    card.lock().device = 0;
    m.press();
    m.release("pt-PT");
    assert_eq!(next(&rx), Err(MicError::NoDevice));
    // Ligou-se, falhou logo e não se ouviu nada.
    card.lock().device = 1;
    card.lock().fail_later = 1;
    m.press();
    until("ligou", || card.lock().fail_later == 0);
    m.release("pt-PT");
    assert_eq!(next(&rx), Err(MicError::Open("mudou".into())));
}

#[test]
fn unplugged_half_way_the_sound_says_so() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 100]);
    let sink = card.lock().open[0].2.clone();
    sink.gap();
    sink.gap();
    card.unplug();
    m.release("pt-PT");
    let a = next(&rx).unwrap();
    assert_eq!((a.mono.len(), a.gaps, a.stopped), (100, 2, true));
    assert_eq!(a.error.as_deref(), Some("desligado"));
}

/// O microfone padrão passou a ser outro a meio, e o antigo continuou a ouvir: não falta nada à frase.
#[test]
fn an_error_that_does_not_stop_the_sound_costs_nothing() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 100]);
    card.unplug();
    m.release("pt-PT");
    std::thread::sleep(TAIL / 2);
    card.sound(&[0.1; 100]);
    let a = next(&rx).unwrap();
    assert_eq!((a.mono.len(), a.stopped), (200, false));
    assert!(a.error.is_some());
}

/// Um erro interno da biblioteca de som acaba com a thread: a pergunta seguinte arranca outra.
#[test]
fn it_survives_an_internal_error() {
    let card = Fake::new(48_000);
    let (mut m, rx) = mic(&card);
    card.lock().panics = true;
    m.keep_ready(true);
    until("a thread acabou", || m.tx.send(Cmd::Hush).is_err());
    card.lock().panics = false;
    m.press();
    card.wait_for((1, 1));
    card.sound(&[0.1; 10]);
    m.release("pt-PT");
    assert_eq!(next(&rx).unwrap().mono.len(), 10);
    // Continua a haver corrida.
    card.wait_for((1, 0));
}

/// Prepará-lo rebenta sempre: não se perde pergunta nenhuma, porque o botão abre-o sem precisar disso.
#[test]
fn if_preparing_always_crashes_no_question_is_lost() {
    let card = Fake::new(48_000);
    card.lock().no_description = true;
    let (mut m, rx) = mic(&card);
    m.keep_ready(true);
    for _ in 0..3 {
        until("a thread acabou", || m.tx.send(Cmd::Hush).is_err());
        m.press();
        card.wait_for((1, 1));
        card.sound(&[0.1; 10]);
        m.release("pt-PT");
        assert_eq!(next(&rx).unwrap().mono.len(), 10);
    }
}

/// O controlador de som ficou preso: a pergunta seguinte não espera por ele, e a presa nunca chega a ouvir.
#[test]
fn a_hung_driver_only_costs_one_question() {
    let card = Fake::new(48_000);
    card.lock().slow = Duration::from_millis(400);
    let (mut m, rx) = mic(&card);
    m.press();
    m.cancel();
    until("a abrir", || m.shared.busy.load(Ordering::SeqCst) > 0);
    // (Como se já tivessem passado mais de 10 s.)
    std::thread::sleep(Duration::from_millis(50));
    m.started -= HUNG + Duration::from_secs(1);
    card.lock().slow = Duration::ZERO;
    m.press();
    card.wait_for((1, 1));
    assert_eq!(card.lock().opened, 1, "a presa ainda não abriu");
    card.sound(&[0.1; 10]);
    until("a presa abriu e fechou", || {
        card.lock().opened == 2 && card.state().0 == 1
    });
    assert_eq!(card.lock().played, 1);
    m.release("pt-PT");
    assert_eq!(next(&rx).unwrap().mono.len(), 10);
}

#[test]
fn it_closes_with_the_app() {
    let card = Fake::new(48_000);
    let (mut m, _rx) = mic(&card);
    m.keep_ready(true);
    m.press();
    card.wait_for((1, 1));
    drop(m);
    card.wait_for((0, 0));
}

#[test]
fn the_note_has_only_numbers() {
    let mut a = Audio {
        mono: vec![0.1; 110_400],
        rate: 48_000,
        first_sound: Some(Duration::from_micros(23_900)),
        prepared: true,
        ..Audio::default()
    };
    assert_eq!(
        a.note(false),
        "pergunta: primeiro som 23 ms depois do botão (microfone já preparado, 48000 Hz), 2,3 s de som, \
         sem fala no início"
    );
    (a.prepared, a.gaps, a.stopped, a.error) = (false, 2, true, Some("desligado".into()));
    assert_eq!(
        a.note(true),
        "pergunta: primeiro som 23 ms depois do botão (microfone aberto na hora, 48000 Hz), 2,3 s de som, \
         já se falava no início, 2 falhas de som, o som parou antes do fim, erro do microfone: desligado"
    );
    (a.stopped, a.error) = (false, None);
    a.mono[..960].fill(0.0);
    assert!(
        a.note(true)
            .ends_with(", os primeiros 20 ms a zeros, 2 falhas de som")
    );
    a.mono.fill(0.0);
    assert!(a.note(false).contains(", só zeros"));
    let a = Audio {
        rate: 16_000,
        ..Audio::default()
    };
    assert_eq!(
        a.note(false),
        "pergunta: não chegou som nenhum (microfone aberto na hora, 16000 Hz)"
    );
}
