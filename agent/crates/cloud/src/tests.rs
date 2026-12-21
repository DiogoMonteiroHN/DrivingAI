use super::*;
use std::cell::RefCell;

/// Transporte falso: responde com os códigos dados, por ordem, e guarda os pedidos.
struct Falso {
    respostas: RefCell<Vec<Result<u16, String>>>,
    pedidos: RefCell<Vec<(String, String, String, String)>>,
}

impl Falso {
    fn new(r: Vec<Result<u16, String>>) -> Self {
        Self {
            respostas: RefCell::new(r),
            pedidos: RefCell::new(Vec::new()),
        }
    }
}

impl Transport for Falso {
    fn enviar(&self, p: &crate::Pedido<'_>) -> Result<(u16, String), String> {
        let (url, bearer, apikey, body) = (
            p.url,
            p.bearer,
            p.apikey,
            std::str::from_utf8(p.corpo).unwrap_or(""),
        );
        self.post_json_falso(url, bearer.unwrap_or(""), apikey, body)
            .map(|s| (s, String::new()))
    }
}

impl Falso {
    fn post_json_falso(
        &self,
        url: &str,
        bearer: &str,
        apikey: &str,
        body: &str,
    ) -> Result<u16, String> {
        self.pedidos
            .borrow_mut()
            .push((url.into(), bearer.into(), apikey.into(), body.into()));
        let mut r = self.respostas.borrow_mut();
        if r.is_empty() { Ok(201) } else { r.remove(0) }
    }
}

fn pasta(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lapsmate-cloud-{nome}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Guarda um relatório "de agora": a mesma hora de base para todos (fixada uma vez) mais
/// `n`, para nomes únicos e por ordem (com a hora de cada chamada, duas chamadas a 1 ms
/// uma da outra podiam dar o mesmo nome).
fn guardar(d: &Path, n: u32, json: &str) {
    static BASE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let base = *BASE.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
            - 60_000
    });
    let ms = base + u64::from(n);
    fs::write(d.join(format!("relatorio-{ms:013}-0000.json")), json).unwrap();
}

fn cfg() -> Config {
    Config::new("https://abc.supabase.co/", "chave.publica_1").unwrap()
}

#[test]
fn config_so_https_e_chave_limpa() {
    assert!(Config::new("http://abc.supabase.co", "k").is_none());
    assert!(Config::new("https://user:pw@abc.supabase.co", "k").is_none());
    assert!(Config::new("https://abc.supabase.co/x?y", "k").is_none());
    assert!(Config::new("https://abc.supabase.co", "").is_none());
    assert!(Config::new("https://abc.supabase.co", "k\r\nX: y").is_none());
    for mau in [
        "https://.",
        "https://-",
        "https://abc.supabase.co:",
        "https://a:b:c",
        "https://abc",
        "https://a-.b.co",
        "https://a.b.co:70000",
        "https://á.b.co",
    ] {
        assert!(Config::new(mau, "k").is_none(), "{mau}");
    }
    assert!(Config::new("https://abc.supabase.co:8443", "k").is_some());
    assert_eq!(
        cfg().endpoint(),
        "https://abc.supabase.co/functions/v1/relatorio"
    );
}

#[test]
fn envia_do_mais_antigo_e_apaga() {
    let d = pasta("envia");
    guardar(&d, 2, r#"{"kind":"erro","log":[]}"#);
    guardar(&d, 1, r#"{"kind":"encravou","log":[]}"#);
    fs::write(d.join("pc-id"), "x").unwrap();
    let t = Falso::new(vec![]);
    let r = enviar_pendentes(&d, &cfg(), &t, None, MAX_POR_VEZ);
    assert_eq!(
        r,
        Resumo {
            enviados: 2,
            recusados: 0,
            adiado: None
        }
    );
    let p = t.pedidos.borrow();
    assert!(p[0].3.contains("encravou"), "o mais antigo primeiro");
    assert_eq!(p[0].1, "chave.publica_1", "sem sessão vai a chave anon");
    assert!(pendentes(&d).is_empty());
    assert!(d.join("pc-id").exists(), "só apaga relatórios");
}

#[test]
fn token_do_piloto_vai_no_bearer() {
    let d = pasta("token");
    guardar(&d, 1, r#"{"kind":"reportado pelo piloto","log":[]}"#);
    let t = Falso::new(vec![]);
    enviar_pendentes(&d, &cfg(), &t, Some("jwt.do.piloto"), 5);
    let p = t.pedidos.borrow();
    assert_eq!(p[0].1, "jwt.do.piloto");
    assert_eq!(p[0].2, "chave.publica_1");
}

#[test]
fn recusa_definitiva_apaga_e_continua() {
    let d = pasta("recusa");
    guardar(&d, 1, r#"{"a":1}"#);
    guardar(&d, 2, r#"{"a":2}"#);
    guardar(&d, 3, "isto não é json");
    let t = Falso::new(vec![Ok(413), Ok(201)]);
    let r = enviar_pendentes(&d, &cfg(), &t, None, 5);
    assert_eq!(r.enviados, 1);
    assert_eq!(r.recusados, 2, "413 e o ficheiro estragado");
    assert_eq!(t.pedidos.borrow().len(), 2, "o estragado nem sai");
    assert!(pendentes(&d).is_empty());
}

#[test]
fn limite_servidor_em_baixo_ou_sem_rede_param_e_guardam() {
    for (resposta, motivo) in [
        (Ok(429), "limite"),
        (Ok(404), "404"),
        (Ok(401), "401"),
        (Err("sem ligação".to_string()), "sem ligação"),
    ] {
        let d = pasta("adia");
        guardar(&d, 1, r#"{"a":1}"#);
        guardar(&d, 2, r#"{"a":2}"#);
        let t = Falso::new(vec![resposta]);
        let r = enviar_pendentes(&d, &cfg(), &t, None, 5);
        assert_eq!(r.enviados, 0);
        assert!(r.adiado.as_deref().unwrap().contains(motivo), "{r:?}");
        assert_eq!(t.pedidos.borrow().len(), 1, "não insiste");
        assert_eq!(pendentes(&d).len(), 2, "ficam para depois");
    }
}

#[test]
fn no_maximo_alguns_de_cada_vez() {
    let d = pasta("max");
    for n in 0..8 {
        guardar(&d, n, r#"{"a":1}"#);
    }
    let r = enviar_pendentes(&d, &cfg(), &Falso::new(vec![]), None, 5);
    assert_eq!(r.enviados, 5);
    assert_eq!(pendentes(&d).len(), 3);
}

#[test]
fn caber_tira_as_linhas_mais_antigas() {
    let log: Vec<serde_json::Value> = (0..3000)
        .map(|i| serde_json::json!({"at_ms": i, "level": "Info", "area": "a", "text": "x".repeat(200)}))
        .collect();
    let json = serde_json::json!({"kind": "erro", "message": "m", "log": log}).to_string();
    assert!(json.len() > MAX_BYTES);
    let s = caber(&json, MAX_BYTES).unwrap();
    assert!(s.len() <= MAX_BYTES);
    let v: serde_json::Value = serde_json::from_str(&s).unwrap();
    let l = v["log"].as_array().unwrap();
    assert!(l.len() > 900, "fica o máximo que cabe: {}", l.len());
    assert_eq!(l.last().unwrap()["at_ms"], 2999, "ficam as mais recentes");
    // Pequeno: igual. Sem registo e grande demais, ou não é objeto: None.
    assert_eq!(caber(r#"{"a":1}"#, 100).unwrap(), r#"{"a":1}"#);
    assert!(caber(&format!(r#"{{"m":"{}","log":[]}}"#, "x".repeat(500)), 100).is_none());
    assert!(caber("[1,2]", 100).is_none());
}

#[test]
fn sem_pasta_nada_acontece() {
    let r = enviar_pendentes(
        Path::new("/nao/existe/lapsmate"),
        &cfg(),
        &Falso::new(vec![]),
        None,
        5,
    );
    assert_eq!(r, Resumo::default());
}

#[test]
fn erro_do_servidor_num_relatorio_nao_tranca_a_fila() {
    let d = pasta("5xx");
    guardar(&d, 1, r#"{"a":1}"#);
    guardar(&d, 2, r#"{"a":2}"#);
    let t = Falso::new(vec![Ok(503), Ok(201)]);
    let r = enviar_pendentes(&d, &cfg(), &t, None, 5);
    assert_eq!(r.enviados, 1, "o seguinte saiu");
    assert!(r.adiado.as_deref().unwrap().contains("503"));
    assert_eq!(pendentes(&d).len(), 1, "o do erro fica para depois");
}

#[test]
fn relatorio_velho_apaga_sem_enviar() {
    let d = pasta("velho");
    fs::write(d.join("relatorio-0000000001000-0000.json"), r#"{"a":1}"#).unwrap();
    guardar(&d, 1, r#"{"a":2}"#);
    let t = Falso::new(vec![]);
    let r = enviar_pendentes(&d, &cfg(), &t, None, 5);
    assert_eq!((r.enviados, r.recusados), (1, 1));
    assert_eq!(t.pedidos.borrow().len(), 1);
    assert!(pendentes(&d).is_empty());
}

/// Os valores de produção que o CI põe no instalador (`.github/workflows/windows.yml`)
/// passam na validação: um erro aí deixava a app sem cloud sem ninguém dar por isso.
#[test]
fn production_values_from_the_installer_are_accepted() {
    let wf = include_str!("../../../../.github/workflows/windows.yml");
    let valor = |k: &str| {
        wf.lines()
            .find_map(|l| l.trim().strip_prefix(&format!("{k}: ")))
            .unwrap_or_else(|| panic!("{k} falta no windows.yml"))
            .trim()
            .to_string()
    };
    let cfg = Config::new(
        &valor("LAPSMATE_SUPABASE_URL"),
        &valor("LAPSMATE_SUPABASE_ANON_KEY"),
    );
    assert!(cfg.is_some(), "endereço ou chave de produção recusados");
    assert!(valor("LAPSMATE_SITE_URL").starts_with("https://"));
}

#[test]
fn linguas_iguais_ao_registo() {
    // As listas geradas (Rust e janela da app) têm de ser as línguas ativas do registo, pela
    // mesma ordem. Se falhar: correr `python3 scripts/linguas-app.py`.
    let registo = include_str!("../../../voice/locales.yaml");
    let mut ativas = Vec::new();
    let mut nomes = Vec::new();
    let mut codigo: Option<String> = None;
    let mut nome = String::new();
    for linha in registo.lines() {
        let l = linha.trim();
        if let Some(c) = l.strip_prefix("- codigo:") {
            codigo = Some(c.trim().to_string());
            nome.clear();
        } else if let Some(n) = l.strip_prefix("nome:") {
            nome = n.trim().to_string();
        } else if let Some(e) = l.strip_prefix("estado:")
            && e.trim() == "ativa"
            && let Some(c) = codigo.take()
        {
            ativas.push(c);
            nomes.push(nome.clone());
        }
    }
    assert_eq!(
        crate::linguas::LINGUAS.to_vec(),
        ativas,
        "linguas.rs desatualizado"
    );
    assert_eq!(
        crate::linguas::NOMES.to_vec(),
        nomes,
        "nomes desatualizados"
    );
    let js = include_str!("../../../app/ui/linguas.js");
    let no_js: Vec<&str> = js
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"codigo\": \""))
        .map(|l| l.trim_end_matches(['"', ',']))
        .collect();
    assert_eq!(no_js, ativas, "app/ui/linguas.js desatualizado");
    for nome in crate::linguas::NOMES {
        assert!(js.contains(nome), "nome em falta no linguas.js: {nome}");
    }
    // Separador decimal: ponto no inglês, vírgula no resto.
    let decimais: Vec<&str> = js
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"decimal\": \""))
        // A última chave do objeto não tem vírgula a seguir: só se tira a aspa final.
        .map(|l| l.trim_end_matches(',').strip_suffix('"').unwrap_or(l))
        .collect();
    let esperados: Vec<&str> = ativas
        .iter()
        .map(|c| if c.starts_with("en-") { "." } else { "," })
        .collect();
    assert_eq!(
        decimais, esperados,
        "separador decimal errado no linguas.js"
    );
}
