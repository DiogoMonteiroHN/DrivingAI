//! O processo que reconhece a voz, sozinho, para os testes desta crate. Na app, quem faz este
//! papel é o próprio `lapsmate.exe` (ver `drivingai_stt::helper`).

fn main() {
    drivingai_stt::helper::serve();
}
