use std::io::Cursor;

use mp4::{
    AvcConfig, Bytes, FourCC, MediaConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig, TrackType,
};

use crate::clipper::{Clipper, MAX_PEDIDOS, Resultado};
use crate::gravador::{Evento, Gravador, Ritmo};
use crate::janela::{JanelaInfo, e_jogo, escolher};
use crate::join::{JoinError, join_segments, probe};
use crate::nome::{caminho_cloud, e_ficheiro_valido, e_uuid, ficheiro, tipo_do_ficheiro};
use crate::ring::{Ring, Segment};
use crate::{MAX_CLIP_BYTES, Modo, Momento, Perfil, TipoMomento, tamanho_saida};

const SPS: &[u8] = &[0x67, 0x64, 0x00, 0x1f, 0xac, 0xd9, 0x40, 0x50];
const PPS: &[u8] = &[0x68, 0xeb, 0xe3, 0xcb];

/// Um pedaço MP4 de exemplo: `imagens` amostras a 30 imagens/s (escala 90 kHz), a primeira
/// chave, cada uma com `tamanho` bytes.
fn pedaco_mp4(imagens: u32, tamanho: usize, sps: &[u8]) -> Vec<u8> {
    let config = Mp4Config {
        major_brand: FourCC::from(*b"isom"),
        minor_version: 512,
        compatible_brands: vec![FourCC::from(*b"isom")],
        timescale: 1000,
    };
    let mut w = Mp4Writer::write_start(Cursor::new(Vec::new()), &config).unwrap();
    w.add_track(&TrackConfig {
        track_type: TrackType::Video,
        timescale: 90_000,
        language: "und".into(),
        media_conf: MediaConfig::AvcConfig(AvcConfig {
            width: 1280,
            height: 720,
            seq_param_set: sps.to_vec(),
            pic_param_set: PPS.to_vec(),
        }),
    })
    .unwrap();
    for i in 0..imagens {
        let s = Mp4Sample {
            start_time: u64::from(i) * 3000,
            duration: 3000,
            rendering_offset: 0,
            is_sync: i % 30 == 0,
            bytes: Bytes::from(vec![(i % 251) as u8; tamanho]),
        };
        w.write_sample(1, &s).unwrap();
    }
    w.write_end().unwrap();
    w.into_writer().into_inner()
}

fn seg(start_ms: u64, end_ms: u64, mp4: Vec<u8>) -> Segment {
    Segment {
        start_ms,
        end_ms,
        mp4,
    }
}

/// Pedaço de 5 s (150 imagens) a começar em `start_ms`.
fn seg5(start_ms: u64) -> Segment {
    seg(start_ms, start_ms + 5_000, pedaco_mp4(150, 100, SPS))
}

// ---------- anel ----------

#[test]
fn anel_guarda_so_o_tempo_pedido() {
    let mut r = Ring::new(30_000, u64::MAX);
    for i in 0..10 {
        assert!(r.push(seg(i * 5_000, (i + 1) * 5_000, vec![1; 10])));
    }
    // 6 pedaços de 5 s cobrem os 30 s; o 7.º já não é preciso.
    assert_eq!(r.len(), 6);
    assert_eq!(r.duration_ms(), 30_000);
    assert_eq!(r.end_ms(), Some(50_000));
    assert_eq!(r.window(0, 20_000).len(), 0);
    assert_eq!(r.window(24_000, 31_000).len(), 3);
}

#[test]
fn anel_respeita_o_teto_de_memoria() {
    let mut r = Ring::new(30_000, 25);
    for i in 0..4 {
        r.push(seg(i * 5_000, (i + 1) * 5_000, vec![0; 10]));
    }
    assert_eq!(r.len(), 2);
    assert_eq!(r.bytes(), 20);
    // Um pedaço maior do que o teto fica sozinho (nunca fica vazio).
    r.push(seg(20_000, 25_000, vec![0; 100]));
    assert_eq!((r.len(), r.bytes()), (1, 100));
}

#[test]
fn anel_ignora_pedacos_invalidos() {
    let mut r = Ring::new(30_000, u64::MAX);
    assert!(!r.push(seg(0, 5_000, Vec::new())));
    assert!(!r.push(seg(5_000, 5_000, vec![1])));
    assert!(r.push(seg(5_000, 10_000, vec![1])));
    // Começa um pouco antes do fim do anterior: passa a começar nesse fim.
    assert!(r.push(seg(9_967, 15_000, vec![1])));
    assert_eq!(r.window(14_999, 15_000)[0].start_ms, 10_000);
    // Acaba antes do fim do anterior: o relógio não anda para trás.
    assert!(!r.push(seg(9_000, 14_000, vec![1])));
    r.clear();
    assert!(r.is_empty() && r.bytes() == 0);
}

// ---------- junção ----------

#[test]
fn juntar_pedacos_da_um_mp4_com_tudo_seguido() {
    let a = pedaco_mp4(150, 100, SPS);
    let b = pedaco_mp4(150, 100, SPS);
    let (mp4, n) = join_segments(&[&a, &b], MAX_CLIP_BYTES).unwrap();
    assert_eq!(n, 0..=1);
    let (ms, imagens) = probe(&mp4).unwrap();
    assert_eq!(imagens, 300);
    assert_eq!(ms, 10_000);
}

#[test]
fn juntar_larga_os_mais_antigos_se_nao_cabe() {
    // ~1 MB por pedaço; limite de ~2,3 MB com a margem das caixas: entram os últimos 2.
    let p = pedaco_mp4(150, 7_000, SPS);
    let (mp4, n) = join_segments(&[&p, &p, &p, &p], 2_400_000).unwrap();
    assert_eq!(n, 2..=3);
    assert!(mp4.len() <= 2_400_000);
    assert_eq!(probe(&mp4).unwrap().1, 300);
    // Nem um cabe.
    assert_eq!(
        join_segments(&[&p], 500_000),
        Err(JoinError::DemasiadoGrande)
    );
}

#[test]
fn juntar_so_pedacos_com_a_mesma_configuracao() {
    let outro_sps = [0x67, 0x42, 0x00, 0x1e];
    let velho = pedaco_mp4(150, 100, &outro_sps);
    let a = pedaco_mp4(150, 100, SPS);
    let b = pedaco_mp4(90, 100, SPS);
    // O jogo mudou de resolução antes de `a`: fica só `a` + `b`.
    let (mp4, n) = join_segments(&[&velho, &a, &b], MAX_CLIP_BYTES).unwrap();
    assert_eq!(n, 1..=2);
    assert_eq!(probe(&mp4).unwrap().1, 240);
}

#[test]
fn juntar_ignora_pedacos_estragados_e_nunca_rebenta() {
    let a = pedaco_mp4(150, 100, SPS);
    let mut estragado = a.clone();
    estragado.truncate(estragado.len() / 3);
    let lixo = vec![0xffu8; 64];
    let (mp4, n) = join_segments(&[&lixo, &estragado, &a], MAX_CLIP_BYTES).unwrap();
    assert_eq!(n, 2..=2);
    // O último estragado: usa os anteriores e diz quais.
    let (_, n) = join_segments(&[&a, &a, &estragado], MAX_CLIP_BYTES).unwrap();
    assert_eq!(n, 0..=1);
    assert_eq!(probe(&mp4).unwrap().1, 150);
    assert_eq!(
        join_segments(&[&lixo], MAX_CLIP_BYTES),
        Err(JoinError::Vazio)
    );
    assert_eq!(join_segments(&[], MAX_CLIP_BYTES), Err(JoinError::Vazio));
}

#[test]
fn juntar_comeca_numa_imagem_chave() {
    // Pedaço com 45 imagens; chaves nas imagens 0 e 30. Tirar a primeira chave não é
    // possível de fora, por isso confirma-se só que a primeira amostra do clip é chave.
    let a = pedaco_mp4(45, 10, SPS);
    let (mp4, _) = join_segments(&[&a], MAX_CLIP_BYTES).unwrap();
    let mut r = mp4::Mp4Reader::read_header(Cursor::new(&mp4), mp4.len() as u64).unwrap();
    let s = r.read_sample(1, 1).unwrap().unwrap();
    assert!(s.is_sync);
}

// ---------- pedidos ----------

#[test]
fn clip_sai_quando_ha_video_depois_do_momento() {
    let mut c = Clipper::new(Perfil::normal());
    for i in 0..4 {
        assert!(c.push(seg5(i * 5_000)).is_empty());
    }
    // Momento aos 19 s: o clip precisa de vídeo até aos 22 s.
    assert!(c.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 19_000
    }));
    assert_eq!(c.push(seg5(20_000)).len(), 1);
}

#[test]
fn clip_cobre_antes_e_depois_do_momento() {
    let mut c = Clipper::new(Perfil::normal());
    for i in 0..4 {
        c.push(seg5(i * 5_000));
    }
    c.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 19_000,
    });
    let r = c.push(seg5(20_000));
    let Resultado::Pronto(clip) = &r[0] else {
        panic!("{r:?}")
    };
    // De 7 s (19 − 12) até 22 s (19 + 3): entram os pedaços que tocam esse intervalo (5–25 s).
    assert_eq!((clip.de_ms, clip.ate_ms), (5_000, 25_000));
    assert!(clip.duracao_ms() <= crate::MAX_CLIP_MS);
    assert_eq!(probe(&clip.mp4).unwrap().1, 600);
    // O mesmo momento (ou outro já coberto) não dá outro clip.
    assert!(!c.pedir(Momento {
        tipo: TipoMomento::MelhorCurva,
        quando_ms: 24_000
    }));
}

#[test]
fn momentos_colados_dao_um_so_clip_com_o_mais_importante() {
    let mut c = Clipper::new(Perfil::normal());
    c.push(seg5(0));
    assert!(c.pedir(Momento {
        tipo: TipoMomento::MelhorCurva,
        quando_ms: 4_000
    }));
    assert!(!c.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 6_000
    }));
    let r = c.push(seg5(5_000));
    assert_eq!(r.len(), 1);
    let Resultado::Pronto(clip) = &r[0] else {
        panic!()
    };
    assert_eq!(clip.momento.tipo, TipoMomento::VoltaRecorde);
}

#[test]
fn modo_leve_so_grava_os_momentos_principais() {
    let mut c = Clipper::new(Perfil::leve());
    assert_eq!(c.perfil().modo, Modo::Leve);
    assert!(!c.pedir(Momento {
        tipo: TipoMomento::MelhorCurva,
        quando_ms: 1_000
    }));
    assert!(c.pedir(Momento {
        tipo: TipoMomento::DesafioSemanal,
        quando_ms: 1_000
    }));
}

#[test]
fn pedidos_a_espera_tem_limite() {
    let mut c = Clipper::new(Perfil::normal());
    let mut aceites = 0;
    for i in 0..10 {
        if c.pedir(Momento {
            tipo: TipoMomento::MelhorCurva,
            quando_ms: i * 10_000,
        }) {
            aceites += 1;
        }
    }
    assert_eq!(aceites, MAX_PEDIDOS);
}

#[test]
fn flush_fecha_os_pedidos_com_o_que_houver() {
    let mut c = Clipper::new(Perfil::normal());
    c.push(seg5(0));
    c.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 4_000,
    });
    let r = c.flush();
    assert!(matches!(&r[..], [Resultado::Pronto(_)]));
    // Sem vídeo nenhum: falha, sem rebentar.
    let mut vazio = Clipper::new(Perfil::normal());
    vazio.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 4_000,
    });
    assert!(matches!(
        &vazio.flush()[..],
        [Resultado::Falhou {
            erro: JoinError::Vazio,
            ..
        }]
    ));
}

#[test]
fn gravador_sem_captura_entrega_clips_pela_thread() {
    let (g, fonte) = Gravador::sem_captura(Perfil::normal()).unwrap();
    g.momento(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 2_000,
    });
    // Dá tempo à thread para receber o pedido antes do pedaço (canal único, por ordem).
    assert!(fonte.enviar(seg5(0)));
    assert!(fonte.enviar(seg5(5_000)));
    let ev = g.parar();
    assert!(
        ev.iter()
            .any(|e| matches!(e, Evento::Clip(Resultado::Pronto(_)))),
        "{ev:?}"
    );
}

#[cfg(not(windows))]
#[test]
fn fora_do_windows_nao_ha_captura() {
    assert_eq!(
        Gravador::iniciar(Perfil::normal()).err(),
        Some(crate::gravador::Erro::SoWindows)
    );
}

#[test]
fn ritmo_deixa_passar_30_imagens_por_segundo() {
    let mut r = Ritmo::new(30);
    // Jogo a 144 imagens/s durante 2 s.
    let passaram = (0..288).filter(|i| r.deixa(i * 1_000_000 / 144)).count();
    assert!((59..=61).contains(&passaram), "{passaram}");
    // Depois de uma pausa, recomeça sem rajada.
    let depois = (0..144)
        .filter(|i| r.deixa(10_000_000 + i * 1_000_000 / 144))
        .count();
    assert!((29..=31).contains(&depois), "{depois}");
}

// ---------- tamanho, janela, nomes ----------

#[test]
fn tamanho_cabe_em_720p_sem_deformar() {
    assert_eq!(tamanho_saida(1920, 1080), (1280, 720));
    assert_eq!(tamanho_saida(2560, 1440), (1280, 720));
    assert_eq!(tamanho_saida(1920, 1200), (1152, 720));
    assert_eq!(tamanho_saida(3440, 1440), (1280, 536));
    // Mais pequena do que 720p: não se aumenta.
    assert_eq!(tamanho_saida(1024, 576), (1024, 576));
    assert_eq!(tamanho_saida(801, 601), (800, 600));
    assert_eq!(tamanho_saida(0, 0), (1280, 720));
}

#[test]
fn escolhe_a_maior_janela_de_um_jogo() {
    let j = |p: &str, w, h| JanelaInfo {
        processo: p.into(),
        largura: w,
        altura: h,
    };
    let janelas = [
        j("C:\\Program Files\\Chrome\\chrome.exe", 2560, 1440),
        j("F1_25.exe", 320, 200),
        j("C:\\Games\\F1 25\\F1_25.exe", 1920, 1080),
        j("explorer.exe", 1920, 1080),
    ];
    assert_eq!(escolher(&janelas), Some(2));
    assert_eq!(escolher(&janelas[..2]), None);
    assert!(e_jogo("AC2-Win64-Shipping.exe"));
    assert!(!e_jogo("notepad.exe"));
}

#[test]
fn nomes_dos_ficheiros() {
    // 21/12/2026 14:05:09 UTC
    let t = 1_797_861_909;
    let n = ficheiro(t, TipoMomento::VoltaRecorde);
    assert_eq!(n, "20261221-140509-volta-recorde.mp4");
    assert!(e_ficheiro_valido(&n));
    assert_eq!(tipo_do_ficheiro(&n), Some(TipoMomento::VoltaRecorde));
    assert_eq!(
        crate::nome::gravado_em(&n).as_deref(),
        Some("2026-12-21T14:05:09Z")
    );
    assert_eq!(crate::nome::gravado_em("x.mp4"), None);
    assert_eq!(
        ficheiro(0, TipoMomento::MelhorCurva),
        "19700101-000000-melhor-curva.mp4"
    );
    assert_eq!(
        ficheiro(951_782_400, TipoMomento::DesafioSemanal),
        "20000229-000000-desafio-semanal.mp4"
    );
    for mau in [
        "../x.mp4",
        "20261221-140509-outro.mp4",
        "20261221_140509-volta-recorde.mp4",
        "x.mp4",
        "20261221-140509-volta-recorde.mp4.exe",
    ] {
        assert!(!e_ficheiro_valido(mau), "{mau}");
    }
}

#[test]
fn caminho_na_cloud_so_com_uuids() {
    let u = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
    let c = "a1b2c3d4-0000-4000-8000-abcdefabcdef";
    assert_eq!(caminho_cloud(u, c), Some(format!("{u}/{c}.mp4")));
    assert_eq!(caminho_cloud("../etc", c), None);
    assert_eq!(
        caminho_cloud(u, "A1B2C3D4-0000-4000-8000-ABCDEFABCDEF"),
        None
    );
    assert!(e_uuid(u));
    assert!(!e_uuid("0b7c6a1e1d2f4c3b9a8e112233445566"));
}

#[test]
fn o_pior_caso_de_cada_perfil_cabe_num_clip() {
    for p in [Perfil::normal(), Perfil::leve()] {
        let janela = p.antes_ms + p.depois_ms;
        // Pedaços que uma janela pode tocar (desalinhada com os pedaços).
        let pedacos = janela.div_ceil(p.segmento_ms) + 1;
        let ms = pedacos * p.segmento_ms;
        let bytes = u64::from(p.bitrate) / 8 * ms / 1000;
        assert!(bytes + 256 * 1024 <= MAX_CLIP_BYTES, "{p:?}: {bytes}");
        assert!(ms <= crate::MAX_CLIP_MS, "{p:?}");
        // O anel tem de ter o "antes" quando o pedido se resolve (até um pedaço depois).
        assert!(p.anel_ms >= janela + p.segmento_ms, "{p:?}");
        assert!(
            p.anel_max_bytes >= u64::from(p.bitrate) / 8 * p.anel_ms / 1000,
            "{p:?}"
        );
    }
}

#[test]
fn pedido_sem_video_depois_expira_com_o_que_ha() {
    let mut c = Clipper::new(Perfil::normal());
    c.push(seg5(0));
    c.push(seg5(5_000));
    c.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 9_000,
    });
    // O jogo pausou: não chegam pedaços. Antes do prazo, nada; depois, o clip com o que há.
    assert!(c.expirar(15_000, 10_000).is_empty());
    let r = c.expirar(22_000, 10_000);
    assert!(
        matches!(&r[..], [Resultado::Pronto(clip)] if clip.ate_ms == 10_000),
        "{r:?}"
    );
}

#[test]
fn clip_diz_os_pedacos_que_usou_mesmo_com_o_ultimo_estragado() {
    let mut c = Clipper::new(Perfil::normal());
    c.push(seg5(0));
    c.push(seg5(5_000));
    c.pedir(Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms: 9_000,
    });
    let r = c.push(seg(10_000, 15_000, vec![0xff; 64]));
    let Resultado::Pronto(clip) = &r[0] else {
        panic!("{r:?}")
    };
    assert_eq!((clip.de_ms, clip.ate_ms), (0, 10_000));
}

// ---------- momentos ----------

use crate::momentos::{CurvaResumo, Detetor, MAX_POR_SESSAO, VoltaResumo};

fn volta(sessao: u32, tempo_ms: u32) -> VoltaResumo {
    VoltaResumo {
        sessao,
        condicao: "seco".into(),
        conta: true,
        tempo_ms,
        curvas: Vec::new(),
        desafio: false,
    }
}

fn tipos(m: &[Momento]) -> Vec<TipoMomento> {
    m.iter().map(|m| m.tipo).collect()
}

#[test]
fn volta_recorde_so_quando_bate_a_melhor_da_sessao() {
    let mut d = Detetor::new();
    // A primeira volta válida não é recorde.
    assert!(
        d.volta(&volta(1, 90_000), 100_000, 13_000, |_| true)
            .is_empty()
    );
    assert!(
        d.volta(&volta(1, 91_000), 191_000, 13_000, |_| true)
            .is_empty()
    );
    let m = d.volta(&volta(1, 89_500), 281_000, 13_000, |_| true);
    assert_eq!(
        m,
        vec![Momento {
            tipo: TipoMomento::VoltaRecorde,
            quando_ms: 281_000
        }]
    );
    // Voltas que não contam (inválidas, boxes, flashback) nunca são recorde.
    let mut v = volta(1, 80_000);
    v.conta = false;
    assert!(d.volta(&v, 361_000, 13_000, |_| true).is_empty());
    // Outra condição tem o seu recorde; sessão nova recomeça.
    let mut molhado = volta(1, 95_000);
    molhado.condicao = "molhado".into();
    assert!(d.volta(&molhado, 456_000, 13_000, |_| true).is_empty());
    assert!(
        d.volta(&volta(2, 99_000), 600_000, 13_000, |_| true)
            .is_empty()
    );
}

#[test]
fn melhor_curva_so_se_ainda_esta_no_anel() {
    let mut d = Detetor::new();
    let mut v = volta(1, 90_000);
    v.curvas = vec![
        CurvaResumo {
            curva: 3,
            delta_ms: Some(-400),
            saida_antes_do_fim_ms: Some(40_000),
        },
        CurvaResumo {
            curva: 9,
            delta_ms: Some(-200),
            saida_antes_do_fim_ms: Some(8_000),
        },
        CurvaResumo {
            curva: 10,
            delta_ms: Some(-100),
            saida_antes_do_fim_ms: Some(4_000),
        },
    ];
    let m = d.volta(&v, 100_000, 13_000, |_| true);
    // A curva 3 ganhou mais mas já saiu do anel; a 10 ganhou pouco: fica a 9.
    assert_eq!(
        m,
        vec![Momento {
            tipo: TipoMomento::MelhorCurva,
            quando_ms: 92_000
        }]
    );
    // Na volta seguinte, não (no máximo uma a cada 3 voltas).
    assert!(
        d.volta(&v, 190_000, 13_000, |_| true)
            .iter()
            .all(|m| m.tipo != TipoMomento::MelhorCurva)
    );
}

#[test]
fn desafio_e_teto_por_sessao() {
    let mut d = Detetor::new();
    let mut v = volta(1, 90_000);
    v.desafio = true;
    assert_eq!(
        tipos(&d.volta(&v, 100_000, 13_000, |_| true)),
        vec![TipoMomento::DesafioSemanal]
    );
    v.tempo_ms = 89_000;
    // Recorde e desafio na mesma volta: o desafio primeiro (o clipper junta-os num só).
    assert_eq!(
        tipos(&d.volta(&v, 190_000, 13_000, |_| true)),
        vec![TipoMomento::DesafioSemanal, TipoMomento::VoltaRecorde]
    );
    let mut total = 3;
    for i in 0..30 {
        v.tempo_ms -= 10;
        total += d.volta(&v, 300_000 + i * 90_000, 13_000, |_| true).len() as u32;
    }
    assert_eq!(total, MAX_POR_SESSAO);
}

// ---------- regras ----------

use crate::regras::{Elegibilidade, Motivo, Pc, elegibilidade, modo_efetivo};

#[test]
fn regras_para_pcs_fracos() {
    let forte = Pc {
        windows: true,
        codificador: Some(true),
        vram_gb: Some(8.0),
        nucleos: Some(8),
        ram_gb: Some(16.0),
        disco_livre_gb: Some(200.0),
    };
    assert_eq!(elegibilidade(&forte), Elegibilidade::Todos);
    assert_eq!(
        elegibilidade(&Pc {
            windows: false,
            ..forte
        }),
        Elegibilidade::Nao(Motivo::SoWindows)
    );
    assert_eq!(
        elegibilidade(&Pc {
            codificador: Some(false),
            ..forte
        }),
        Elegibilidade::Nao(Motivo::SemCodificador)
    );
    assert_eq!(
        elegibilidade(&Pc {
            codificador: None,
            ..forte
        }),
        Elegibilidade::Nao(Motivo::PlacaPorVerificar)
    );
    assert_eq!(
        elegibilidade(&Pc {
            disco_livre_gb: Some(3.0),
            ..forte
        }),
        Elegibilidade::Nao(Motivo::Disco)
    );
    assert_eq!(
        elegibilidade(&Pc {
            vram_gb: Some(2.0),
            ..forte
        }),
        Elegibilidade::SoLeve
    );
    assert_eq!(
        elegibilidade(&Pc {
            nucleos: Some(2),
            ..forte
        }),
        Elegibilidade::SoLeve
    );
    assert_eq!(
        elegibilidade(&Pc {
            ram_gb: None,
            ..forte
        }),
        Elegibilidade::SoLeve
    );
    // Desligados por defeito: só gravam se o piloto ligou.
    assert_eq!(
        modo_efetivo(false, Modo::Normal, Elegibilidade::Todos),
        None
    );
    assert_eq!(
        modo_efetivo(true, Modo::Normal, Elegibilidade::SoLeve),
        Some(Modo::Leve)
    );
    assert_eq!(
        modo_efetivo(true, Modo::Normal, Elegibilidade::Todos),
        Some(Modo::Normal)
    );
    assert_eq!(
        modo_efetivo(true, Modo::Leve, Elegibilidade::Nao(Motivo::Disco)),
        None
    );
}

// ---------- pasta ----------

use crate::pasta::{ErroPasta, apagar, guardar, listar};

fn pasta_temp(nome: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("lapsmate-clips-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn pasta_guarda_com_nome_unico_e_tem_teto() {
    let d = pasta_temp("teto");
    let t = 1_797_861_909;
    let a = guardar(&d, &[1; 100], t, TipoMomento::VoltaRecorde, 250).unwrap();
    let b = guardar(&d, &[2; 100], t, TipoMomento::VoltaRecorde, 250).unwrap();
    assert_ne!(a, b);
    assert!(b.ends_with("20261221-140510-volta-recorde.mp4"));
    // Cheia: não guarda, e não apaga nada.
    assert!(matches!(
        guardar(&d, &[3; 100], t, TipoMomento::MelhorCurva, 250),
        Err(ErroPasta::Cheia { usados: 200 })
    ));
    assert_eq!(listar(&d).len(), 2);
    // Outros ficheiros na pasta: nem se listam nem se apagam.
    std::fs::write(d.join("notas.txt"), b"x").unwrap();
    assert_eq!(listar(&d).len(), 2);
    assert!(apagar(&d, "notas.txt").is_err());
    assert!(apagar(&d, "../x.mp4").is_err());
    apagar(&d, "20261221-140509-volta-recorde.mp4").unwrap();
    assert_eq!(listar(&d).len(), 1);
    assert!(matches!(
        guardar(&d, &[], t, TipoMomento::MelhorCurva, 250),
        Err(ErroPasta::ClipInvalido)
    ));
    // Um parcial deixado a meio sai no arranque; outros ficheiros ficam.
    std::fs::write(d.join("20261221-140509-melhor-curva.mp4.parcial"), b"x").unwrap();
    crate::pasta::limpar_parciais(&d);
    assert!(!d.join("20261221-140509-melhor-curva.mp4.parcial").exists());
    assert!(d.join("notas.txt").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn momentos_sem_clip_nao_gastam_o_teto_e_o_recorde_e_da_sessao_toda() {
    let mut d = Detetor::new();
    // Sem gravador (clips desligados): as voltas contam para a melhor da sessão.
    assert!(
        d.volta(&volta(1, 90_000), 100_000, 13_000, |_| false)
            .is_empty()
    );
    // Já a gravar: 90,5 s não é recorde (a melhor da sessão é 90,0 s).
    assert!(
        d.volta(&volta(1, 90_500), 190_000, 13_000, |_| true)
            .is_empty()
    );
    for i in 0..30u64 {
        let _ = d.volta(
            &volta(1, 80_000 - i as u32),
            300_000 + i * 90_000,
            13_000,
            |_| false,
        );
    }
    // Os recusados não contaram: ainda há teto.
    assert_eq!(
        tipos(&d.volta(&volta(1, 70_000), 9_000_000, 13_000, |_| true)),
        vec![TipoMomento::VoltaRecorde]
    );
}

/// Num PC partilhado, o clip só é de quem tinha a conta ligada quando foi gravado.
#[test]
fn clip_so_e_do_piloto_que_o_gravou() {
    use crate::pasta::{e_do_piloto, marcar_dono};
    const ANA: &str = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
    const RUI: &str = "a1b2c3d4-0000-4000-8000-abcdefabcdef";
    let d = pasta_temp("dono");
    let t = 1_797_861_909;
    let da_ana = guardar(&d, &[1; 100], t, TipoMomento::VoltaRecorde, 1000).unwrap();
    marcar_dono(&da_ana, ANA).unwrap();
    guardar(&d, &[2; 100], t + 60, TipoMomento::VoltaRecorde, 1000).unwrap();
    let nomes: Vec<String> = listar(&d).into_iter().map(|(n, _)| n).collect();
    assert_eq!(nomes.len(), 2, "o ficheiro do dono não conta como clip");
    let de = |p: &str| nomes.iter().filter(|n| e_do_piloto(&d, n, p)).count();
    assert_eq!((de(ANA), de(RUI)), (1, 0), "sem dono não é de ninguém");
    assert!(marcar_dono(&da_ana, "../x").is_err());
    apagar(&d, &nomes[0]).unwrap();
    assert!(!d.join(format!("{}.dono", nomes[0])).exists());
    let _ = std::fs::remove_dir_all(&d);
}
