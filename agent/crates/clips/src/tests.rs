use std::io::Cursor;

use mp4::{
    AvcConfig, Bytes, FourCC, MediaConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig, TrackType,
};

use crate::clipper::{Clipper, MAX_PEDIDOS, MIN_DEPOIS_MS, Resultado};
use crate::gravador::{Evento, Gravador, Ritmo};
use crate::janela::{JOGOS, JanelaInfo, SemJanela, escolher, qual_jogo};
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
    // Havia vídeo mas nenhum pedaço se lê: diz isso, e não que não havia vídeo.
    assert!(matches!(
        join_segments(&[&lixo], MAX_CLIP_BYTES),
        Err(JoinError::PedacoInvalido(_))
    ));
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

/// Junta `extra` no fim da caixa a que `caminho` leva (os tamanhos por cima crescem).
fn acrescentar(mp4: &mut Vec<u8>, caminho: &[&[u8; 4]], extra: &[u8]) {
    let (mut de, mut tamanhos) = (0, Vec::new());
    for tipo in caminho {
        loop {
            let n = u32::from_be_bytes(mp4[de..de + 4].try_into().unwrap()) as usize;
            if &mp4[de + 4..de + 8] == *tipo {
                break;
            }
            de += n;
        }
        tamanhos.push(de);
        // Onde começam as caixas de dentro.
        de += match *tipo {
            b"stsd" => 16,
            b"avc1" => 8 + 78,
            _ => 8,
        };
    }
    let ultima = *tamanhos.last().unwrap();
    let n = u32::from_be_bytes(mp4[ultima..ultima + 4].try_into().unwrap()) as usize;
    mp4.splice(ultima + n..ultima + n, extra.iter().copied());
    for t in tamanhos {
        let n = u32::from_be_bytes(mp4[t..t + 4].try_into().unwrap()) + extra.len() as u32;
        mp4[t..t + 4].copy_from_slice(&n.to_be_bytes());
    }
}

/// O MP4 dos pedaços é escrito pelo Windows, com as caixas à maneira dele: metadados que o
/// nosso leitor não percebe não podem deitar fora o clip.
#[test]
fn juntar_le_mp4_com_metadados_que_nao_percebe() {
    let mut a = pedaco_mp4(150, 100, SPS);
    // Um `udta` com um `meta` sem `hdlr` (o crate `mp4` recusa o ficheiro inteiro).
    let meta = [&12u32.to_be_bytes()[..], b"meta", &[0; 4]].concat();
    let udta = [&20u32.to_be_bytes()[..], b"udta", &meta].concat();
    acrescentar(&mut a, &[b"moov"], &udta);
    assert!(
        mp4::Mp4Reader::read_header(Cursor::new(&a), a.len() as u64).is_err(),
        "se o crate já lê isto, `arrumar` deixou de ser preciso"
    );
    let (clip, _) = join_segments(&[&a, &a], MAX_CLIP_BYTES).unwrap();
    assert_eq!(probe(&clip).unwrap(), (10_000, 300));
}

#[test]
fn juntar_le_mp4_com_a_configuracao_do_video_fora_do_primeiro_lugar() {
    let avc1: [&[u8; 4]; 7] = [
        b"moov", b"trak", b"mdia", b"minf", b"stbl", b"stsd", b"avc1",
    ];
    let mut a = pedaco_mp4(150, 100, SPS);
    // Proporção dos pixéis (`pasp`) depois da `avcC`: lê-se sem mexer em nada.
    let pasp = [
        &16u32.to_be_bytes()[..],
        b"pasp",
        &1u32.to_be_bytes(),
        &1u32.to_be_bytes(),
    ]
    .concat();
    acrescentar(&mut a, &avc1, &pasp);
    assert_eq!(probe(&a).unwrap(), (5_000, 150));
    // A mesma caixa antes da `avcC`.
    let p = a.windows(4).position(|w| w == b"avcC").unwrap() - 4;
    let fim = a.windows(4).position(|w| w == b"pasp").unwrap() + 12;
    a[p..fim].rotate_right(16);
    assert!(
        mp4::Mp4Reader::read_header(Cursor::new(&a), a.len() as u64).is_err(),
        "se o crate já lê isto, `arrumar` deixou de ser preciso"
    );
    let (clip, _) = join_segments(&[&a, &a], MAX_CLIP_BYTES).unwrap();
    assert_eq!(probe(&clip).unwrap(), (10_000, 300));
}

#[test]
fn arrumar_nunca_rebenta_com_tamanhos_estragados() {
    let a = pedaco_mp4(30, 20, SPS);
    // Cada byte do índice estragado, um de cada vez: ou se lê ou se recusa.
    let moov = a.windows(4).position(|w| w == b"moov").unwrap();
    for i in moov..a.len() {
        for v in [0, 1, 0xff] {
            let mut b = a.clone();
            b[i] = v;
            let _ = probe(&b);
        }
    }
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
    for (i, tipo) in TipoMomento::TODOS.into_iter().enumerate() {
        let m = Momento {
            tipo,
            quando_ms: 1_000 + i as u64 * 60_000,
        };
        assert_eq!(c.pedir(m), tipo != TipoMomento::MelhorCurva, "{tipo:?}");
    }
}

/// O que se pede tarde (a ultrapassagem só se sabe uns segundos depois) ainda sai inteiro, com a
/// aproximação toda, nos dois modos e calhe onde calhar nos pedaços.
#[test]
fn uma_ultrapassagem_pedida_tarde_sai_com_o_antes_todo() {
    for perfil in [Perfil::normal(), Perfil::leve()] {
        for quando_ms in (60_000..65_000).step_by(250) {
            let mut c = Clipper::new(perfil);
            let pedida_ms = quando_ms + crate::ULTRAPASSAGEM_CHEGA_ATE_MS;
            let mut feitos = Vec::new();
            let mut pedida = false;
            for i in 0..20 {
                // O pedaço que acaba agora: o que vem a seguir ainda está a ser gravado.
                let fim = (i + 1) * 5_000;
                if !pedida && fim > pedida_ms {
                    pedida = c.pedir(Momento {
                        tipo: TipoMomento::Ultrapassagem,
                        quando_ms,
                    });
                }
                feitos.extend(c.push(seg5(i * 5_000)));
            }
            let [Resultado::Pronto(clip)] = &feitos[..] else {
                panic!("{feitos:?}")
            };
            assert!(clip.de_ms <= quando_ms - perfil.antes_ms, "{clip:?}");
            assert!(clip.ate_ms >= quando_ms + perfil.depois_ms, "{clip:?}");
            assert!(clip.duracao_ms() <= crate::MAX_CLIP_MS);
        }
    }
}

/// A chegada mostra sempre o que vem depois dela: o clip da ultrapassagem que está à espera
/// estica-se, e o que já está feito não a tapa.
#[test]
fn a_chegada_tem_sempre_os_segundos_depois() {
    use TipoMomento::{Chegada, Ultrapassagem};
    let em = |tipo, quando_ms| Momento { tipo, quando_ms };
    let clips = |r: Vec<Resultado>| -> Vec<(TipoMomento, u64, u64)> {
        r.into_iter()
            .map(|r| match r {
                Resultado::Pronto(c) => (c.momento.tipo, c.de_ms, c.ate_ms),
                Resultado::Falhou { .. } => panic!("{r:?}"),
            })
            .collect()
    };
    let nova = || {
        let mut c = Clipper::new(Perfil::normal());
        for i in 0..7 {
            c.push(seg5(i * 5_000));
        }
        c
    };
    // Passou um carro 3 s antes da meta: um só clip, com os dois.
    let mut c = nova();
    assert!(c.pedir(em(Ultrapassagem, 36_000)));
    assert!(!c.pedir(em(Chegada, 39_000)));
    assert_eq!(clips(c.push(seg5(35_000))), [], "falta até aos 42 s");
    assert_eq!(clips(c.push(seg5(40_000))), [(Chegada, 20_000, 45_000)]);
    // O clip da ultrapassagem já saiu quando chega a notícia da meta.
    let mut c = nova();
    assert!(c.pedir(em(Ultrapassagem, 34_000)));
    assert_eq!(
        clips(c.push(seg5(35_000))),
        [(Ultrapassagem, 20_000, 40_000)]
    );
    assert!(c.pedir(em(Chegada, 39_500)));
    assert_eq!(clips(c.push(seg5(40_000))), [(Chegada, 25_000, 45_000)]);
    // Com a chegada feita, outra vez o mesmo instante não dá outro clip.
    assert!(!c.pedir(em(Chegada, 39_600)));
    assert!(!c.pedir(em(TipoMomento::VoltaRecorde, 39_500)));
    // Uma fila de ultrapassagens até à meta: esticar mais cortava a primeira, e a chegada tem
    // um clip dela.
    let mut c = nova();
    assert!(c.pedir(em(Ultrapassagem, 32_000)));
    assert!(!c.pedir(em(Ultrapassagem, 35_000)));
    assert!(!c.pedir(em(Ultrapassagem, 37_000)));
    assert!(c.pedir(em(Chegada, 39_500)));
    // E com os pedidos todos ocupados também.
    let mut c = nova();
    for i in 0..MAX_PEDIDOS as u64 {
        assert!(c.pedir(em(Ultrapassagem, 40_000 + i * 10_000)));
    }
    assert!(!c.pedir(em(Ultrapassagem, 100_000)));
    assert!(c.pedir(em(Chegada, 100_000)));
}

/// Os clips de umas ultrapassagens, pedidas 5 s depois de cada uma, com os pedaços a acabar em
/// `fase_ms` e de 5 em 5 s daí para a frente.
fn clips_das_ultrapassagens(perfil: Perfil, fase_ms: u64, passagens: &[u64]) -> Vec<(u64, u64)> {
    let mut c = Clipper::new(perfil);
    let mut por_pedir = passagens.iter().copied().peekable();
    let mut feitos = Vec::new();
    for i in 0..24 {
        let inicio = fase_ms + i * 5_000;
        while let Some(quando_ms) = por_pedir.next_if(|p| p + 5_000 <= inicio + 5_000) {
            c.pedir(Momento {
                tipo: TipoMomento::Ultrapassagem,
                quando_ms,
            });
        }
        feitos.extend(c.push(seg(inicio, inicio + 5_000, pedaco_mp4(30, 10, SPS))));
    }
    feitos
        .into_iter()
        .map(|r| match r {
            Resultado::Pronto(c) => (c.de_ms, c.ate_ms),
            Resultado::Falhou { .. } => panic!("{r:?}"),
        })
        .collect()
}

/// Cada ultrapassagem vê-se inteira num clip, com os segundos depois, mesmo que o clip da
/// anterior já tenha saído.
#[test]
fn duas_ultrapassagens_seguidas_veem_se_as_duas() {
    for perfil in [Perfil::normal(), Perfil::leve()] {
        for fase in (0..5_000).step_by(250) {
            for entre in (0..=9_000).step_by(250) {
                for quantas in [2, 5] {
                    let passagens: Vec<_> = (0..quantas).map(|i| 50_000 + i * entre).collect();
                    let clips = clips_das_ultrapassagens(perfil, fase, &passagens);
                    for p in &passagens {
                        assert!(
                            clips
                                .iter()
                                .any(|(de, ate)| { de + 7_000 <= *p && p + MIN_DEPOIS_MS <= *ate }),
                            "{p} ms, {entre} ms entre elas, fase {fase}: {clips:?}"
                        );
                    }
                    // A duração que a Política de Privacidade diz.
                    assert!(
                        clips
                            .iter()
                            .all(|(de, ate)| (15_000..=25_000).contains(&(ate - de))),
                        "{clips:?}"
                    );
                    // Coladas, continuam a ser um clip só.
                    if (quantas - 1) * entre <= 3_000 {
                        assert_eq!(clips.len(), 1, "{entre} ms, fase {fase}: {clips:?}");
                    }
                }
            }
        }
    }
}

/// A captura parou e já não vem mais vídeo: outro clip só repetia o que já saiu.
#[test]
fn sem_mais_video_a_segunda_ultrapassagem_nao_repete_o_clip() {
    let (g, fonte) = Gravador::sem_captura(Perfil::leve()).unwrap();
    for i in 0..4 {
        assert!(fonte.enviar(seg5(i * 5_000)));
    }
    fonte.fim(None);
    for quando_ms in [17_000, 18_500] {
        g.momento(Momento {
            tipo: TipoMomento::Ultrapassagem,
            quando_ms,
        });
    }
    let ev = g.parar();
    let clips = ev.iter().filter(|e| matches!(e, Evento::Clip(_))).count();
    assert_eq!(clips, 1, "{ev:?}");
    assert!(ev.contains(&Evento::SemClipNovo(TipoMomento::Ultrapassagem)));
}

/// Um clip esticado com o débito verdadeiro passa dos 10 MB e perde o princípio: o primeiro
/// momento fica lá, com a aproximação.
#[test]
fn um_clip_esticado_nao_perde_o_primeiro_momento() {
    for perfil in [Perfil::normal(), Perfil::leve()] {
        let bytes = u64::from(perfil.bitrate) / 8 * perfil.segmento_ms / 1_000;
        let mp4 = pedaco_mp4(150, bytes as usize / 150, SPS);
        for quando_ms in (20_000..25_000).step_by(500) {
            let mut c = Clipper::new(perfil);
            let mut clips = Vec::new();
            for i in 0..8 {
                let inicio = i * 5_000;
                clips.extend(c.push(seg(inicio, inicio + 5_000, mp4.clone())));
                if i == 4 {
                    for mais in [0, 2_800, 5_000] {
                        c.pedir(Momento {
                            tipo: TipoMomento::Ultrapassagem,
                            quando_ms: quando_ms + mais,
                        });
                    }
                }
            }
            let [Resultado::Pronto(clip)] = &clips[..] else {
                panic!("{}", clips.len())
            };
            assert!(
                clip.de_ms + 7_000 <= quando_ms,
                "{quando_ms}: {}",
                clip.de_ms
            );
            assert!(clip.ate_ms >= quando_ms + 8_000);
            assert!(clip.mp4.len() as u64 <= MAX_CLIP_BYTES);
        }
    }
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

/// "A gravar" só com vídeo a chegar e que se leia; uma captura que acaba fica dita.
#[test]
fn a_saude_do_gravador_diz_a_verdade() {
    let (g, fonte) = Gravador::sem_captura(Perfil::normal()).unwrap();
    let espera = |ok: &dyn Fn(&crate::gravador::Saude) -> bool| {
        for _ in 0..200 {
            if ok(&g.saude()) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    };
    assert_eq!(g.saude(), crate::gravador::Saude::default());
    // Um pedaço que não se lê não é vídeo.
    fonte.enviar(seg(0, 5_000, vec![0xff; 64]));
    assert!(espera(&|s| s.falha.is_some()));
    assert_eq!(g.saude().ultimo_pedaco, None);
    fonte.falhou("o Windows não codificou".into());
    assert!(espera(
        &|s| s.falha.as_deref() == Some("o Windows não codificou")
    ));
    fonte.enviar(seg5(0));
    assert!(espera(&|s| s.ultimo_pedaco.is_some()));
    assert!(!g.saude().parou);
    // O fim nunca se perde, mesmo com a fila de eventos cheia (ninguém a lê aqui).
    for i in 0..2 * crate::gravador::MAX_EVENTOS as u64 {
        g.momento(Momento {
            tipo: TipoMomento::VoltaRecorde,
            quando_ms: 6_000 + i * 60_000,
        });
        fonte.enviar(seg5(10_000 + i * 60_000));
    }
    fonte.fim(Some("a placa gráfica reiniciou".into()));
    assert!(espera(&|s| s.parou));
    assert_eq!(
        g.saude().falha.as_deref(),
        Some("a placa gráfica reiniciou")
    );
}

/// A janela fechou logo a seguir à meta, e a volta só chega à app muito depois: o vídeo ainda
/// lá está, e o clip sai. Do que não ficou filmado não se promete clip nenhum.
#[test]
fn o_video_fica_depois_de_a_captura_parar() {
    let em = |quando_ms| Momento {
        tipo: TipoMomento::VoltaRecorde,
        quando_ms,
    };
    let (mut g, fonte) = Gravador::sem_captura(Perfil::normal()).unwrap();
    for i in 0..8 {
        fonte.enviar(seg5(i * 5_000));
    }
    // A gravar, o pedaço da meta ainda pode estar por fechar.
    assert!(g.da_clip(&em(50_000)));
    fonte.fim(None);
    g.parar_captura();
    for _ in 0..200 {
        if g.saude().parou {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(g.saude().parou);
    // 40 s de vídeo: a meta tem de lá estar, com o "antes" todo ainda no anel.
    assert_eq!(g.video_depois_ms(38_000), Some(2_000));
    let da: Vec<_> = [11_000, 16_000, 17_000, 38_000, 40_000, 41_000]
        .into_iter()
        .filter(|ms| g.da_clip(&em(*ms)))
        .collect();
    assert_eq!(da, [17_000, 38_000, 40_000]);
    // Não se espera por vídeo que já não vem.
    g.momento(em(38_000));
    let mut evs = Vec::new();
    for _ in 0..300 {
        evs.extend(g.eventos());
        if evs.iter().any(|e| matches!(e, Evento::Clip(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let clip = evs.iter().find_map(|e| match e {
        Evento::Clip(Resultado::Pronto(c)) => Some(c),
        _ => None,
    });
    let clip = clip.unwrap_or_else(|| panic!("{evs:?}"));
    assert_eq!((clip.de_ms, clip.ate_ms), (25_000, 40_000));
    // O modo leve não grava curvas, com a captura parada ou não.
    let (g, _fonte) = Gravador::sem_captura(Perfil::leve()).unwrap();
    assert!(g.da_clip(&em(20_000)));
    assert!(!g.da_clip(&Momento {
        tipo: TipoMomento::MelhorCurva,
        quando_ms: 20_000
    }));
}

/// Uma volta que chega tarde usa o vídeo de quem a filmou, e não o gravador que começou depois.
#[test]
fn a_meta_e_de_quem_a_filmou() {
    use crate::gravador::quem_filmou;
    let t0 = std::time::Instant::now();
    let parado = |pedacos: u64| {
        let (mut g, fonte) = Gravador::sem_captura(Perfil::normal()).unwrap();
        for i in 0..pedacos {
            fonte.enviar(seg5(i * 5_000));
        }
        g.parar_captura();
        for _ in 0..500 {
            if g.saude().parou {
                return g;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("a captura não parou");
    };
    let (velho, novo) = (parado(8), parado(0));
    let quem = |s| {
        let meta = t0 + std::time::Duration::from_secs(s);
        quem_filmou([&novo, &velho], meta).map(|(g, _, _)| std::ptr::eq(g, &velho))
    };
    assert_eq!(quem(38), Some(true));
    // Uma meta depois de a captura parar, ou que já saiu do anel: não há vídeo dela.
    assert_eq!(quem(45), None);
    assert_eq!(quem(13), None);
}

/// Um clip preto lê-se e junta-se como os outros: só o tamanho o denuncia.
#[test]
fn um_clip_preto_nao_passa_por_bom() {
    let clip = |bytes: usize| crate::ClipPronto {
        momento: Momento {
            tipo: TipoMomento::VoltaRecorde,
            quando_ms: 12_000,
        },
        de_ms: 0,
        ate_ms: 15_000,
        mp4: vec![0; bytes],
    };
    // 15 s a 1280×720 e 30 imagens/s com o x264 a 3500 kbit/s: preto 25 KB; imagem a mexer
    // 6,5 MB.
    assert!(clip(25_092).quase_sem_imagem());
    assert!(!clip(6_544_573).quase_sem_imagem());
    // Longe dos dois: um terço do que se pede no modo leve ainda é um clip bom.
    assert!(!clip(15 * 2_500_000 / 8 / 3).quase_sem_imagem());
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

/// Os programas a correr, como a lista do Windows os dá (só o nome do ficheiro).
fn processos() -> Vec<(u32, String)> {
    [
        (4, "System"),
        (10, "chrome.exe"),
        (20, "F1_25.exe"),
        (30, "explorer.exe"),
        (40, "Le Mans Ultimate.exe"),
    ]
    .map(|(id, n)| (id, n.to_string()))
    .to_vec()
}

fn janela(dono: u32, largura: i32, altura: i32) -> JanelaInfo {
    JanelaInfo {
        dono,
        largura,
        altura,
    }
}

#[test]
fn a_janela_do_jogo_encontra_se_pelo_numero_do_processo() {
    let janelas = [
        janela(10, 2560, 1440),
        janela(20, 320, 200),
        janela(20, 1920, 1080),
        janela(30, 1920, 1080),
    ];
    let donos = janelas.iter().map(|j| j.dono).collect();
    let abertos = crate::processos::cruzar(processos().into_iter(), donos, JOGOS);
    // Só o jogo sai daqui, com o nome da nossa lista (nunca os outros programas).
    assert_eq!(abertos, vec![(20, "f1_25.exe")]);
    assert_eq!(escolher(&janelas, &abertos), Ok(2));
    // Só a janela pequena (a de arranque, ou o jogo minimizado): não serve, e diz qual é.
    assert_eq!(
        escolher(&janelas[..2], &abertos),
        Err(SemJanela {
            pequenas: vec![("f1_25.exe", 320, 200)]
        })
    );
    // Sem o jogo: nenhuma janela, por maior que seja.
    assert_eq!(escolher(&janelas, &[]), Err(SemJanela::default()));
}

#[test]
fn a_lista_de_programas_para_no_ultimo_dono_de_uma_janela() {
    // Ir até ao fim deixaria a lista do Windows por fechar (ver `processos`).
    let mut vistos = 0;
    let lista = processos().into_iter().inspect(|_| vistos += 1);
    let abertos = crate::processos::cruzar(lista, [10, 20].into(), JOGOS);
    assert_eq!(abertos.len(), 1);
    assert_eq!(vistos, 3);
    // Sem janelas nenhumas, nem se começa.
    assert!(crate::processos::cruzar(processos().into_iter(), [].into(), JOGOS).is_empty());
}

#[test]
fn nomes_dos_jogos_sem_maiusculas_nem_caminho() {
    assert_eq!(
        qual_jogo("C:\\Games\\F1 25\\F1_25.exe", JOGOS),
        Some("f1_25.exe")
    );
    assert!(qual_jogo("AC2-Win64-Shipping.exe", JOGOS).is_some());
    assert!(qual_jogo("notepad.exe", JOGOS).is_none());
    assert!(qual_jogo("", JOGOS).is_none());
}

#[test]
fn o_aviso_de_janela_por_encontrar_so_fala_de_jogos_conhecidos() {
    let nada = SemJanela::default().to_string();
    assert!(nada.contains("f1_25.exe"), "{nada}");
    let pequena = SemJanela {
        pequenas: vec![("f1_25.exe", 160, 28)],
    }
    .to_string();
    assert!(pequena.contains("f1_25.exe 160×28"), "{pequena}");
}

/// O antitrapaça da EA protege o processo do jogo, e a regra do projeto é nunca lhe tocar.
/// Este teste lê o nosso código e falha se alguém voltar a usar uma chamada que abra o
/// processo de outro programa (foi o que deixou o F1 25 sem clips na 0.2.1).
#[test]
fn nunca_se_abre_o_processo_de_outro_programa() {
    // Partidos ao meio para este ficheiro não se apanhar a si próprio.
    let proibidos = [
        concat!("process_", "name"),
        concat!("Open", "Process"),
        concat!("PROCESS_", "VM_READ"),
        concat!("PROCESS_", "QUERY"),
        concat!("GetModule", "BaseName"),
        concat!("GetModule", "FileNameEx"),
        concat!("ReadProcess", "Memory"),
        concat!("EnumProcess", "Modules"),
        concat!("QueryFullProcess", "ImageName"),
        concat!("SetWindows", "Hook"),
        // `winsafe`: abrir processos, e as listas (módulos, memória) que os abrem.
        concat!("HPRO", "CESS::"),
        concat!("SNAP", "MODULE"),
        concat!("SNAP", "HEAPLIST"),
        concat!("SNAP", "ALL"),
        // `sysinfo`: abre todos os processos que atualiza (só damos o nosso).
        concat!("ProcessesToUpdate", "::All"),
        concat!("new_", "all("),
        concat!("refresh_", "all("),
    ];
    let agente = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut pastas = vec![agente.join("app/src")];
    for c in std::fs::read_dir(agente.join("crates")).unwrap() {
        let c = c.unwrap().path();
        pastas.extend(["src", "tests", "examples"].map(|p| c.join(p)));
    }
    let (mut lidos, mut maus) = (0, Vec::new());
    while let Some(p) = pastas.pop() {
        let Ok(entradas) = std::fs::read_dir(&p) else {
            continue;
        };
        for e in entradas {
            let e = e.unwrap().path();
            if e.is_dir() {
                pastas.push(e);
                continue;
            }
            if e.extension().is_none_or(|x| x != "rs") {
                continue;
            }
            lidos += 1;
            let texto = std::fs::read_to_string(&e).unwrap();
            for (n, linha) in texto.lines().enumerate() {
                // Os comentários podem dizer o que não se usa.
                let codigo = linha.split("//").next().unwrap_or("");
                for m in proibidos.iter().filter(|m| codigo.contains(*m)) {
                    maus.push(format!("{}:{}: {m}", e.display(), n + 1));
                }
            }
        }
    }
    // Se as pastas mudarem de sítio, o teste não pode passar sem ter lido nada.
    assert!(lidos > 100, "só li {lidos} ficheiros");
    assert!(
        maus.is_empty(),
        "abre o processo de outro programa:\n{}",
        maus.join("\n")
    );
}

#[test]
fn nomes_dos_ficheiros() {
    // 21/12/2026 14:05:09 UTC
    let t = 1_797_861_909;
    // Os nomes vão para a base de dados: não mudam.
    let slugs = TipoMomento::TODOS.map(TipoMomento::slug);
    assert_eq!(
        slugs,
        [
            "chegada",
            "ultrapassagem",
            "desafio-semanal",
            "volta-recorde",
            "melhor-curva"
        ]
    );
    for tipo in TipoMomento::TODOS {
        assert_eq!(tipo_do_ficheiro(&ficheiro(t, tipo)), Some(tipo));
    }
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
        // E quando a volta chega à app: até ~20 s depois da meta (com 30 s de anel, o modo
        // leve nunca gravava uma volta que chegasse aos 20 s).
        assert!(p.max_atras_ms() >= crate::VOLTA_CHEGA_ATE_MS, "{p:?}");
        // As ultrapassagens chegam muito antes.
        assert!(
            p.max_atras_ms() >= crate::ULTRAPASSAGEM_CHEGA_ATE_MS + 10_000,
            "{p:?}"
        );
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

use crate::momentos::{CurvaResumo, Detetor, MAX_POR_SESSAO, TipoSessao, VoltaResumo};

fn volta(sessao: u32, tempo_ms: u32) -> VoltaResumo {
    VoltaResumo {
        sessao,
        tipo: TipoSessao::Livre,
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
    // Dois momentos na mesma volta são um só clip.
    let mut com_clip = 2;
    for i in 0..30 {
        v.tempo_ms -= 10;
        let m = d.volta(&v, 300_000 + i * 90_000, 13_000, |_| true);
        com_clip += u32::from(!m.is_empty());
    }
    assert_eq!(com_clip, MAX_POR_SESSAO);
}

/// "Já gravei os 10 clips desta sessão" só com 10 clips feitos: quando a melhor curva cai na
/// volta recorde, os dois momentos dão um só. Com o detetor e o anel verdadeiros.
#[test]
fn o_teto_conta_clips_e_nao_momentos() {
    let mut d = Detetor::new();
    let mut c = Clipper::new(Perfil::normal());
    let (mut feitos, mut com_curva, mut teto_a) = (0, 0, None);
    for n in 0..14u32 {
        let meta = 40_000 + u64::from(n) * 60_000;
        let mut v = volta(1, 90_000 - n * 100);
        v.curvas = vec![CurvaResumo {
            curva: 9,
            delta_ms: Some(-200),
            saida_antes_do_fim_ms: Some(3_000),
        }];
        for i in 0..8 {
            assert!(c.push(seg5(meta - 38_000 + i * 5_000)).is_empty());
        }
        let m = d.volta(&v, meta, 13_000, |_| true);
        com_curva += usize::from(m.len() == 2);
        for m in m {
            c.pedir(m);
        }
        let prontos = c.push(seg5(meta + 2_000));
        assert!(prontos.iter().all(|r| matches!(r, Resultado::Pronto(_))));
        feitos += prontos.len() as u32;
        if d.sem_clip() == Some(SemClip::Teto) {
            teto_a.get_or_insert((n, feitos));
        }
    }
    assert!(com_curva >= 2, "o teste não juntou momentos");
    // A primeira volta só dá clip por causa da curva; 10 voltas, 10 clips.
    assert_eq!(teto_a, Some((10, MAX_POR_SESSAO)));
    assert_eq!(feitos, MAX_POR_SESSAO);
    // Um que se perdeu (disco, pasta cheia) dá lugar a outro.
    d.perdeu_se();
    let m = d.volta(&volta(1, 80_000), 2_000_000, 13_000, |_| true);
    assert_eq!(tipos(&m), vec![TipoMomento::VoltaRecorde]);
}

/// Numa corrida contam as ultrapassagens e a chegada: as voltas só com o desafio semanal, ou num
/// jogo em que não se veem as ultrapassagens (e aí nunca a melhor curva).
#[test]
fn numa_corrida_as_voltas_nao_dao_clips() {
    let da = |tipo, desafio| {
        let mut d = Detetor::new();
        let mut v = volta(1, 90_000);
        (v.tipo, v.desafio) = (tipo, desafio);
        v.curvas = vec![CurvaResumo {
            curva: 9,
            delta_ms: Some(-400),
            saida_antes_do_fim_ms: Some(3_000),
        }];
        let _ = d.volta(&v, 100_000, 13_000, |_| true);
        let primeira = d.sem_clip();
        v.tempo_ms = 89_000;
        let m = tipos(&d.volta(&v, 190_000, 13_000, |_| true));
        v.conta = false;
        let _ = d.volta(&v, 290_000, 13_000, |_| true);
        (primeira, m, d.sem_clip())
    };
    use TipoMomento::{DesafioSemanal, VoltaRecorde};
    assert_eq!(
        da(TipoSessao::Corrida, false),
        (Some(SemClip::Corrida), vec![], Some(SemClip::Corrida))
    );
    assert_eq!(da(TipoSessao::Corrida, true).1, [DesafioSemanal]);
    assert_eq!(
        da(TipoSessao::CorridaSemUltrapassagens, false),
        (
            Some(SemClip::PrimeiraVolta),
            vec![VoltaRecorde],
            Some(SemClip::NaoConta)
        )
    );
    let (primeira, m, _) = da(TipoSessao::Livre, false);
    assert_eq!(primeira, None, "a melhor curva");
    assert_eq!(m, [VoltaRecorde]);
}

/// Uma corrida com o detetor e o anel verdadeiros: duas ultrapassagens coladas são um clip e
/// contam como um, e com o teto cheio a chegada grava-se na mesma.
#[test]
fn ultrapassagens_ate_ao_teto_e_a_chegada_na_mesma() {
    use TipoMomento::{Chegada, Ultrapassagem};
    let mut d = Detetor::new();
    let mut c = Clipper::new(Perfil::normal());
    let mut feitos = Vec::new();
    let mut gravado = 0;
    let mut dar = |d: &mut Detetor, tipo, quando_ms: u64| {
        let atraso = if tipo == Chegada { 0 } else { 5_000 };
        while gravado + 5_000 <= quando_ms + atraso {
            feitos.extend(c.push(seg5(gravado)));
            gravado += 5_000;
        }
        let m = Momento { tipo, quando_ms };
        let sim = d.momento(1, &m, |_| true);
        if sim && !c.pedir(m) {
            d.perdeu_se();
        }
        (sim, d.sem_clip(), feitos.len())
    };
    // Duas coladas, de 30 em 30 s, até ao teto.
    let n = u64::from(MAX_POR_SESSAO);
    for i in 0..n {
        for t in [0, 1_500] {
            let (sim, porque, _) = dar(&mut d, Ultrapassagem, 60_000 + i * 30_000 + t);
            // Com 10 pedidos, já não se pergunta se a seguinte se juntava.
            assert_eq!(sim, i + 1 < n || t == 0, "{i} {t}");
            assert_eq!(porque, (!sim).then_some(SemClip::Teto));
        }
    }
    let (sim, porque, clips) = dar(&mut d, Ultrapassagem, 500_000);
    assert_eq!((sim, porque), (false, Some(SemClip::Teto)));
    assert_eq!(clips, MAX_POR_SESSAO as usize, "um por cada par");
    // Uma volta fechada no meio não muda nada.
    let mut v = volta(1, 80_000);
    v.tipo = TipoSessao::Corrida;
    assert!(d.volta(&v, 510_000, 13_000, |_| true).is_empty());
    assert!(dar(&mut d, Chegada, 600_000).0);
    for i in 0..3 {
        feitos.extend(c.push(seg5(600_000 + i * 5_000)));
    }
    assert_eq!(feitos.len(), MAX_POR_SESSAO as usize + 1);
    let Some(Resultado::Pronto(ultimo)) = feitos.last() else {
        panic!("{feitos:?}")
    };
    assert_eq!(ultimo.momento.tipo, Chegada);
    assert!(ultimo.de_ms <= 588_000 && ultimo.ate_ms >= 603_000);
}

/// Numa corrida, o primeiro momento pode chegar antes da primeira volta: é ele que diz que a
/// sessão é outra.
#[test]
fn cada_sessao_tem_o_seu_teto() {
    let mut d = Detetor::new();
    let m = Momento {
        tipo: TipoMomento::Ultrapassagem,
        quando_ms: 100_000,
    };
    for sessao in [1, 2] {
        let sim = (0..30).filter(|_| d.momento(sessao, &m, |_| true)).count();
        assert_eq!(sim, MAX_POR_SESSAO as usize, "sessão {sessao}");
    }
}

#[test]
fn uma_corrida_sem_ultrapassagens_tem_a_chegada() {
    let mut d = Detetor::new();
    let mut v = volta(1, 90_000);
    v.tipo = TipoSessao::Corrida;
    for i in 0..5 {
        v.tempo_ms -= 500;
        assert!(
            d.volta(&v, 100_000 + i * 90_000, 13_000, |_| true)
                .is_empty()
        );
        assert_eq!(d.sem_clip(), Some(SemClip::Corrida));
    }
    let m = Momento {
        tipo: TipoMomento::Chegada,
        quando_ms: 600_000,
    };
    // Sem vídeo dela (os clips acabaram de se ligar), diz-se.
    assert!(!d.momento(1, &m, |_| false));
    assert_eq!(d.sem_clip(), Some(SemClip::SemVideo));
    assert!(d.momento(1, &m, |_| true));
    assert_eq!(d.sem_clip(), None);
}

/// Um pedido que se junta a outro clip diz-se à app, para não gastar o teto.
#[test]
fn o_gravador_diz_quando_um_pedido_nao_da_outro_clip() {
    let (g, fonte) = Gravador::sem_captura(Perfil::leve()).unwrap();
    for quando_ms in [2_000, 4_000] {
        g.momento(Momento {
            tipo: TipoMomento::Ultrapassagem,
            quando_ms,
        });
    }
    assert!(fonte.enviar(seg5(0)));
    assert!(fonte.enviar(seg5(5_000)));
    let ev = g.parar();
    assert!(
        matches!(
            &ev[..],
            [
                Evento::SemClipNovo(TipoMomento::Ultrapassagem),
                Evento::Clip(Resultado::Pronto(_))
            ]
        ),
        "{ev:?}"
    );
}

#[test]
fn diz_porque_uma_volta_nao_deu_clip() {
    use crate::momentos::SemClip;
    let mut d = Detetor::new();
    assert_eq!(d.sem_clip(), None);
    let mut da = |v: &VoltaResumo, ha_video: bool| {
        let n = d.volta(v, 100_000, 13_000, |_| ha_video).len();
        (n, d.sem_clip())
    };
    let mut anulada = volta(1, 80_000);
    anulada.conta = false;
    assert_eq!(da(&anulada, true), (0, Some(SemClip::NaoConta)));
    assert_eq!(
        da(&volta(1, 90_000), true),
        (0, Some(SemClip::PrimeiraVolta))
    );
    assert_eq!(da(&volta(1, 91_000), true), (0, Some(SemClip::NaoMelhorou)));
    assert_eq!(da(&volta(1, 89_000), false), (0, Some(SemClip::SemVideo)));
    assert_eq!(da(&volta(1, 88_000), true), (1, None));
    for i in 1..MAX_POR_SESSAO {
        assert_eq!(da(&volta(1, 88_000 - i), true), (1, None));
    }
    assert_eq!(da(&volta(1, 80_000), true), (0, Some(SemClip::Teto)));
    // A primeira volta à chuva, depois de voltas em seco, não é a primeira da sessão.
    let mut chuva = volta(1, 99_000);
    chuva.condicao = "molhado".into();
    assert_eq!(da(&chuva, true), (0, Some(SemClip::PrimeiraNaCondicao)));
    chuva.sessao = 2;
    assert_eq!(da(&chuva, true), (0, Some(SemClip::PrimeiraVolta)));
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

// ---------- vigia ----------

use crate::gravador::{Erro, Saude};
use crate::momentos::SemClip;
use crate::vigia::{Linhas, OUTRA_JANELA, Passo, SEM_VIDEO, Situacao, Ultimo, Vigia};
use std::time::{Duration, Instant};

fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Uma captura que o Windows recusa sempre: tenta-se outra vez, cada vez com mais calma, e
/// a janela diz que foi recusada (nunca "a gravar").
#[test]
fn captura_recusada_volta_a_tentar_com_calma() {
    let t0 = Instant::now();
    let mut v = Vigia::default();
    let mut tentativas = Vec::new();
    for i in 0..400 {
        if v.passo(t0 + s(i), true, None) == Passo::Comecar {
            tentativas.push(i);
            v.arrancou(t0 + s(i), Err(&Erro::Captura("não".into())));
            assert_eq!(v.situacao(true, None), Situacao::Recusada);
        }
    }
    assert_eq!(tentativas, [0, 5, 20, 50, 110, 170, 230, 290, 350]);
}

#[test]
fn jogo_sem_janela_procura_de_15_em_15_segundos() {
    let t0 = Instant::now();
    let mut v = Vigia::default();
    let mut tentativas = Vec::new();
    for i in 0..60 {
        if v.passo(t0 + s(i), true, None) == Passo::Comecar {
            tentativas.push(i);
            v.arrancou(t0 + s(i), Err(&Erro::SemJanela(SemJanela::default())));
        }
        assert_eq!(v.situacao(true, None), Situacao::SemJanela);
    }
    assert_eq!(tentativas, [0, 15, 30, 45]);
    // Encontrou: a preparar, e só "a gravar" com o primeiro vídeo.
    let t = t0 + s(60) + OUTRA_JANELA;
    assert_eq!(v.passo(t, true, None), Passo::Comecar);
    v.arrancou(t, Ok(()));
    let mut saude = Saude::default();
    assert_eq!(v.situacao(true, Some(&saude)), Situacao::AArrancar);
    saude.ultimo_pedaco = Some(s(1));
    assert_eq!(v.situacao(true, Some(&saude)), Situacao::AGravar);
}

/// Era o que acontecia na 0.2.1: a captura parava e a janela dizia "a gravar" até ao fim.
#[test]
fn captura_que_para_recomeca() {
    let t0 = Instant::now();
    let mut v = Vigia::default();
    assert_eq!(v.passo(t0, true, None), Passo::Comecar);
    v.arrancou(t0, Ok(()));
    let bem = Saude {
        ultimo_pedaco: Some(s(2)),
        ..Saude::default()
    };
    for i in 1..70 {
        assert_eq!(v.passo(t0 + s(i), true, Some(&bem)), Passo::Nada);
    }
    // A placa gráfica reiniciou.
    let morto = Saude {
        parou: true,
        falha: Some("dispositivo perdido".into()),
        ..bem.clone()
    };
    assert_ne!(v.situacao(true, Some(&morto)), Situacao::AGravar);
    let t = t0 + s(70);
    assert_eq!(
        v.passo(t, true, Some(&morto)),
        Passo::Largar(Some("dispositivo perdido".into()))
    );
    assert_eq!(v.situacao(true, None), Situacao::Recusada);
    assert_eq!(v.passo(t + s(4), true, None), Passo::Nada);
    assert_eq!(v.passo(t + s(5), true, None), Passo::Comecar);
    v.arrancou(t + s(5), Ok(()));
    // Só volta a dizer que está bem quando sai vídeo.
    assert_eq!(
        v.situacao(true, Some(&Saude::default())),
        Situacao::Recusada
    );
    assert_eq!(v.situacao(true, Some(&bem)), Situacao::AGravar);
    // A janela fechou sem erro (mudou de modo de ecrã): espera curta, e não é uma falha.
    let mut v = Vigia::default();
    v.arrancou(t0, Ok(()));
    let fechou = Saude {
        parou: true,
        ..Saude::default()
    };
    assert_eq!(v.passo(t0, true, Some(&fechou)), Passo::Largar(None));
    assert_eq!(v.situacao(true, None), Situacao::AArrancar);
    assert_eq!(v.passo(t0 + s(5), true, None), Passo::Comecar);
}

/// O piloto fechou o jogo a meio (ou ele foi abaixo): não é um jogo a enviar dados sem janela,
/// a linha dos registos que diz porque é que a 0.2.1 não gravava. Os números são de uma
/// simulação: o último pacote aos 101 s, a janela a fechar aos 102 s.
#[test]
fn fechar_o_jogo_nao_passa_por_janela_que_falta() {
    let t0 = Instant::now();
    let mut v = Vigia::default();
    v.arrancou(t0, Ok(()));
    let fechou = Saude {
        ultimo_pedaco: Some(s(0)),
        parou: true,
        falha: None,
    };
    let a_chegar = |i: u64| i <= 103;
    assert_eq!(
        v.passo(t0 + s(102), a_chegar(102), Some(&fechou)),
        Passo::Largar(None)
    );
    assert_eq!(v.situacao(a_chegar(102), None), Situacao::AArrancar);
    for i in 103..132 {
        assert_eq!(v.passo(t0 + s(i), a_chegar(i), None), Passo::Nada, "{i} s");
        if !a_chegar(i) {
            assert_eq!(v.situacao(false, None), Situacao::EsperaJogo, "{i} s");
        }
    }
    // Era só uma pausa com a janela a mudar: com dados outra vez, grava-se logo.
    assert_eq!(v.passo(t0 + s(132), true, None), Passo::Comecar);
    // Em pausa com o gravador a correr, continua a gravar.
    let bem = Saude {
        ultimo_pedaco: Some(s(4)),
        ..Saude::default()
    };
    assert_eq!(v.situacao(false, Some(&bem)), Situacao::AGravar);
}

/// A captura corre mas não sai vídeo (janela protegida, codificador encravado): não é gravar.
#[test]
fn gravador_sem_video_larga_se_mas_so_com_o_jogo_a_enviar() {
    let t0 = Instant::now();
    let mut v = Vigia::default();
    v.arrancou(t0, Ok(()));
    let nada = Saude::default();
    // Em pausa (sem dados) pode não haver imagens novas: não conta.
    for i in 0..120 {
        assert_eq!(v.passo(t0 + s(i), false, Some(&nada)), Passo::Nada);
    }
    let volta = t0 + s(119);
    assert_eq!(
        v.passo(volta + SEM_VIDEO - s(1), true, Some(&nada)),
        Passo::Nada
    );
    let Passo::Largar(Some(porque)) = v.passo(volta + SEM_VIDEO, true, Some(&nada)) else {
        panic!("continuou com um gravador que não grava")
    };
    assert!(porque.contains("sem vídeo"), "{porque}");
    // Saiu vídeo e deixou de sair: o mesmo, com o motivo que se souber.
    let mut v = Vigia::default();
    v.arrancou(t0, Ok(()));
    let velho = Saude {
        ultimo_pedaco: Some(SEM_VIDEO),
        falha: Some("o codificador do Windows não acabou".into()),
        parou: false,
    };
    let r = v.passo(t0 + s(100), true, Some(&velho));
    assert!(
        matches!(&r, Passo::Largar(Some(p)) if p.contains("não acabou")),
        "{r:?}"
    );
}

#[test]
fn a_hora_da_meta_sobrevive_a_uma_pausa() {
    let t0 = Instant::now();
    let mut l = Linhas::default();
    let tempo = s(90);
    l.ver(Some(4), t0);
    l.ver(Some(5), t0 + s(90));
    // Pausa de 10 s logo depois da meta, antes de a volta 4 chegar à app (0.2.1: perdia-se a
    // hora, ou ficava a de depois da pausa, e não havia clip).
    for i in 93..103 {
        l.ver(None, t0 + s(i));
    }
    l.ver(Some(5), t0 + s(103));
    assert_eq!(l.fim(4, tempo, t0 + s(110)), Some(t0 + s(90)));
    // A volta 5 mudou durante uma pausa: não se sabe a hora certa, não se inventa.
    l.ver(None, t0 + s(180));
    l.ver(Some(6), t0 + s(300));
    assert_eq!(l.fim(5, tempo, t0 + s(310)), None);
}

#[test]
fn a_ultima_volta_da_corrida_acaba_no_tempo_dela() {
    let t0 = Instant::now();
    let mut l = Linhas::default();
    // A volta já ia a meio quando a app abriu: não se sabe quando começou.
    l.ver(Some(9), t0);
    assert_eq!(l.fim(9, s(90), t0 + s(200)), None);
    l.ver(Some(10), t0 + s(30));
    // Não há volta 11.
    assert_eq!(l.fim(10, s(90), t0 + s(125)), Some(t0 + s(120)));
    // Ainda não podia ter acabado, ou houve uma pausa a meio: não se sabe.
    assert_eq!(l.fim(10, s(90), t0 + s(100)), None);
    l.ver(None, t0 + s(60));
    l.ver(Some(10), t0 + s(65));
    assert_eq!(l.fim(10, s(90), t0 + s(125)), None);
    // Outra sessão: a volta 1 nova não usa a passagem antiga de uma volta 2.
    let mut l = Linhas::default();
    for (i, n) in [1, 2, 3, 1].into_iter().enumerate() {
        l.ver(Some(n), t0 + s(100 * i as u64));
    }
    assert_eq!(l.fim(1, s(90), t0 + s(395)), Some(t0 + s(390)));
}

#[test]
fn o_ultimo_clip_fica_a_vista_ate_haver_outro_ou_um_problema() {
    let clip = Ultimo::Guardado {
        tipo: TipoMomento::VoltaRecorde,
        unix_s: 1,
    };
    for m in [
        SemClip::NaoConta,
        SemClip::PrimeiraVolta,
        SemClip::PrimeiraNaCondicao,
        SemClip::NaoMelhorou,
    ] {
        let normal = Ultimo::Sem(m);
        assert_eq!(normal.depois_de(None), normal);
        assert_eq!(normal.depois_de(Some(clip)), clip);
        assert_eq!(normal.depois_de(Some(Ultimo::SemImagem)), Ultimo::SemImagem);
    }
    // Numa corrida, "ainda sem clips" só se diz enquanto não aconteceu nada.
    let corrida = Ultimo::Sem(SemClip::Corrida);
    assert_eq!(corrida.depois_de(None), corrida);
    for antes in [clip, Ultimo::Sem(SemClip::Teto), Ultimo::Perdido] {
        assert_eq!(corrida.depois_de(Some(antes)), antes);
    }
    for problema in [
        Ultimo::Sem(SemClip::SemVideo),
        Ultimo::Sem(SemClip::Teto),
        Ultimo::SemImagem,
        Ultimo::Perdido,
        Ultimo::Cheia,
    ] {
        assert_eq!(problema.depois_de(Some(clip)), problema);
        assert_eq!(clip.depois_de(Some(problema)), clip);
    }
}
