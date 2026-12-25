//! O gravador numa corrida **sintética** (nada disto são dados reais): o caminho normal e os
//! casos especiais da secção 5 do contrato.

mod comum;

use comum::simulador::Opcoes;
use comum::{Banco, ESTADO_CARRO, LAP_DATA_CARRO, TELEMETRIA_CARRO, conferir_carro, id};
use drivingai_extras::formato::{
    ESTADO_BOXES, Ficheiro, PAPEL_FRENTE, PAPEL_LIDER, PAPEL_RAPIDA, PAPEL_TRAS, Valor, comprimir,
    ler,
};
use drivingai_telemetry_f1::{HEADER_SIZE, Packet, parse};
use serde_json::Value;

/// Uma pista pequena, para os testes correrem depressa.
fn curta() -> Opcoes {
    Opcoes {
        pista_m: 2_000,
        ..Opcoes::default()
    }
}

fn sem<T: Valor>(c: &[T]) -> usize {
    c.iter().filter(|v| v.ausente()).count()
}

fn numeros(v: &Value) -> Vec<Option<i64>> {
    v.as_array()
        .map(|l| l.iter().map(Value::as_i64).collect())
        .unwrap_or_default()
}

fn carro(q: &Value, i: usize) -> &Value {
    q["carros"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["carro"] == i)
        .unwrap_or_else(|| panic!("falta o carro {i}"))
}

fn ficheiro(b: &Banco, n: u8) -> Ficheiro {
    let f = b.extras(n).ficheiro.clone().expect("com ficheiro");
    // O que se entrega cabe sempre no formato e lê-se igual.
    assert_eq!(ler(&comprimir(&f).unwrap()).unwrap(), f);
    f
}

#[test]
fn uma_volta_normal_tem_todos_os_canais_e_os_rivais_certos() {
    // O jogador é o 8 e vai a meio do pelotão.
    let mut o = curta();
    o.jogador = 8;
    o.ritmo[8] = 0.98;
    let mut b = Banco::novo(o);
    b.ate_volta(2, 1_990.0);
    let posicoes: Vec<u8> = (0..22).map(|i| b.sim.posicao(i)).collect();
    b.ate_volta(3, 900.0);
    let f = ficheiro(&b, 2);
    assert_eq!((f.volta, f.comprimento_m), (2, 2_000));
    assert_eq!((f.passo_rapido_m, f.passo_lento_m), (5, 20));
    assert_eq!(f.tempo_ms, Some(b.sim.tempos(8)[1].0));
    let c = &f.canais;
    for (nome, n, faltam) in [
        ("rpm", c.rpm.len(), sem(&c.rpm)),
        ("g_lat", c.g_lat.len(), sem(&c.g_lat)),
        ("g_long", c.g_long.len(), sem(&c.g_long)),
        ("ers_kj", c.ers_kj.len(), sem(&c.ers_kj)),
        ("ers_modo", c.ers_modo.len(), sem(&c.ers_modo)),
        ("ice_kw", c.ice_kw.len(), sem(&c.ice_kw)),
        ("mguk_kw", c.mguk_kw.len(), sem(&c.mguk_kw)),
        ("aero", c.aero.len(), sem(&c.aero)),
        (
            "ultrapassagem",
            c.ultrapassagem.len(),
            sem(&c.ultrapassagem),
        ),
    ] {
        assert_eq!((n, faltam), (401, 0), "{nome}");
    }
    assert!(c.drs.is_empty(), "um carro de 2026 não tem DRS");
    assert_eq!((c.motor_c.len(), sem(&c.motor_c)), (101, 0));
    for r in 0..4 {
        assert_eq!(sem(&c.pneu_sup_c[r]), 0);
        assert_eq!(sem(&c.pneu_int_c[r]), 0);
        assert_eq!(sem(&c.travao_c[r]), 0);
        assert_eq!(sem(&c.pressao_psi[r]), 0);
    }
    assert!(c.rpm.iter().all(|r| (3_900..13_100).contains(r)));
    assert!(c.mguk_kw.iter().any(|&k| k < 0), "a recuperar é negativo");
    assert!(c.aero.contains(&0) && c.aero.contains(&1));

    // Os papéis: o da frente, o de trás, o líder e o da volta mais rápida.
    let papel = |p: u8| f.rivais.iter().find(|r| r.papeis & p != 0);
    let quem = |pos: u8| posicoes.iter().position(|&p| p == pos).unwrap() as u8;
    assert_eq!(papel(PAPEL_FRENTE).unwrap().carro, quem(posicoes[8] - 1));
    assert_eq!(papel(PAPEL_TRAS).unwrap().carro, quem(posicoes[8] + 1));
    assert_eq!(papel(PAPEL_LIDER).unwrap().carro, quem(1));
    let rapida = papel(PAPEL_RAPIDA).unwrap();
    let melhor = (0..22)
        .filter(|&i| i != 21)
        .flat_map(|i| b.sim.tempos(i))
        .map(|(ms, _)| ms)
        .min()
        .unwrap();
    // Quem fez a volta mais rápida pode ter feito melhor depois de esta volta sair.
    assert!(rapida.tempo_ms.unwrap() >= melhor);
    for r in &f.rivais {
        let oficial = b.sim.tempos(usize::from(r.carro))[usize::from(r.volta) - 1].0;
        assert_eq!(r.tempo_ms, Some(oficial), "carro {}", r.carro);
        assert_eq!(sem(&r.t), 0);
        assert!(r.t.windows(2).all(|w| w[0] <= w[1]), "o tempo só avança");
        // Nunca passa do tempo oficial da volta (com 1 ms de arredondamento).
        assert!(*r.t.last().unwrap() <= oficial + 1);
        assert!(r.v.iter().any(|&v| v > 200));
        assert!(r.a.contains(&200) && r.b.iter().any(|&b| b > 20 && b <= 200));
        assert!(r.m.iter().all(|m| (1..=8).contains(m)));
    }

    // A linha do carro.
    let linha = b.extras(2).carro.json().unwrap();
    conferir_carro(&linha);
    assert_eq!(linha["ini"]["comp"], 17);
    assert_eq!(linha["ini"]["caixa"], 2);
    let gasto =
        linha["ini"]["comb_kg"].as_f64().unwrap() - linha["fim"]["comb_kg"].as_f64().unwrap();
    assert!((0.5..0.8).contains(&gasto), "{gasto} kg numa volta de 2 km");
    assert!(linha.get("ers_mguh_mj").is_none(), "nunca se viu MGU-H");
    let rpm = u64::from(*c.rpm.iter().max().unwrap());
    assert!(linha["rpm_max"].as_u64().unwrap() >= rpm);
}

#[test]
fn o_quadro_tem_os_tempos_as_paragens_e_ninguem_com_nome() {
    let mut b = Banco::novo(curta());
    b.ate(&mut |_| true, |s| s.acabou());
    // O pacote 8 antes do último 11, e repetido: o resultado é o mesmo.
    let c = b.sim.classificacao();
    b.dar(&c);
    for i in 0..22 {
        let h = b.sim.historia(i);
        b.dar(&h);
    }
    let q = b.quadro();
    b.dar(&c);
    assert!(b.g.quadro().is_none(), "repetido não muda nada");
    assert_eq!(q["final"], true);
    assert_eq!(q["carros"].as_array().unwrap().len(), 22);
    for i in 0..22 {
        let c = carro(&q, i);
        let feitas = b.sim.tempos(i);
        let v = &c["voltas"];
        let t: Vec<_> = feitas.iter().map(|f| Some(i64::from(f.0))).collect();
        assert_eq!(numeros(&v["t"])[..t.len()], t[..], "carro {i}");
        for (k, s) in ["s1", "s2", "s3"].iter().enumerate() {
            let s_: Vec<_> = feitas.iter().map(|f| Some(i64::from(f.1[k]))).collect();
            assert_eq!(numeros(&v[*s])[..t.len()], s_[..]);
        }
        // O instante da meta é a soma dos tempos desde a partida (5 s), com 2 ms de folga.
        let mut soma = 5_000i64;
        for (k, m) in numeros(&v["meta"]).iter().enumerate() {
            soma += i64::from(feitas[k].0);
            assert!((m.unwrap() - soma).abs() <= 2, "carro {i}, volta {}", k + 1);
        }
        let humano = [0, 3, 7].contains(&i);
        assert_eq!(c["ia"], !humano);
        assert_eq!(c.get("numero").is_some(), !humano, "carro {i}");
        assert_eq!(c.get("piloto").is_some(), !humano);
        assert_eq!(c["equipa"], 476 + i / 2);
        assert_eq!(c.get("eu").is_some(), i == 0);
    }
    // Parou na volta 3 (já do outro lado da meta): pneus novos e mais velhos por volta.
    let eu = &carro(&q, 0)["voltas"];
    assert_eq!(numeros(&eu["box"]), [0, 0, 0, 1, 1].map(Some));
    assert_eq!(numeros(&eu["comp"]), [17, 17, 17, 18, 18].map(Some));
    assert_eq!(numeros(&eu["idade"])[..3], [0, 1, 2].map(Some));
    assert_eq!(carro(&q, 0)["paragens"], 1);
    // Desistiu na volta 2: só tem uma volta.
    let fora = carro(&q, 17);
    assert_eq!(fora["estado"], 7);
    assert_eq!(numeros(&fora["voltas"]["t"]).len(), 1);
}

#[test]
fn um_flashback_a_meio_da_volta_apaga_o_que_se_desfez() {
    let mut b = Banco::novo(curta());
    b.ate_volta(2, 600.0);
    let antes = b.sim.clone();
    // O que se vai desfazer: o motor a ferver, sinal que não pode ficar em lado nenhum.
    let mut ferver = |d: &mut Vec<u8>| {
        if id(d) == 6 {
            d[HEADER_SIZE + 38] = 200;
        }
        true
    };
    b.ate(&mut ferver, |s| s.onde(0) >= (2, 1_500.0));
    b.sim.voltar_a(&antes);
    b.ate_volta(3, 900.0);
    let f = ficheiro(&b, 2);
    assert!(
        f.canais.motor_c.iter().all(|&t| t < 150),
        "{:?}",
        f.canais.motor_c
    );
    assert_eq!(sem(&f.canais.rpm), 0, "e a volta fica inteira");
    let linha = b.extras(2).carro.json().unwrap();
    assert!(linha["motor_max_c"].as_u64().unwrap() < 150);
    // Os rivais também: nada do tempo desfeito.
    for r in &f.rivais {
        assert!(r.t.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(sem(&r.t), 0);
    }
}

#[test]
fn um_flashback_para_a_volta_anterior_reabre_a_volta_e_o_quadro_volta_atras() {
    // 300 m depois da meta (a volta 2 ainda não saiu) e 1200 m depois (já tinha saído).
    for depois in [300.0, 1_200.0] {
        let mut b = Banco::novo(curta());
        b.ate_volta(2, 1_500.0);
        let antes = b.sim.clone();
        b.ate_volta(3, depois);
        assert_eq!(b.saidas.len(), if depois > 800.0 { 2 } else { 1 });
        b.sim.voltar_a(&antes);
        b.passo(&mut |_| true);
        let q = b.quadro();
        let t = b.sim.t * 1_000.0;
        for c in q["carros"].as_array().unwrap() {
            for m in numeros(&c["voltas"]["meta"]).into_iter().flatten() {
                assert!(m as f64 <= t + 1.0, "uma meta do futuro: {m} > {t}");
            }
        }
        assert_eq!(numeros(&carro(&q, 0)["voltas"]["meta"]).len(), 1);
        b.ate_volta(3, 900.0);
        let f = ficheiro(&b, 2);
        assert_eq!(sem(&f.canais.rpm), 0, "{depois}: a volta 2 fica inteira");
        assert_eq!(f.tempo_ms, Some(b.sim.tempos(0)[1].0));
        let linha = b.extras(2).carro.json().unwrap();
        assert!(linha.get("ini").is_some() && linha.get("fim").is_some());
        // O quadro final tem os tempos do que valeu.
        b.ate(&mut |_| true, |s| s.acabou());
        for i in 0..22 {
            let h = b.sim.historia(i);
            b.dar(&h);
        }
        let q = b.quadro();
        for i in 0..22 {
            let t: Vec<_> = b
                .sim
                .tempos(i)
                .iter()
                .map(|f| Some(i64::from(f.0)))
                .collect();
            assert_eq!(numeros(&carro(&q, i)["voltas"]["t"]), t, "carro {i}");
        }
    }
}

#[test]
fn um_flashback_na_volta_1_com_a_app_aberta_desde_a_grelha_apaga_o_que_os_rivais_desfizeram() {
    // Na grelha o relógio da sessão já anda e o da volta de cada carro ainda está a zero.
    let mut b = Banco::novo(curta());
    b.ate_volta(1, 700.0);
    let antes = b.sim.clone();
    // O sinal do que se desfez: os rivais a 499 km/h (na simulação nunca passam de 325).
    let mut desfeito = |d: &mut Vec<u8>| {
        if id(d) == 6 {
            for i in 1..22 {
                let o = HEADER_SIZE + i * TELEMETRIA_CARRO;
                d[o..o + 2].copy_from_slice(&499u16.to_le_bytes());
            }
        }
        true
    };
    b.ate(&mut desfeito, |s| s.onde(0) >= (1, 1_400.0));
    b.sim.voltar_a(&antes);
    b.ate_volta(2, 900.0);
    let f = ficheiro(&b, 1);
    let da_volta_1: Vec<_> = f.rivais.iter().filter(|r| r.volta == 1).collect();
    assert!(!da_volta_1.is_empty());
    for r in da_volta_1 {
        // O ponto da costura fica entre a última amostra que vale e a primeira desfeita.
        let restos = r.v.iter().filter(|&&v| !v.ausente() && v > 330).count();
        assert!(restos <= 1, "carro {}: {restos} pontos desfeitos", r.carro);
        assert_eq!(sem(&r.v), 0, "carro {}", r.carro);
        assert!(r.t.windows(2).all(|w| w[0] <= w[1]), "carro {}", r.carro);
    }
}

#[test]
fn varios_flashbacks_seguidos_nao_deixam_restos_nem_gastam_memoria() {
    let mut b = Banco::novo(curta());
    b.ate_volta(2, 100.0);
    let memoria = b.g.bytes();
    for k in 0..6 {
        let antes = b.sim.clone();
        b.ate_volta(2 + k / 3, 700.0 + 250.0 * f64::from(k));
        b.sim.voltar_a(&antes);
        b.passo(&mut |_| true);
    }
    b.ate_volta(4, 900.0);
    assert_eq!(sem(&ficheiro(&b, 3).canais.rpm), 0);
    assert_eq!(b.memoria, memoria, "nem um byte a mais");
}

#[test]
fn com_uma_paragem_o_fim_tem_os_pneus_velhos_e_o_inicio_os_novos() {
    let mut b = Banco::novo(curta());
    b.ate_volta(5, 900.0);
    let entrada = b.extras(3).carro.json().unwrap();
    let saida = b.extras(4).carro.json().unwrap();
    conferir_carro(&entrada);
    conferir_carro(&saida);
    assert_eq!(
        (&entrada["boxes"], &saida["boxes"]),
        (&true.into(), &true.into())
    );
    assert_eq!(
        entrada["fim"]["comp"], 17,
        "a última leitura antes de entrar"
    );
    assert_eq!(entrada["fim"]["idade"], 2);
    assert_eq!(saida["ini"]["comp"], 18, "a primeira depois de sair");
    assert_eq!(saida["ini"]["idade"], 0);
    let gasto = |l: &Value| l["desg"][0].as_f64().unwrap();
    assert!(gasto(&saida["ini"]) < 0.3 && gasto(&entrada["fim"]) > 1.0);
    assert_eq!(b.extras(2).carro.json().unwrap()["boxes"], false);
}

#[test]
fn com_o_lugar_das_boxes_antes_da_meta_a_volta_fica_com_a_idade_dos_pneus_velhos() {
    let mut b = Banco::novo(curta());
    // O carro 6 para dentro da volta 2: na via das boxes dos 95 % até aos 100 m da seguinte, já
    // com pneus novos (idade 0) desde que lá entra.
    let mut na_via = false;
    let mut parar = |d: &mut Vec<u8>| {
        match id(d) {
            2 => {
                let c = &mut d[HEADER_SIZE + 6 * LAP_DATA_CARRO..][..LAP_DATA_CARRO];
                let m = f32::from_le_bytes([c[20], c[21], c[22], c[23]]);
                na_via = (c[33] == 2 && m > 1_900.0) || (c[33] == 3 && m < 100.0);
                c[34] = u8::from(na_via);
            }
            7 if na_via => d[HEADER_SIZE + 6 * ESTADO_CARRO + 27] = 0,
            _ => {}
        }
        true
    };
    b.ate(&mut parar, |s| s.onde(6) >= (4, 200.0));
    let q = b.quadro();
    let v = &carro(&q, 6)["voltas"];
    // Cada volta com a idade dos pneus que fizeram a volta, como o composto dela.
    assert_eq!(numeros(&v["idade"])[..3], [0, 1, 2].map(Some));
    assert_eq!(numeros(&v["comp"])[1], Some(17));
}

#[test]
fn a_app_ligada_a_meio_da_volta_grava_so_o_que_viu() {
    let mut b = Banco::novo(curta());
    b.ate(&mut |_| false, |s| s.onde(0) >= (3, 1_000.0));
    b.ate_volta(4, 900.0);
    let f = ficheiro(&b, 3);
    assert_eq!(f.canais.rpm.len(), 401);
    assert!(
        sem(&f.canais.rpm[..200]) >= 198,
        "antes de abrir não se sabe"
    );
    assert_eq!(sem(&f.canais.rpm[220..]), 0);
    let linha = b.extras(3).carro.json().unwrap();
    assert!(linha.get("ini").is_none() && linha.get("fim").is_some());
    // O pacote 11 traz os tempos desde a volta 1; o resto não se viu.
    let q = b.quadro();
    let v = &carro(&q, 5)["voltas"];
    assert!(numeros(&v["t"])[0].is_some());
    assert_eq!(numeros(&v["meta"])[0], None);
    assert_eq!(numeros(&v["box"])[0], None);
    // E o pacote 15 as posições no fim de cada volta.
    assert!(numeros(&v["pos"])[0].is_some());
}

#[test]
fn a_volta_mais_rapida_de_antes_de_abrir_a_app_nao_tem_tracado() {
    let mut o = curta();
    // O carro 4 só é o mais rápido na volta 1 (que a app não vê): na 2 desiste.
    o.ritmo[4] = 1.2;
    o.desistencias = vec![(4, 2)];
    let mut b = Banco::novo(o);
    b.ate(&mut |_| false, |s| {
        s.onde(4).0 >= 2 && s.onde(0) >= (2, 100.0)
    });
    b.ate_volta(4, 900.0);
    let f = ficheiro(&b, 3);
    assert!(f.rivais.iter().all(|r| r.papeis & PAPEL_RAPIDA == 0));
    assert!(f.rivais.iter().all(|r| r.carro != 4));
}

#[test]
fn o_tempo_oficial_de_um_rival_que_chega_tarde_ainda_entra() {
    let mut b = Banco::novo(curta());
    // A "última volta" do LapData dos rivais congelada: só o pacote 11 diz o tempo.
    let mut congelar = |d: &mut Vec<u8>| {
        if id(d) == 2 {
            for i in 1..22 {
                let o = HEADER_SIZE + i * LAP_DATA_CARRO;
                d[o..o + 4].copy_from_slice(&0u32.to_le_bytes());
            }
        }
        true
    };
    b.ate(&mut congelar, |s| s.onde(0) >= (4, 900.0));
    for r in &ficheiro(&b, 3).rivais {
        let oficial = b.sim.tempos(usize::from(r.carro))[usize::from(r.volta) - 1].0;
        assert_eq!(r.tempo_ms, Some(oficial));
    }
    // Sem o pacote 11 também: fica sem tempo, não a zero nem a adivinhar.
    let mut b = Banco::novo(curta());
    let mut sem_11 = |d: &mut Vec<u8>| id(d) != 11 && congelar(d);
    b.ate(&mut sem_11, |s| s.onde(0) >= (4, 900.0));
    let f = ficheiro(&b, 3);
    assert!(!f.rivais.is_empty());
    assert!(f.rivais.iter().all(|r| r.tempo_ms.is_none()));
    assert!(f.rivais.iter().all(|r| r.papeis & PAPEL_RAPIDA == 0));
}

#[test]
fn um_rival_dobrado_leva_o_numero_da_volta_dele() {
    let mut o = curta();
    o.voltas = 12;
    o.paragens.clear();
    // O 21 fica dobrado e atrás do jogador; o jogador vai em último dos outros.
    o.ritmo = [1.0; 24];
    o.ritmo[0] = 0.97;
    o.ritmo[21] = 0.80;
    let mut b = Banco::novo(o);
    b.ate_volta(9, 900.0);
    let f = ficheiro(&b, 8);
    let atras = f
        .rivais
        .iter()
        .find(|r| r.papeis & PAPEL_TRAS != 0)
        .unwrap();
    assert_eq!(atras.carro, 21);
    assert!(atras.volta < 7, "vai na volta dele: {}", atras.volta);
    let oficial = b.sim.tempos(21)[usize::from(atras.volta) - 1].0;
    assert_eq!(atras.tempo_ms, Some(oficial));
}

#[test]
fn restricted_e_colunas_a_zero_ficam_sem_valor() {
    let mut b = Banco::novo(curta());
    // Um jogo que escondesse a velocidade e os pedais de toda a gente.
    let mut esconder = |d: &mut Vec<u8>| {
        if id(d) == 6 {
            for i in 1..22 {
                let o = HEADER_SIZE + i * TELEMETRIA_CARRO;
                d[o..o + 14].fill(0);
            }
        }
        true
    };
    b.ate(&mut esconder, |s| s.onde(0) >= (3, 900.0));
    let f = ficheiro(&b, 2);
    assert!(!f.rivais.is_empty());
    for r in &f.rivais {
        assert_eq!(sem(&r.v), r.v.len());
        assert_eq!(sem(&r.a), r.a.len());
        assert_eq!(sem(&r.b), r.b.len());
        assert_eq!(sem(&r.t), 0, "o tempo sabe-se na mesma");
    }
}

#[test]
fn no_contrarrelogio_nao_ha_desgaste_combustivel_nem_rivais() {
    let mut o = curta();
    o.tipo_sessao = 18;
    o.em_pista = 2;
    o.humanos.clear();
    o.paragens.clear();
    let mut b = Banco::novo(o);
    b.ate_volta(3, 900.0);
    let f = ficheiro(&b, 2);
    assert!(f.rivais.is_empty());
    assert_eq!(sem(&f.canais.rpm), 0);
    let linha = b.extras(2).carro.json().unwrap();
    conferir_carro(&linha);
    for m in ["ini", "fim"] {
        for chave in [
            "comb_kg", "desg", "caixa", "motor", "ice", "asa_fe", "avarias",
        ] {
            assert!(linha[m].get(chave).is_none(), "{m}.{chave}");
        }
        assert_eq!(linha[m]["comp"], 17);
    }
    assert!(b.g.quadro().is_none());
}

#[test]
fn nos_treinos_so_vai_a_volta_mais_rapida_e_sem_grelha() {
    let mut o = curta();
    o.tipo_sessao = 1;
    let mut b = Banco::novo(o);
    b.ate_volta(4, 900.0);
    let f = ficheiro(&b, 3);
    assert!(f.rivais.len() <= 1);
    assert!(f.rivais.iter().all(|r| r.papeis == PAPEL_RAPIDA));
    let q = b.quadro();
    assert!(carro(&q, 5).get("grelha").is_none());
}

#[test]
fn um_carro_de_f2_nao_tem_ers_e_com_drs_visto_o_zero_e_mesmo_fechado() {
    let mut o = curta();
    o.formula = 2;
    o.pacote_16 = false;
    let mut b = Banco::novo(o);
    // O DRS abre na reta: `m_drs` é o byte 18 do carro.
    let mut drs = |d: &mut Vec<u8>| {
        if id(d) == 6 {
            let kmh = u16::from_le_bytes([d[HEADER_SIZE], d[HEADER_SIZE + 1]]);
            d[HEADER_SIZE + 18] = u8::from(kmh > 250);
        }
        true
    };
    b.ate(&mut drs, |s| s.onde(0) >= (3, 900.0));
    let f = ficheiro(&b, 2);
    assert!(f.canais.ers_kj.is_empty() && f.canais.ers_modo.is_empty());
    assert!(f.canais.aero.is_empty() && f.canais.ultrapassagem.is_empty());
    assert!(f.canais.drs.contains(&0) && f.canais.drs.contains(&1));
    let linha = b.extras(2).carro.json().unwrap();
    assert!(linha.get("ers_gasto_mj").is_none());
    assert!(linha["ini"].get("ers_mj").is_none());
}

#[test]
fn dos_outros_jogos_so_se_grava_a_rotacao() {
    let mut b = Banco::novo(curta());
    b.f1 = false;
    b.ate_volta(3, 900.0);
    let f = ficheiro(&b, 2);
    assert_eq!(sem(&f.canais.rpm), 0);
    let so_rpm = drivingai_extras::formato::Canais {
        rpm: f.canais.rpm.clone(),
        ..Default::default()
    };
    assert_eq!(f.canais, so_rpm);
    assert!(f.rivais.is_empty());
    let linha = b.extras(2).carro.json().unwrap();
    let chaves: Vec<_> = linha.as_object().unwrap().keys().collect();
    assert_eq!(chaves, ["boxes", "rpm_max", "v"]);
    assert!(b.g.quadro().is_none());
}

#[test]
fn valores_impossiveis_ficam_ausentes_e_um_pacote_que_deixa_de_vir_tambem() {
    let mut b = Banco::novo(curta());
    let mut estragar = |d: &mut Vec<u8>| match id(d) {
        // Travão de um pneu a 5000 °C, motor a 255 °C, pressão que não é um número.
        6 => {
            d[HEADER_SIZE + 22..HEADER_SIZE + 24].copy_from_slice(&5_000u16.to_le_bytes());
            d[HEADER_SIZE + 38] = 255;
            d[HEADER_SIZE + 39..HEADER_SIZE + 43].copy_from_slice(&f32::NAN.to_le_bytes());
            true
        }
        // O CarStatus nunca chega.
        7 => false,
        // Um desgaste infinito.
        10 => {
            d[HEADER_SIZE..HEADER_SIZE + 4].copy_from_slice(&f32::INFINITY.to_le_bytes());
            true
        }
        _ => true,
    };
    b.ate(&mut estragar, |s| s.onde(0) >= (3, 900.0));
    let f = ficheiro(&b, 2);
    assert!(f.canais.motor_c.is_empty());
    assert_eq!(sem(&f.canais.travao_c[0]), 101);
    assert_eq!(sem(&f.canais.travao_c[1]), 0);
    assert_eq!(sem(&f.canais.pressao_psi[0]), 101);
    assert!(f.canais.ers_kj.is_empty() && f.canais.ice_kw.is_empty());
    let linha = b.extras(2).carro.json().unwrap();
    conferir_carro(&linha);
    assert!(linha.get("motor_max_c").is_none());
    assert_eq!(linha["travao_max_c"][0], Value::Null);
    assert_eq!(linha["fim"]["desg"][0], Value::Null);
    assert!(linha["fim"]["desg"][1].is_number());
    assert!(linha["fim"].get("comb_kg").is_none());
}

#[test]
fn um_buraco_maior_do_que_20_metros_fica_aberto() {
    let mut b = Banco::novo(curta());
    b.ate_volta(2, 1_000.0);
    // 100 m sem um único pacote.
    b.ate(&mut |_| false, |s| s.onde(0) >= (2, 1_100.0));
    b.ate_volta(3, 900.0);
    let f = ficheiro(&b, 2);
    let falta: Vec<usize> = (0..401).filter(|&k| f.canais.rpm[k].ausente()).collect();
    assert!((18..=21).contains(&falta.len()), "{falta:?}");
    assert!(falta.iter().all(|k| (200..=221).contains(k)), "{falta:?}");
    // Um rival com este buraco na volta não tem volta completa: vai a anterior.
    assert!(f.rivais.iter().all(|r| sem(&r.t) == 0));
}

#[test]
fn pacotes_repetidos_e_fora_de_ordem_nao_estragam_nada() {
    let mut b = Banco::novo(curta());
    let mut velho: Option<Vec<Vec<u8>>> = None;
    for k in 0..200_000 {
        if b.sim.onde(0) >= (3, 900.0) {
            break;
        }
        let mut frame = Vec::new();
        b.sim.passo(&mut frame);
        for d in &frame {
            b.dar(d);
        }
        // De vez em quando chega outra vez um instante de há 7 pacotes, inteiro.
        if k % 40 == 7
            && let Some(v) = velho.take()
        {
            for d in &v {
                // O próprio tracker não conta com pacotes trocados: só os extras os recebem.
                b.g.ler(true, &parse(d).unwrap(), None);
            }
        }
        if k % 40 == 0 {
            velho = Some(frame);
        }
    }
    let f = ficheiro(&b, 2);
    assert_eq!(sem(&f.canais.rpm), 0);
    for r in &f.rivais {
        assert_eq!(sem(&r.t), 0);
        assert!(r.t.windows(2).all(|w| w[0] <= w[1]));
    }
    let q = b.quadro();
    assert_eq!(numeros(&carro(&q, 0)["voltas"]["meta"]).len(), 2);
}

#[test]
fn indice_invalido_uid_zero_e_lixo_nao_gravam_nem_rebentam() {
    let mut b = Banco::novo(curta());
    // Índice do piloto 255 em tudo.
    let mut sem_indice = |d: &mut Vec<u8>| {
        d[27] = 255;
        true
    };
    b.ate(&mut sem_indice, |s| s.onde(0) >= (2, 900.0));
    assert!(b.saidas.is_empty());
    let q = b.quadro();
    assert!(
        q["carros"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c.get("eu").is_none())
    );
    // UID 0: nada.
    let mut b = Banco::novo(curta());
    let mut uid_zero = |d: &mut Vec<u8>| {
        d[7..15].fill(0);
        true
    };
    b.ate(&mut uid_zero, |s| s.onde(0) >= (2, 900.0));
    assert!(b.saidas.iter().all(|(_, x)| x.is_none()));
    assert!(b.g.quadro().is_none());
    // Bytes ao acaso no corpo de todos os pacotes (com o tamanho certo): só não pode rebentar.
    let mut b = Banco::novo(curta());
    let mut x = 77u32;
    let mut lixo = |d: &mut Vec<u8>| {
        for v in d.iter_mut().skip(HEADER_SIZE) {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if x >> 28 == 0 {
                *v = (x >> 16) as u8;
            }
        }
        true
    };
    let mut passos = 0;
    b.ate(&mut lixo, |_| {
        passos += 1;
        passos > 4_000
    });
    b.sair();
    for (_, x) in &b.saidas {
        if let Some(x) = x {
            if let Some(f) = &x.ficheiro {
                ler(&comprimir(f).unwrap()).unwrap();
            }
            if let Some(c) = x.carro.json() {
                conferir_carro(&c);
            }
        }
    }
    if let Some(q) = b.g.quadro().and_then(|q| q.json()) {
        comum::conferir_quadro(&q);
    }
}

#[test]
fn mudar_de_indice_ou_assistir_deita_fora_a_volta_em_curso() {
    let mut b = Banco::novo(curta());
    b.ate_volta(2, 1_000.0);
    // `m_isSpectating` é o byte 15 do pacote de sessão, a seguir ao cabeçalho.
    let mut assistir = |d: &mut Vec<u8>| {
        if id(d) == 1 {
            d[HEADER_SIZE + 15] = 1;
        }
        true
    };
    assert!(matches!(
        parse(&{
            let mut s = b.sim.sessao();
            assistir(&mut s);
            s
        }),
        Ok(Packet::Session(s)) if s.is_spectating
    ));
    b.ate(&mut assistir, |s| s.onde(0) >= (2, 1_500.0));
    b.ate_volta(5, 900.0);
    let sem_extras = |b: &Banco, n: u8| b.saidas.iter().any(|(m, x)| *m == n && x.is_none());
    assert!(sem_extras(&b, 2));
    assert_eq!(
        sem(&ficheiro(&b, 4).canais.rpm),
        0,
        "e a seguir volta tudo ao normal"
    );
    // Outro índice a meio da volta.
    let mut b = Banco::novo(curta());
    b.ate_volta(2, 1_000.0);
    b.sim.o.jogador = 1;
    b.ate(&mut |_| true, |s| s.onde(1) >= (5, 900.0));
    assert!(sem_extras(&b, 2));
    assert_eq!(sem(&ficheiro(&b, 4).canais.rpm), 0);
    let q = b.quadro();
    assert_eq!(carro(&q, 1)["eu"], true);
    assert!(carro(&q, 0).get("eu").is_none());
}

#[test]
fn quem_foi_humano_uma_vez_fica_humano() {
    let mut b = Banco::novo(curta());
    b.ate_volta(1, 500.0);
    // O humano sai e a IA fica com o carro 3.
    b.sim.o.humanos.retain(|&i| i != 3);
    b.ate_volta(3, 100.0);
    let q = b.quadro();
    assert_eq!(carro(&q, 3)["ia"], false);
    assert!(carro(&q, 3).get("numero").is_none());
}

#[test]
fn uma_sessao_nova_comeca_do_zero() {
    let mut b = Banco::novo(curta());
    b.ate_volta(3, 100.0);
    let mut o = curta();
    o.uid = 43;
    b.sim = comum::simulador::Corrida::nova(o);
    b.ate_volta(1, 1_000.0);
    // A volta 2 da outra sessão ainda saiu, com os extras dela.
    assert_eq!(ficheiro(&b, 2).volta, 2);
    let q = b.quadro();
    assert!(
        carro(&q, 5).get("voltas").is_none(),
        "nada passa de uma para a outra"
    );
}

#[test]
fn a_memoria_nao_cresce_e_cabe_nos_5_mb() {
    let mut o = curta();
    o.em_pista = 24;
    let mut b = Banco::novo(o);
    b.ate_volta(1, 100.0);
    let inicio = b.g.bytes();
    b.ate_volta(5, 900.0);
    assert_eq!(b.memoria, inicio);
    for (pista_m, max) in [(5_000, 1_000_000), (30_000, 5_000_000)] {
        let mut o = curta();
        o.pista_m = pista_m;
        let mut b = Banco::novo(o);
        b.passo(&mut |_| true);
        assert!(b.g.bytes() <= max, "{pista_m} m: {} bytes", b.g.bytes());
    }
}

#[test]
fn uma_pista_ou_um_tipo_que_nao_param_de_mudar_nao_reservam_memoria_sem_fim() {
    // `m_trackLength` é o byte 4 do pacote de sessão, a seguir ao cabeçalho; `m_sessionType`, o 6.
    let com = |b: &Banco, pista_m: u16, tipo: u8| {
        let mut s = b.sim.sessao();
        s[HEADER_SIZE + 4..HEADER_SIZE + 6].copy_from_slice(&pista_m.to_le_bytes());
        s[HEADER_SIZE + 6] = tipo;
        parse(&s).unwrap()
    };
    for (outra_pista, outro_tipo) in [(29_999, 15), (30_000, 10)] {
        let mut b = Banco::novo(curta());
        b.passo(&mut |_| true);
        let sem_nada = Banco::novo(curta()).g.bytes();
        let mut com_grelhas = 0;
        for k in 0..200 {
            let (pista_m, tipo) = if k % 2 == 0 {
                (30_000, 15)
            } else {
                (outra_pista, outro_tipo)
            };
            let p = com(&b, pista_m, tipo);
            b.g.ler(true, &p, None);
            com_grelhas += usize::from(b.g.bytes() > 1_000_000);
        }
        // Uma já se gastou na pista da simulação.
        assert_eq!(com_grelhas, 7, "e depois a sessão fica sem extras");
        assert_eq!(b.g.bytes(), sem_nada);
        // As voltas seguem na mesma, sem extras; a sessão seguinte volta ao normal.
        b.ate_volta(3, 900.0);
        assert!(b.saidas.len() == 2 && b.saidas.iter().all(|(_, x)| x.is_none()));
        assert!(b.g.quadro().is_none());
        let mut o = curta();
        o.uid = 43;
        b.sim = comum::simulador::Corrida::nova(o);
        b.ate_volta(3, 900.0);
        assert_eq!(sem(&ficheiro(&b, 2).canais.rpm), 0);
    }
}

#[test]
fn com_boxes_o_rival_leva_o_estado() {
    let mut b = Banco::novo(curta());
    // O carro 5 para na volta 2; vê-se na volta dele se for escolhido nalguma saída.
    b.ate_volta(5, 900.0);
    for n in 2..=4 {
        for r in &ficheiro(&b, n).rivais {
            let parou = b
                .sim
                .o
                .paragens
                .iter()
                .any(|&(i, v)| i == usize::from(r.carro) && (r.volta == v || r.volta == v + 1));
            assert_eq!(
                r.estado & ESTADO_BOXES != 0,
                parou,
                "{} {}",
                r.carro,
                r.volta
            );
        }
    }
}

#[test]
fn desligados_por_omissao_e_ligados_a_meio_como_abrir_a_app_a_meio() {
    let mut b = Banco::sem_concorrentes(curta());
    b.ate_volta(2, 900.0);
    assert!(ficheiro(&b, 1).rivais.is_empty());
    assert_eq!(b.g.quadro(), None);
    let so_o_piloto = b.memoria;
    b.g.com_concorrentes(true);
    b.ate_volta(4, 900.0);
    assert!(b.memoria > so_o_piloto * 3, "só agora se reserva para eles");
    let f = ficheiro(&b, 3);
    assert!(!f.rivais.is_empty());
    for r in &f.rivais {
        assert!(r.volta >= 2, "a volta em que se ligou não se viu começar");
        assert_eq!(sem(&r.t), 0);
    }
    assert!(b.g.quadro().is_some());
    // Desligar larga tudo o que é deles, já.
    b.g.com_concorrentes(false);
    assert_eq!(b.g.bytes(), so_o_piloto);
    assert_eq!(b.g.quadro(), None);
    b.ate_volta(5, 900.0);
    let f = ficheiro(&b, 4);
    assert!(f.rivais.is_empty() && !f.canais.vazios());
    // Uma volta já entregue, ainda por guardar.
    let mut x = b.extras(3).clone();
    x.sem_rivais();
    assert_eq!(x.ficheiro.as_ref().unwrap().canais, ficheiro(&b, 3).canais);
    assert!(x.ficheiro.unwrap().rivais.is_empty());
}
