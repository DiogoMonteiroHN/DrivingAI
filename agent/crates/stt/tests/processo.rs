//! O reconhecimento no processo à parte, como a app o usa: com o modelo a sério, o programa
//! `ouvir` desta crate no papel do `lapsmate.exe` e uma frase gravada.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use drivingai_stt::{Audio, Launch, Listener, MODEL, SAMPLE_RATE, Verified, What};

mod comum;
use comum::{model_path, sound};

fn wait(l: &Listener) -> What {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(90) {
        if let Some(h) = l.try_heard() {
            return h.what;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("sem resposta");
}

/// O programa `ouvir` com um nome só deste teste: contam-se e acabam-se os processos pelo nome, e pode
/// haver outro `ouvir` a correr no PC.
struct Own {
    exe: PathBuf,
    name: String,
}

impl Own {
    fn new() -> Self {
        let name = format!("ouv-{}{}", std::process::id(), std::env::consts::EXE_SUFFIX);
        let exe = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&name);
        std::fs::copy(env!("CARGO_BIN_EXE_ouvir"), &exe).unwrap();
        Self { exe, name }
    }

    fn running(&self) -> usize {
        let filter = format!("IMAGENAME eq {}", self.name);
        let (exe, args) = if cfg!(windows) {
            ("tasklist", ["/FI", &filter, "/NH"])
        } else {
            ("ps", ["-A", "-o", "stat=,comm="])
        };
        let out = Command::new(exe).args(args).output().unwrap().stdout;
        String::from_utf8_lossy(&out)
            .lines()
            .filter(|l| l.contains(&self.name) && !l.starts_with('Z'))
            .count()
    }

    /// Acaba com eles à força, como um erro da biblioteca faria.
    fn kill(&self) {
        let (exe, args) = if cfg!(windows) {
            ("taskkill", ["/F", "/IM", &self.name])
        } else {
            ("pkill", ["-9", "-x", &self.name])
        };
        assert!(Command::new(exe).args(args).status().unwrap().success());
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.exe);
    }
}

#[test]
fn the_helper_answers_and_survives_being_killed() {
    let Some(path) = model_path() else { return };
    let model = Verified::check(&path, &MODEL).expect("o modelo confere");
    let own = Own::new();
    let launch = Launch {
        exe: own.exe.clone(),
        args: Vec::new(),
    };
    let mut l = Listener::new(model.clone(), launch, "pt-PT");
    // Numa máquina muito ocupada a resposta pode chegar tarde e deitar-se fora: pede-se outra vez, como o piloto.
    let ask = |l: &Listener| {
        let tarde = |h: &What| match h {
            What::Late => true,
            What::Failed(e) => e.ends_with("não respondeu a tempo"),
            _ => false,
        };
        let mut heard = What::Late;
        for _ in 0..5 {
            l.submit(Audio {
                mono: sound("pt-PT", "prefs.mode.corrida"),
                rate: SAMPLE_RATE,
                ..Audio::default()
            })
            .unwrap();
            heard = wait(l);
            if !tarde(&heard) {
                break;
            }
        }
        heard
    };
    let heard = What::Text("Modo corrida.".into());

    // Fora das corridas: arranca para responder e sai logo a seguir.
    assert_eq!(ask(&l), heard);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(own.running(), 0);

    // Na corrida: fica à espera da próxima pergunta. Se alguém acabar com ele, arranca outro.
    l.keep_loaded(true);
    assert_eq!(ask(&l), heard);
    assert_eq!(own.running(), 1);
    own.kill();
    assert_eq!(ask(&l), heard);
    assert_eq!(own.running(), 1);

    // Som sem fala: nada, e o processo continua.
    l.submit(Audio {
        mono: vec![0.0; 32_000],
        rate: SAMPLE_RATE,
        ..Audio::default()
    })
    .unwrap();
    assert_eq!(wait(&l), What::Nothing);

    // Acabou a corrida: sai da memória. E sai também quando a app fecha.
    l.keep_loaded(false);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(own.running(), 0);
    l.keep_loaded(true);
    assert_eq!(ask(&l), heard);
    drop(l);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(own.running(), 0);

    // Um programa que não sabe responder: erro, sem ficar à espera.
    let l = Listener::new(
        model,
        Launch {
            exe: "programa-que-nao-existe".into(),
            args: Vec::new(),
        },
        "pt-PT",
    );
    assert!(matches!(ask(&l), What::Failed(_)));
}
