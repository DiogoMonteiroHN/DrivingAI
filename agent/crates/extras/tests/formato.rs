//! O formato `LMEXT` v1: ida e volta, o exemplo do contrato e ficheiros hostis.

use drivingai_extras::formato::{
    self, Canais, ESTADO_BOXES, Erro, Ficheiro, MAX_COMPRIMIDO, MAX_DESCOMPRIMIDO, PAPEL_FRENTE,
    PAPEL_LIDER, PAPEL_RAPIDA, PAPEL_TRAS, Rival, comprimir, escrever, ler, ler_descomprimido,
    pontos,
};

/// Os bytes do contrato (secção 1, "Exemplo para os testes das duas pontas").
const EXEMPLO: &str = "\
4c4d45585401030046010014000514835401f82afa000dd4192eceff000083ff\
8dfff080368100000101ff696a5f605e5f5aff5b5c66080200640803000109fe\
f6060902000603090044440100000000003e0000003f00000082fffffffb0000\
00200101000100ddfe2401c8c8b4ff00000000ff280808088007";
const EXEMPLO_COMPRIMIDO: &str = "\
28b52ffd207ad103004c4d45585401030046010014000514835401f82afa000d\
d4192eceff000083ff8dfff080368100000101ff696a5f605e5f5aff5b5c6608\
0200640803000109fef6060902000603090044440100000000003e0000003f00\
000082fffffffb000000200101000100ddfe2401c8c8b4ff00000000ff280808\
088007";

const X8: u8 = u8::MAX;
const X16: u16 = u16::MAX;
const X32: u32 = u32::MAX;

fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

/// Os valores da tabela do contrato (a fingir).
fn exemplo() -> Ficheiro {
    Ficheiro {
        volta: 3,
        tempo_ms: Some(83_456),
        comprimento_m: 20,
        passo_rapido_m: 5,
        passo_lento_m: 20,
        canais: Canais {
            rpm: vec![11_000, 11_250, X16, 11_800, 11_750],
            g_lat: vec![0, -125, -240, i16::MIN, 310],
            drs: vec![0, 0, 1, 1, X8],
            motor_c: vec![105, 106],
            pneu_int_c: [vec![95, 96], vec![94, 95], vec![90, X8], vec![91, 92]],
            pressao_psi: [
                vec![2_150, 2_152],
                vec![2_148, 2_151],
                vec![2_305, X16],
                vec![2_310, 2_312],
            ],
            ..Default::default()
        },
        rivais: vec![Rival {
            carro: 6,
            volta: 3,
            papeis: PAPEL_FRENTE | PAPEL_RAPIDA,
            estado: 0,
            tempo_ms: Some(83_012),
            t: vec![0, 62, 125, X32, 250],
            v: vec![288, 289, 290, X16, 291],
            a: vec![200, 200, 180, X8, 0],
            b: vec![0, 0, 0, X8, 40],
            m: vec![8, 8, 8, i8::MIN, 7],
        }],
    }
}

/// Todos os canais e `n` rivais numa pista de `comprimento` metros, com uns pontos ausentes.
fn cheio(comprimento: u16, n: usize) -> Ficheiro {
    let (nr, nl) = pontos(comprimento, 5, 20).unwrap();
    let c8 = |n: usize, base: u8, vai: u8| -> Vec<u8> {
        (0..n)
            .map(|k| {
                if k % 17 == 3 {
                    X8
                } else {
                    base + (k as u8) % vai
                }
            })
            .collect()
    };
    let c16 = |n: usize, base: u16, vai: usize| -> Vec<u16> {
        (0..n)
            .map(|k| {
                if k % 13 == 5 {
                    X16
                } else {
                    base + (k * 37 % vai) as u16
                }
            })
            .collect()
    };
    let s16 = |n: usize, vai: usize| -> Vec<i16> {
        (0..n)
            .map(|k| {
                if k % 11 == 4 {
                    i16::MIN
                } else {
                    (k * 29 % vai) as i16 - (vai / 2) as i16
                }
            })
            .collect()
    };
    let papeis = [PAPEL_FRENTE, PAPEL_TRAS, PAPEL_LIDER, PAPEL_RAPIDA];
    Ficheiro {
        volta: 57,
        tempo_ms: Some(3_600_000),
        comprimento_m: comprimento,
        passo_rapido_m: 5,
        passo_lento_m: 20,
        canais: Canais {
            rpm: c16(nr, 1, 25_000),
            g_lat: s16(nr, 10_001),
            g_long: s16(nr, 9_001),
            ers_kj: c16(nr, 0, 10_001),
            ers_modo: c8(nr, 0, 4),
            ice_kw: s16(nr, 32_001),
            mguk_kw: s16(nr, 7_001),
            drs: c8(nr, 0, 2),
            aero: c8(nr, 0, 2),
            ultrapassagem: c8(nr, 0, 2),
            motor_c: c8(nl, 1, 249),
            pneu_sup_c: std::array::from_fn(|r| c8(nl, 60 + r as u8, 90)),
            pneu_int_c: std::array::from_fn(|r| c8(nl, 70 + r as u8, 60)),
            travao_c: std::array::from_fn(|r| c16(nl, 1 + r as u16, 1_990)),
            pressao_psi: std::array::from_fn(|r| c16(nl, 100 + r as u16, 9_890)),
        },
        rivais: (0..n)
            .map(|i| Rival {
                carro: (i * 7) as u8,
                volta: 56,
                papeis: papeis[i],
                estado: if i == 1 { ESTADO_BOXES } else { 0 },
                tempo_ms: (i != 2).then_some(91_000),
                t: (0..nr as u32).map(|k| k * 71).collect(),
                v: c16(nr, 60, 280),
                a: c8(nr, 0, 201),
                b: c8(nr, 0, 201),
                m: (0..nr).map(|k| (k % 10) as i8 - 1).collect(),
            })
            .collect(),
    }
}

#[test]
fn o_exemplo_do_contrato_escreve_se_e_le_se_byte_a_byte() {
    let bytes = hex(EXEMPLO);
    assert_eq!(bytes.len(), 122);
    assert_eq!(escrever(&exemplo()).unwrap(), bytes);
    assert_eq!(ler_descomprimido(&bytes).unwrap(), exemplo());
    assert_eq!(ler(&hex(EXEMPLO_COMPRIMIDO)).unwrap(), exemplo());
}

#[test]
fn as_mudancas_ao_exemplo_que_o_contrato_manda_recusar() {
    let certo = hex(EXEMPLO);
    for n in 0..certo.len() {
        assert!(ler_descomprimido(&certo[..n]).is_err(), "corte em {n}");
    }
    let mut a_mais = certo.clone();
    a_mais.push(0);
    assert!(ler_descomprimido(&a_mais).is_err());
    for mudancas in [
        &[(0, 0x6c)][..],
        &[(5, 0x02)],
        &[(11, 0), (12, 0)],
        &[(13, 0)],
        &[(16, 0xd4)],
        &[(17, 5)],
        &[(17, 0)],
        &[(69, 0x18)],
        &[(71, 0)],
        &[(72, 4)],
    ] {
        let mut b = certo.clone();
        for &(i, v) in mudancas {
            b[i] = v;
        }
        assert!(ler_descomprimido(&b).is_err(), "{mudancas:?}");
    }
    // Um valor impossível não estraga o ficheiro: só esse ponto fica ausente.
    let mut b = certo;
    b[43] = 0xfb;
    let mut esperado = exemplo();
    esperado.canais.motor_c[0] = X8;
    assert_eq!(ler_descomprimido(&b).unwrap(), esperado);
}

#[test]
fn ida_e_volta_com_todos_os_canais_e_de_zero_a_quatro_rivais() {
    for n in 0..=4 {
        for comprimento in [1, 4, 5, 19, 20, 5_412, 30_000] {
            let f = cheio(comprimento, n);
            assert_eq!(
                ler(&comprimir(&f).unwrap()).unwrap(),
                f,
                "{comprimento} {n}"
            );
        }
    }
}

#[test]
fn o_maior_ficheiro_possivel_tem_o_tamanho_do_contrato() {
    let bruto = escrever(&cheio(30_000, 4)).unwrap();
    assert_eq!(bruto.len(), MAX_DESCOMPRIMIDO);
    assert!(comprimir(&cheio(30_000, 4)).unwrap().len() <= MAX_COMPRIMIDO);
}

#[test]
fn ida_e_volta_so_com_rivais_e_so_com_um_canal() {
    let mut f = cheio(3_000, 2);
    f.canais = Canais::default();
    f.tempo_ms = None;
    assert_eq!(ler(&comprimir(&f).unwrap()).unwrap(), f);
    let mut f = cheio(3_000, 0);
    f.canais = Canais {
        rpm: std::mem::take(&mut f.canais.rpm),
        ..Default::default()
    };
    let lido = ler(&comprimir(&f).unwrap()).unwrap();
    assert_eq!(lido, f);
    assert!(
        lido.canais.g_lat.is_empty(),
        "um canal que não vem fica vazio"
    );
}

#[test]
fn um_canal_sem_valores_nao_vai_e_um_impossivel_vai_ausente() {
    let mut f = exemplo();
    // Tudo fora dos limites é o mesmo que não ter o canal.
    f.canais.ers_modo = vec![9; 5];
    f.canais.travao_c = std::array::from_fn(|_| vec![0; 2]);
    f.canais.rpm[0] = 25_001;
    f.rivais[0].m[0] = 9;
    f.tempo_ms = Some(3_600_001);
    let lido = ler_descomprimido(&escrever(&f).unwrap()).unwrap();
    assert!(lido.canais.ers_modo.is_empty());
    assert!(lido.canais.travao_c[0].is_empty());
    assert_eq!(lido.canais.rpm[0], X16);
    assert_eq!(lido.rivais[0].m[0], i8::MIN);
    assert_eq!(lido.tempo_ms, None);
}

#[test]
fn quem_escreve_recusa_o_que_nao_pode_ler() {
    let mut vazio = exemplo();
    vazio.canais = Canais::default();
    vazio.rivais.clear();
    assert_eq!(escrever(&vazio), Err(Erro::Vazio));
    let mut f = exemplo();
    f.canais.drs.pop();
    assert_eq!(escrever(&f), Err(Erro::Coluna("drs")));
    let mut f = exemplo();
    f.canais.pneu_int_c[2].pop();
    assert_eq!(escrever(&f), Err(Erro::Coluna("pneu_int_c")));
    let mut f = exemplo();
    f.rivais[0].v.push(1);
    assert_eq!(escrever(&f), Err(Erro::Coluna("rival")));
    let mut f = exemplo();
    f.rivais.push(f.rivais[0].clone());
    assert_eq!(escrever(&f), Err(Erro::Rival));
    let mut f = cheio(100, 4);
    f.rivais.push(Rival {
        carro: 23,
        ..f.rivais[0].clone()
    });
    assert_eq!(escrever(&f), Err(Erro::Rivais(5)));
    for comprimento in [0, 30_001, u16::MAX] {
        let mut f = exemplo();
        f.comprimento_m = comprimento;
        assert_eq!(escrever(&f), Err(Erro::Pontos));
    }
}

#[test]
fn os_rivais_escrevem_se_por_ordem_de_carro_e_volta() {
    let mut f = cheio(100, 4);
    let certo = f.clone();
    f.rivais.reverse();
    assert_eq!(ler_descomprimido(&escrever(&f).unwrap()).unwrap(), certo);
    // E um ficheiro com eles trocados recusa-se.
    let bruto = escrever(&certo).unwrap();
    let bloco = 8 + 9 * 21;
    let i = bruto.len() - 4 * bloco;
    let mut trocado = bruto[..i].to_vec();
    trocado.extend_from_slice(&bruto[i + bloco..i + 2 * bloco]);
    trocado.extend_from_slice(&bruto[i..i + bloco]);
    trocado.extend_from_slice(&bruto[i + 2 * bloco..]);
    assert_eq!(ler_descomprimido(&trocado), Err(Erro::Rival));
}

#[test]
fn ficheiros_hostis_dao_erro_sem_reservar_memoria() {
    assert!(matches!(ler(&[]), Err(Erro::Compressao(_))));
    assert!(matches!(ler(b"isto nao e zstd"), Err(Erro::Compressao(_))));
    assert_eq!(
        ler(&vec![0; MAX_COMPRIMIDO + 1]),
        Err(Erro::Grande(MAX_COMPRIMIDO + 1))
    );
    // Uma "bomba": 100 MB de zeros cabem em poucos KB. Recusa-se pelo tamanho declarado.
    let bomba = zstd::bulk::compress(&vec![0u8; 100_000_000], 9).unwrap();
    assert!(bomba.len() < MAX_COMPRIMIDO);
    assert_eq!(ler(&bomba), Err(Erro::Grande(100_000_000)));
    // Um byte acima do maior possível.
    let grande = zstd::bulk::compress(&vec![0u8; MAX_DESCOMPRIMIDO + 1], 9).unwrap();
    assert_eq!(ler(&grande), Err(Erro::Grande(MAX_DESCOMPRIMIDO + 1)));
    // Sem o tamanho declarado: não se sabe quanto reservar.
    let mut c = zstd::bulk::Compressor::new(9).unwrap();
    c.set_parameter(zstd::zstd_safe::CParameter::ContentSizeFlag(false))
        .unwrap();
    assert_eq!(
        ler(&c.compress(&hex(EXEMPLO)).unwrap()),
        Err(Erro::SemTamanho)
    );
    // Um tamanho declarado mais pequeno do que o que lá está.
    let mut mente = hex(EXEMPLO_COMPRIMIDO);
    mente[5] = 100;
    assert!(ler(&mente).is_err());
    // Cortado a meio, em todos os sítios.
    let certo = comprimir(&cheio(1_000, 2)).unwrap();
    for n in (0..certo.len()).step_by(7) {
        assert!(ler(&certo[..n]).is_err(), "corte em {n}");
    }
}

/// Muda bytes ao acaso (sempre os mesmos): ler dá erro ou um ficheiro dentro dos limites, que se
/// volta a escrever e a ler igual. Nunca *panic*.
#[test]
fn bytes_trocados_nunca_rebentam() {
    let certo = escrever(&cheio(700, 3)).unwrap();
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut acaso = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let mut lidos = 0;
    for volta in 0..4_000 {
        let mut b = certo.clone();
        for _ in 0..=acaso(4) {
            // Metade das vezes no cabeçalho, que é onde se decide tudo.
            let i = if volta % 2 == 0 {
                acaso(18)
            } else {
                acaso(b.len())
            };
            b[i] = acaso(256) as u8;
        }
        if let Ok(f) = ler_descomprimido(&b) {
            lidos += 1;
            assert!(f.rivais.len() <= 4);
            if let Ok(outra) = escrever(&f) {
                let g = ler_descomprimido(&outra).unwrap();
                assert_eq!(escrever(&g).unwrap(), outra);
            }
        }
    }
    assert!(
        lidos > 200,
        "o teste tem de passar também por ficheiros aceites"
    );
}

#[test]
fn os_erros_dizem_o_que_se_passou() {
    let texto = formato::ler(b"nada").unwrap_err().to_string();
    assert!(texto.contains("ilegível"), "{texto}");
}
