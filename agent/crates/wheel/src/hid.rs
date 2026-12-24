//! Leitura dos volantes no Windows: `Windows.Devices.HumanInterfaceDevice` (WinRT), só para
//! leitura. Cada volante aberto manda os relatórios para um canal; o Windows chama-nos numa
//! thread dele, por isso o que corre lá é curto (ler os botões carregados e, se mudaram,
//! mandá-los).
//!
//! Abrir o volante só para leitura não o tira ao jogo: o controlador HID do Windows entrega
//! cada relatório a todos os que o abriram.

use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher};
use windows::Devices::HumanInterfaceDevice::{HidDevice, HidInputReportReceivedEventArgs};
use windows::Foundation::TypedEventHandler;
use windows::Storage::FileAccessMode;
use windows::core::HSTRING;

use crate::{
    DEVICE_USAGES, DeviceKey, Input, Report, USAGE_PAGE_BUTTON, USAGE_PAGE_GENERIC_DESKTOP,
};

/// O que o Windows manda (nas threads dele), sempre com o id do aparelho.
enum Raw {
    /// Os botões carregados numa coleção aberta.
    Buttons(HSTRING, BTreeSet<u16>),
    /// O aparelho saiu (cabo puxado, base desligada).
    Gone(HSTRING),
}

struct Open {
    id: HSTRING,
    key: DeviceKey,
    name: String,
    dev: HidDevice,
    token: i64,
}

impl Open {
    fn close(self) {
        let _ = self.dev.RemoveInputReportReceived(self.token);
        let _ = self.dev.Close();
    }
}

/// Os volantes abertos e o canal dos relatórios. Um volante (o mesmo fabricante e modelo)
/// pode ter várias coleções abertas (ex.: caixas de botões com vários "joysticks"): o
/// relatório que sai junta os botões carregados em todas.
pub struct HidButtons {
    open: Vec<Open>,
    /// Botões carregados em cada coleção aberta (pelo id do aparelho).
    pressed: Vec<(HSTRING, BTreeSet<u16>)>,
    /// Quem avisa que um aparelho saiu (só enquanto se leem volantes).
    watchers: Vec<DeviceWatcher>,
    tx: Sender<Raw>,
    rx: Receiver<Raw>,
}

impl Default for HidButtons {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for HidButtons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HidButtons")
            .field("open", &self.open.len())
            .finish()
    }
}

impl HidButtons {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            open: Vec::new(),
            pressed: Vec::new(),
            watchers: Vec::new(),
            tx,
            rx,
        }
    }

    /// Volantes abertos agora.
    pub fn devices(&self) -> Vec<(DeviceKey, String)> {
        self.open
            .iter()
            .map(|o| (o.key.clone(), o.name.clone()))
            .collect()
    }

    /// Procura volantes ligados ou desligados desde a última vez. Com `only`, abre só esse
    /// volante (e fecha os outros).
    pub fn rescan(&mut self, only: Option<&DeviceKey>) -> Vec<Input> {
        if self.watchers.is_empty() {
            self.watchers = watch(&self.tx);
        }
        let found = find(only);
        let mut out = Vec::new();
        let (keep, gone): (Vec<Open>, Vec<Open>) =
            std::mem::take(&mut self.open).into_iter().partition(|o| {
                found.iter().any(|(id, _)| *id == o.id) && only.is_none_or(|k| *k == o.key)
            });
        self.open = keep;
        for o in gone {
            let i = self.closed(o);
            if !out.contains(&i) {
                out.push(i);
            }
        }
        for (id, name) in found {
            if self.open.iter().any(|o| o.id == id) {
                continue;
            }
            if let Some(o) = open(&id, name, &self.tx) {
                if only.is_some_and(|k| *k != o.key) {
                    o.close();
                } else {
                    self.open.push(o);
                }
            }
        }
        out
    }

    /// Espera até `timeout` pelo próximo relatório, ou por um volante aberto que saiu.
    pub fn next(&mut self, timeout: Duration) -> Option<Input> {
        let (id, botoes) = match self.rx.recv_timeout(timeout).ok()? {
            Raw::Buttons(id, botoes) => (id, botoes),
            Raw::Gone(id) => {
                let i = self.open.iter().position(|o| o.id == id)?;
                let o = self.open.remove(i);
                return Some(self.closed(o));
            }
        };
        // De uma coleção que já se fechou: não conta.
        let key = self.open.iter().find(|o| o.id == id)?.key.clone();
        match self.pressed.iter_mut().find(|(i, _)| *i == id) {
            Some((_, b)) => *b = botoes,
            None => self.pressed.push((id, botoes)),
        }
        self.report(&key)
    }

    /// Fecha uma coleção já tirada de `open`: os botões que ficam nas outras do mesmo
    /// volante, ou `Lost` se era a última.
    fn closed(&mut self, o: Open) -> Input {
        let key = o.key.clone();
        self.pressed.retain(|(id, _)| *id != o.id);
        o.close();
        self.report(&key).unwrap_or(Input::Lost(key))
    }

    /// Os botões carregados em todas as coleções abertas deste volante.
    fn report(&self, key: &DeviceKey) -> Option<Input> {
        let first = self.open.iter().find(|o| o.key == *key)?;
        let pressed = self
            .open
            .iter()
            .filter(|o| o.key == *key)
            .filter_map(|o| self.pressed.iter().find(|(id, _)| *id == o.id))
            .flat_map(|(_, b)| b.iter().copied())
            .collect();
        Some(Input::Report(Report {
            device: key.clone(),
            name: first.name.clone(),
            pressed,
        }))
    }

    /// Fecha todos os volantes (deixa de os ler) e esquece os relatórios por ler.
    pub fn close(&mut self) {
        for w in self.watchers.drain(..) {
            let _ = w.Stop();
        }
        for o in self.open.drain(..) {
            o.close();
        }
        self.pressed.clear();
        while self.rx.try_recv().is_ok() {}
    }
}

impl Drop for HidButtons {
    fn drop(&mut self) {
        self.close();
    }
}

/// Pede ao Windows que avise quando um volante sai. Um volante que sai e volta entre duas
/// procuras (cabo com mau contacto, base que se reinicia) volta com o mesmo id, mas o que
/// estava aberto já não manda relatórios: sem este aviso, ficava "ligado" e com o botão mudo
/// até se reabrir a app. Se o Windows não deixar, ficam só as procuras de tempos a tempos.
fn watch(tx: &Sender<Raw>) -> Vec<DeviceWatcher> {
    let start = |usage: u16| -> windows::core::Result<DeviceWatcher> {
        let selector = HidDevice::GetDeviceSelector(USAGE_PAGE_GENERIC_DESKTOP, usage)?;
        let w = DeviceInformation::CreateWatcherAqsFilter(&selector)?;
        // O Windows só avisa do que muda depois da primeira lista a quem ouve os três
        // eventos; os outros dois não interessam aqui (quem procura é o `rescan`).
        w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
            |_, _| Ok(()),
        ))?;
        w.Updated(
            &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())),
        )?;
        let tx = tx.clone();
        w.Removed(
            &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, d| {
                if let Some(d) = d.as_ref() {
                    let _ = tx.send(Raw::Gone(d.Id()?));
                }
                Ok(())
            }),
        )?;
        w.Start()?;
        Ok(w)
    };
    DEVICE_USAGES
        .iter()
        .filter_map(|&u| start(u).ok())
        .collect()
}

/// Os volantes ligados: (id do aparelho no Windows, nome).
fn find(only: Option<&DeviceKey>) -> Vec<(HSTRING, String)> {
    let mut out: Vec<(HSTRING, String)> = Vec::new();
    for usage in DEVICE_USAGES {
        let selector = match only.and_then(DeviceKey::ids) {
            Some((v, p)) => {
                HidDevice::GetDeviceSelectorVidPid(USAGE_PAGE_GENERIC_DESKTOP, usage, v, p)
            }
            None => HidDevice::GetDeviceSelector(USAGE_PAGE_GENERIC_DESKTOP, usage),
        };
        let Ok(selector) = selector else { continue };
        let Ok(list) = DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|a| a.join())
        else {
            continue;
        };
        for d in &list {
            if !d.IsEnabled().unwrap_or(false) {
                continue;
            }
            let (Ok(id), Ok(name)) = (d.Id(), d.Name()) else {
                continue;
            };
            if !out.iter().any(|(i, _)| *i == id) {
                out.push((id, name.to_string()));
            }
        }
    }
    out
}

/// Abre um volante só para leitura e liga os relatórios ao canal. `None` se o Windows não o
/// deixar abrir.
fn open(id: &HSTRING, name: String, tx: &Sender<Raw>) -> Option<Open> {
    let dev = HidDevice::FromIdAsync(id, FileAccessMode::Read)
        .and_then(|a| a.join())
        .ok()?;
    let (Ok(v), Ok(p)) = (dev.VendorId(), dev.ProductId()) else {
        let _ = dev.Close();
        return None;
    };
    let key = DeviceKey::from_ids(v, p);
    let (id2, tx) = (id.clone(), tx.clone());
    // Os volantes mandam relatórios centenas de vezes por segundo (eixos): só se manda
    // quando os botões mudam. Envia-se com o lock na mão: se o Windows chamar em duas
    // threads, a ordem do canal é a mesma da comparação (um "largado" nunca passa à frente
    // do "carregado" que o precedeu).
    let last: Arc<Mutex<Option<BTreeSet<u16>>>> = Arc::new(Mutex::new(None));
    let handler =
        TypedEventHandler::<HidDevice, HidInputReportReceivedEventArgs>::new(move |_, args| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let report = args.Report()?;
            let mut pressed = BTreeSet::new();
            for c in &report.ActivatedBooleanControls()? {
                if c.UsagePage()? == USAGE_PAGE_BUTTON {
                    pressed.insert(c.UsageId()?);
                }
            }
            let Ok(mut last) = last.lock() else {
                return Ok(());
            };
            if last.as_ref() != Some(&pressed) {
                *last = Some(pressed.clone());
                let _ = tx.send(Raw::Buttons(id2.clone(), pressed));
            }
            Ok(())
        });
    match dev.InputReportReceived(&handler) {
        Ok(token) => Some(Open {
            id: id.clone(),
            key,
            name,
            dev,
            token,
        }),
        Err(_) => {
            let _ = dev.Close();
            None
        }
    }
}
