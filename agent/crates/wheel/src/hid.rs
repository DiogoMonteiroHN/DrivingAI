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

use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::HumanInterfaceDevice::{HidDevice, HidInputReportReceivedEventArgs};
use windows::Foundation::TypedEventHandler;
use windows::Storage::FileAccessMode;
use windows::core::HSTRING;

use crate::{
    DEVICE_USAGES, DeviceKey, Input, Report, USAGE_PAGE_BUTTON, USAGE_PAGE_GENERIC_DESKTOP,
};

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

/// Os volantes abertos e o canal dos relatórios.
pub struct HidButtons {
    open: Vec<Open>,
    tx: Sender<Input>,
    rx: Receiver<Input>,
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
        let found = find(only);
        let mut out = Vec::new();
        let (keep, gone): (Vec<Open>, Vec<Open>) =
            std::mem::take(&mut self.open).into_iter().partition(|o| {
                found.iter().any(|(id, _)| *id == o.id) && only.is_none_or(|k| *k == o.key)
            });
        self.open = keep;
        for o in gone {
            let key = o.key.clone();
            o.close();
            if !self.open.iter().any(|x| x.key == key) && !out.contains(&Input::Lost(key.clone())) {
                out.push(Input::Lost(key));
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

    /// Espera até `timeout` pelo próximo relatório.
    pub fn next(&mut self, timeout: Duration) -> Option<Input> {
        self.rx.recv_timeout(timeout).ok()
    }

    /// Fecha todos os volantes (deixa de os ler) e esquece os relatórios por ler.
    pub fn close(&mut self) {
        for o in self.open.drain(..) {
            o.close();
        }
        while self.rx.try_recv().is_ok() {}
    }
}

impl Drop for HidButtons {
    fn drop(&mut self) {
        self.close();
    }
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
fn open(id: &HSTRING, name: String, tx: &Sender<Input>) -> Option<Open> {
    let dev = HidDevice::FromIdAsync(id, FileAccessMode::Read)
        .and_then(|a| a.join())
        .ok()?;
    let (Ok(v), Ok(p)) = (dev.VendorId(), dev.ProductId()) else {
        let _ = dev.Close();
        return None;
    };
    let key = DeviceKey::from_ids(v, p);
    let (k, n, tx) = (key.clone(), name.clone(), tx.clone());
    // Os volantes mandam relatórios centenas de vezes por segundo (eixos): só se manda
    // quando os botões mudam.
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
                let _ = tx.send(Input::Report(Report {
                    device: k.clone(),
                    name: n.clone(),
                    pressed,
                }));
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
