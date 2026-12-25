//! Flashback para antes da meta no F1 25: o jogo pode demorar uns pacotes a repor a "última
//! volta". Nem o tempo da volta anterior nem o da volta desfeita são o da volta refeita.

use super::meta::{history, ultima};
use super::*;

/// Volta 1 em 16 500 ms, volta 2 em 16 000 ms (desfeita).
const ANTERIOR: u32 = 16_500;
const DESFEITA: u32 = 16_000;
/// A volta 2 outra vez, depois do flashback.
const REFEITA: u32 = 16_035;

/// Metros `de..ate` da volta `lap` (1 m por pacote, 16 ms por metro) com a "última volta" dada.
fn anda(tr: &mut F1SessionTracker, lap: u8, de: u32, ate: u32, mais_ms: u32, last: u32) {
    for d in de..ate {
        tr.push(&lap_data(lap, d as f32, d * 16 + mais_ms, false, last));
    }
}

/// As voltas 1 e 2 feitas e, aos 300 m da volta 3, um flashback para os `para` metros da 2. O
/// jogo só repõe a "última volta" `repoe` pacotes depois, já com a volta 3 outra vez a decorrer
/// se for preciso. Devolve quantos desses pacotes ficaram por mandar.
fn volta_atras(para: u32, repoe: u32) -> (F1SessionTracker, u32) {
    let mut tr = F1SessionTracker::new();
    tr.set_prompt_lap_times(true);
    tr.push(&session(1000, UID));
    anda(&mut tr, 1, 0, 1000, 500, 0);
    anda(&mut tr, 2, 0, 1000, 0, ANTERIOR);
    anda(&mut tr, 3, 0, 300, 0, DESFEITA);
    assert_eq!(ultima(&tr), (2, DESFEITA, false));
    let antes_da_meta = repoe.min(1000 - para);
    let meio = para + antes_da_meta;
    anda(&mut tr, 2, para, meio, 0, DESFEITA);
    anda(&mut tr, 2, meio, 1000, 35, ANTERIOR);
    (tr, repoe - antes_da_meta)
}

fn dadas(tr: &F1SessionTracker) -> Vec<(u8, u32, bool)> {
    let laps = tr.laps().laps().iter();
    laps.map(|l| (l.number, l.time_ms, l.time_estimated))
        .collect()
}

#[test]
fn a_flashback_into_the_last_metres_never_gives_the_lap_another_laps_time() {
    // Para dentro dos últimos 200 m, para antes deles, e tão perto da meta que o jogo só repõe a
    // "última volta" já depois dela.
    for para in [700, 850, 950, 985, 998] {
        for repoe in 0..=30 {
            for oficial in [0, 1, 2, 5, 30] {
                let (mut tr, falta) = volta_atras(para, repoe);
                let caso = format!("para {para} m, reposta {repoe}, oficial {oficial}");
                anda(&mut tr, 3, 0, falta, 0, DESFEITA);
                anda(&mut tr, 3, falta, falta + oficial, 0, ANTERIOR);
                assert_eq!(dadas(&tr), [(1, ANTERIOR, false)], "{caso}: à espera");
                anda(&mut tr, 3, falta + oficial, 400, 0, REFEITA);
                let certas = [(1, ANTERIOR, false), (2, REFEITA, false)];
                assert_eq!(dadas(&tr), certas, "{caso}");
                assert_eq!(tr.laps().best_lap().map(|l| l.number), Some(2), "{caso}");
            }
        }
    }
}

#[test]
fn without_the_new_time_the_lap_stays_estimated_after_a_flashback() {
    // O jogo nunca chega a dizer o tempo da volta refeita: fica a estimativa, marcada.
    for (repoe, depois) in [(5, ANTERIOR), (30, ANTERIOR), (30, DESFEITA)] {
        let (mut tr, _) = volta_atras(980, repoe);
        anda(&mut tr, 3, 0, 450, 0, depois);
        anda(&mut tr, 3, 450, 480, 0, ANTERIOR);
        assert_eq!((ultima(&tr).0, ultima(&tr).2), (2, true), "{repoe}");
        assert_eq!(tr.take_completed(), None);
    }
}

#[test]
fn a_redone_lap_without_its_time_never_gets_the_one_of_the_next_lap() {
    // Flashback na meta: a volta 2 refeita fica estimada. No fim da 3, um pacote ainda com o
    // número dela, já com a distância a zeros e a "última volta" nova.
    for (d, relogio) in [(0.0, 0), (0.0, 16_005), (-1.0, 0)] {
        for pacotes in 1..=3 {
            let (mut tr, _) = volta_atras(980, 5);
            anda(&mut tr, 3, 0, 1000, 0, ANTERIOR);
            for _ in 0..pacotes {
                tr.push(&lap_data(3, d, relogio, false, 16_050));
            }
            anda(&mut tr, 4, 0, 250, 0, 16_050);
            assert_eq!(tr.take_completed(), None);
            let v = dadas(&tr);
            assert_eq!((v[1].0, v[1].2), (2, true), "{d} m: {v:?}");
            // É o tempo da volta 3, mesmo que o relógio a zeros lhe tenha apagado as amostras.
            if pacotes == 1 {
                assert_eq!(v[2], (3, 16_050, false), "{d} m: {v:?}");
            }
        }
    }
}

#[test]
fn the_history_never_gives_the_time_of_the_lap_the_flashback_erased() {
    let (mut tr, _) = volta_atras(900, 3);
    anda(&mut tr, 3, 0, 10, 0, ANTERIOR);
    // O histórico ainda com a volta desfeita (ou com o tempo da anterior).
    for velho in [DESFEITA, DESFEITA, ANTERIOR] {
        assert!(tr.push(&history(0, &[ANTERIOR, velho], true)).is_none());
        assert_eq!(ultima(&tr).0, 1, "à espera");
    }
    // Já com a volta refeita, vale.
    let l = tr.push(&history(0, &[ANTERIOR, REFEITA], true)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, REFEITA, false));
    // O mesmo com a volta já fechada com uma estimativa.
    let (mut tr, _) = volta_atras(900, 3);
    anda(&mut tr, 3, 0, 250, 0, ANTERIOR);
    assert!(ultima(&tr).2);
    tr.push(&history(0, &[ANTERIOR, DESFEITA], true));
    assert_eq!(tr.take_completed(), None);
    tr.push(&history(0, &[ANTERIOR, REFEITA], true));
    assert_eq!(tr.take_completed(), Some(2));
    assert_eq!(ultima(&tr), (2, REFEITA, false));
}

#[test]
fn when_the_erased_time_was_never_seen_only_a_new_last_lap_closes_the_lap() {
    // Flashback com a volta 2 ainda à espera do tempo: não se sabe qual era.
    let desfaz = |para: u32| {
        let mut tr = F1SessionTracker::new();
        tr.set_prompt_lap_times(true);
        tr.push(&session(1000, UID));
        anda(&mut tr, 1, 0, 1000, 500, 0);
        anda(&mut tr, 2, 0, 1000, 0, ANTERIOR);
        anda(&mut tr, 3, 0, 40, 0, ANTERIOR);
        // O tempo da volta desfeita ainda aparece uns pacotes depois do flashback.
        anda(&mut tr, 2, para, para + 20, 0, DESFEITA);
        anda(&mut tr, 2, para + 20, 1000, 35, ANTERIOR);
        anda(&mut tr, 3, 0, 5, 0, ANTERIOR);
        tr
    };
    let mut tr = desfaz(900);
    anda(&mut tr, 3, 5, 8, 0, DESFEITA);
    // O histórico pode ser o da volta desfeita: sem mais nada, não chega.
    assert!(tr.push(&history(0, &[ANTERIOR, DESFEITA], true)).is_none());
    assert!(tr.push(&history(0, &[ANTERIOR, 16_010], true)).is_none());
    assert_eq!(dadas(&tr), [(1, ANTERIOR, false)]);
    let l = tr.push(&lap_data(3, 8.0, 128, false, REFEITA)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, REFEITA, false));
}

#[test]
fn a_time_that_changes_just_before_the_line_still_counts_after_a_flashback() {
    // O pacote a mais com o número antigo (ver `meta`), numa volta retomada por um flashback.
    let (mut tr, _) = volta_atras(850, 3);
    tr.push(&lap_data(2, 1000.6, 16_044, false, REFEITA));
    let l = tr.push(&lap_data(3, 1.6, 26, false, REFEITA)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, REFEITA, false));
}
