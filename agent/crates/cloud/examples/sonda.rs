//! Testa o HTTPS a sério: `cargo run -p drivingai-cloud --example sonda -- https://exemplo`.
//! Não envia nada do PC (corpo `{}`).
use drivingai_cloud::{Https, Transport};

fn main() {
    let url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "https://example.com/".into());
    println!("{:?}", Https::default().post_json(&url, "x", "x", "{}"));
}
