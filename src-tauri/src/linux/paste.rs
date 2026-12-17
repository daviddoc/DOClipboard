//! Pulsaciones de teclado simuladas mediante el portal RemoteDesktop.
//!
//! KDE muestra un diálogo de permiso la primera vez. El portal devuelve un
//! «restore token» que se guarda en disco para no volver a preguntar.

use std::path::PathBuf;
use std::time::Duration;

use ashpd::desktop::remote_desktop::{DeviceType, KeyState, RemoteDesktop};
use ashpd::desktop::{PersistMode, Session};
use tokio::sync::Mutex;

pub const KEY_CTRL: i32 = 0xffe3;
pub const KEY_SHIFT: i32 = 0xffe1;
pub const KEY_TAB: i32 = 0xff09;
pub const KEY_V: i32 = 0x0076;

struct Conn {
    proxy: RemoteDesktop<'static>,
    session: Session<'static, RemoteDesktop<'static>>,
}

pub struct Paster {
    conn: Mutex<Option<Conn>>,
    token_path: PathBuf,
}

impl Paster {
    pub fn new(token_path: PathBuf) -> Self {
        Self { conn: Mutex::new(None), token_path }
    }

    /// Abre la sesión del portal (puede mostrar el diálogo de permiso).
    pub async fn connect(&self) -> Result<(), String> {
        let mut guard = self.conn.lock().await;
        if guard.is_some() {
            return Ok(());
        }
        *guard = Some(self.open().await?);
        Ok(())
    }

    async fn open(&self) -> Result<Conn, String> {
        let err = |e: ashpd::Error| format!("Portal RemoteDesktop: {e}");
        let proxy = RemoteDesktop::new().await.map_err(err)?;
        let session = proxy.create_session().await.map_err(err)?;
        let token = std::fs::read_to_string(&self.token_path).ok();
        proxy
            .select_devices(&session, DeviceType::Keyboard.into(), token.as_deref(), PersistMode::ExplicitlyRevoked)
            .await
            .map_err(err)?;
        let started = proxy.start(&session, None).await.map_err(err)?.response().map_err(err)?;
        if !started.devices().contains(DeviceType::Keyboard) {
            return Err("No se concedió el control del teclado".into());
        }
        if let Some(t) = started.restore_token() {
            if let Some(dir) = self.token_path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&self.token_path, t);
        }
        Ok(Conn { proxy, session })
    }

    /// Envía una secuencia de (tecla, pulsada). Si la sesión se cerró, la reabre una vez.
    pub async fn keys(&self, seq: &[(i32, bool)]) -> Result<(), String> {
        for attempt in 0..2 {
            let mut guard = self.conn.lock().await;
            if guard.is_none() {
                *guard = Some(self.open().await?);
            }
            let conn = guard.as_ref().unwrap();
            let mut failed = None;
            for &(key, down) in seq {
                let state = if down { KeyState::Pressed } else { KeyState::Released };
                if let Err(e) = conn.proxy.notify_keyboard_keysym(&conn.session, key, state).await {
                    failed = Some(e);
                    break;
                }
                tokio::time::sleep(Duration::from_millis(6)).await;
            }
            match failed {
                None => return Ok(()),
                Some(e) if attempt == 1 => return Err(format!("No se pudo enviar el teclado: {e}")),
                Some(_) => *guard = None,
            }
        }
        Ok(())
    }

    pub async fn ctrl_v(&self, shift: bool) -> Result<(), String> {
        let mut seq = vec![(KEY_CTRL, true)];
        if shift {
            seq.push((KEY_SHIFT, true));
        }
        seq.extend([(KEY_V, true), (KEY_V, false)]);
        if shift {
            seq.push((KEY_SHIFT, false));
        }
        seq.push((KEY_CTRL, false));
        self.keys(&seq).await
    }

    pub async fn tab(&self) -> Result<(), String> {
        self.keys(&[(KEY_TAB, true), (KEY_TAB, false)]).await
    }
}
