//! Os ficheiros de exemplo de `tests/dados/`, para quem os lê do outro lado (o site). São
//! **sintéticos**: saem da corrida a fingir do simulador, não de um jogo.
//!
//! Para os voltar a gerar:
//! `cargo test -p drivingai-extras --test exemplo -- --ignored`

mod comum;

use std::path::PathBuf;

use comum::simulador::Opcoes;
use comum::{Banco, conferir_carro, conferir_quadro};
use drivingai_extras::formato::{Canais, Ficheiro, Valor, comprimir, ler};
use serde_json::{Map, Value, json};

fn dados(nome: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/dados")
        .join(nome)
}

fn ler_json(nome: &str) -> Value {
    serde_json::from_slice(&std::fs::read(dados(nome)).unwrap()).unwrap()
}

/// Uma coluna com `null` onde não se sabe.
fn coluna<T: Valor>(c: &[T]) -> Value {
    let v = |v: &T| v.valor().map_or(Value::Null, |v| json!(v.para_i64()));
    Value::Array(c.iter().map(v).collect())
}

/// O conteúdo do ficheiro em JSON, nas unidades do contrato: é o que o outro leitor tem de dar.
fn em_json(f: &Ficheiro) -> Value {
    let mut canais = Map::new();
    let mut por = |nome: &str, v: Value| {
        if v.as_array().is_some_and(|l| !l.is_empty()) {
            canais.insert(nome.into(), v);
        }
    };
    let c: &Canais = &f.canais;
    por("rpm", coluna(&c.rpm));
    por("g_lat", coluna(&c.g_lat));
    por("g_long", coluna(&c.g_long));
    por("ers_kj", coluna(&c.ers_kj));
    por("ers_modo", coluna(&c.ers_modo));
    por("ice_kw", coluna(&c.ice_kw));
    por("mguk_kw", coluna(&c.mguk_kw));
    por("drs", coluna(&c.drs));
    por("aero", coluna(&c.aero));
    por("ultrapassagem", coluna(&c.ultrapassagem));
    por("motor_c", coluna(&c.motor_c));
    let rodas = |r: [Value; 4]| {
        if r[0].as_array().is_some_and(|l| l.is_empty()) {
            json!([])
        } else {
            json!(r)
        }
    };
    por(
        "pneu_sup_c",
        rodas(c.pneu_sup_c.each_ref().map(|r| coluna(r))),
    );
    por(
        "pneu_int_c",
        rodas(c.pneu_int_c.each_ref().map(|r| coluna(r))),
    );
    por("travao_c", rodas(c.travao_c.each_ref().map(|r| coluna(r))));
    por(
        "pressao_psi",
        rodas(c.pressao_psi.each_ref().map(|r| coluna(r))),
    );
    let rivais: Vec<Value> = f
        .rivais
        .iter()
        .map(|r| {
            json!({
                "carro": r.carro, "volta": r.volta, "papeis": r.papeis, "estado": r.estado,
                "tempo_ms": r.tempo_ms, "t": coluna(&r.t), "v": coluna(&r.v),
                "a": coluna(&r.a), "b": coluna(&r.b), "m": coluna(&r.m),
            })
        })
        .collect();
    json!({
        "sintetico": "dados a fingir, gerados por um simulador: não vêm de nenhum jogo",
        "volta": f.volta, "tempo_ms": f.tempo_ms, "comprimento_m": f.comprimento_m,
        "passo_rapido_m": f.passo_rapido_m, "passo_lento_m": f.passo_lento_m,
        "canais": canais, "rivais": rivais,
    })
}

#[test]
fn o_exemplo_guardado_le_se_e_e_o_que_o_json_diz() {
    let zst = std::fs::read(dados("extras-sintetico.zst")).unwrap();
    let f = ler(&zst).unwrap();
    assert_eq!(em_json(&f), ler_json("extras-sintetico.json"));
    assert!(f.rivais.len() >= 3);
    let faltam = f.canais.rpm.iter().filter(|v| v.ausente()).count();
    assert!((5..40).contains(&faltam), "tem um buraco, para o testar");
    conferir_carro(&ler_json("carro-sintetico.json"));
    conferir_quadro(&ler_json("concorrentes-sintetico.json"));
}

#[test]
#[ignore = "escreve os ficheiros de exemplo do repositório"]
fn escrever_o_exemplo() {
    let mut o = Opcoes {
        pista_m: 1_000,
        jogador: 8,
        ..Opcoes::default()
    };
    o.ritmo[8] = 0.98;
    let mut b = Banco::novo(o);
    // 60 m da volta 3 sem pacotes.
    b.ate_volta(3, 400.0);
    b.ate(&mut |_| false, |s| s.onde(8) >= (3, 460.0));
    b.ate_volta(4, 900.0);
    let x = b.extras(3).clone();
    let f = x.ficheiro.unwrap();
    b.ate(&mut |_| true, |s| s.acabou());
    for i in 0..22 {
        let h = b.sim.historia(i);
        b.dar(&h);
    }
    let c = b.sim.classificacao();
    b.dar(&c);
    let quadro = b.quadro();
    std::fs::create_dir_all(dados("")).unwrap();
    std::fs::write(dados("extras-sintetico.zst"), comprimir(&f).unwrap()).unwrap();
    for (nome, v) in [
        ("extras-sintetico.json", em_json(&f)),
        ("carro-sintetico.json", x.carro.json().unwrap()),
        ("concorrentes-sintetico.json", quadro),
    ] {
        std::fs::write(dados(nome), format!("{v}\n")).unwrap();
    }
}
