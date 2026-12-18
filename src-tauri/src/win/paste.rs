//! Pulsaciones de teclado simuladas con SendInput.

use std::path::PathBuf;
use std::time::Duration;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
    VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_TAB,
};

const VK_V: VIRTUAL_KEY = 0x56;

pub struct Paster;

impl Paster {
    pub fn new(_token_path: PathBuf) -> Self {
        Paster
    }

    /// En Windows no hace falta pedir permiso.
    pub async fn connect(&self) -> Result<(), String> {
        Ok(())
    }

    pub async fn ctrl_v(&self, shift: bool) -> Result<(), String> {
        wait_modifiers_released().await;
        let mut seq = vec![(VK_CONTROL, true)];
        if shift {
            seq.push((VK_SHIFT, true));
        }
        seq.extend([(VK_V, true), (VK_V, false)]);
        if shift {
            seq.push((VK_SHIFT, false));
        }
        seq.push((VK_CONTROL, false));
        send(&seq)
    }

    pub async fn tab(&self) -> Result<(), String> {
        wait_modifiers_released().await;
        send(&[(VK_TAB, true), (VK_TAB, false)])
    }
}

/// Espera (como mucho 1 s) a que se suelten Alt, Mayús, Ctrl y Windows: si no,
/// Alt+Mayús+Enter seguiría pulsado y Ctrl+V llegaría como Ctrl+Alt+Mayús+V.
async fn wait_modifiers_released() {
    for _ in 0..50 {
        let held = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .any(|&k| (unsafe { GetAsyncKeyState(k as i32) } as u16) & 0x8000 != 0);
        if !held {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn send(seq: &[(VIRTUAL_KEY, bool)]) -> Result<(), String> {
    let inputs: Vec<INPUT> = seq
        .iter()
        .map(|&(vk, down)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if down { 0 } else { KEYEVENTF_KEYUP }, time: 0, dwExtraInfo: 0 },
            },
        })
        .collect();
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows no dejó enviar las teclas para pegar".into())
    }
}
