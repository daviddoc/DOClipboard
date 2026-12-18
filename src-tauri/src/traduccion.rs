//! Modelos de traducción de Firefox (Mozilla, licencia MPL-2.0) para el motor
//! Bergamot. Se descargan bajo demanda del repositorio oficial de Mozilla,
//! fijado a un commit, y se comprueba la huella SHA-256 de cada archivo antes
//! de usarlo. Se guardan descomprimidos en `<datos>/traduccion/<par>/`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

/// Commit de mozilla/firefox-translations-models del que salen las huellas.
const COMMIT: &str = "e7957fc407441a5e3e35bbcbf9d60d9b35764618";

pub struct File {
    pub archivo: &'static str,
    /// Huella del archivo comprimido (.gz), tal como la publica Git LFS.
    pub sha256: &'static str,
    pub bytes: u64,
}

pub struct Pair {
    pub code: &'static str,
    pub arch: &'static str,
    pub model: File,
    pub lex: File,
    pub vocab: File,
}

pub const PAIRS: &[Pair] = &[
    Pair { code: "esen", arch: "base-memory", model: File { archivo: "model.esen.intgemm.alphas.bin.gz", sha256: "54247f1e057180bca1d404dfd5c12836f65bc96cef7af98e59e55acb8bd093b1", bytes: 23288494 }, lex: File { archivo: "lex.50.50.esen.s2t.bin.gz", sha256: "3d7856bfa3b12804bdc80f12fd828fd9062c462113ab73fbf87c5c3b68420813", bytes: 2543246 }, vocab: File { archivo: "vocab.esen.spm.gz", sha256: "1658b529b8858cf2e1e8cef2c4e2d69654d77b5f714ac52205864b336dfeb3ee", bytes: 409312 } },
    Pair { code: "enes", arch: "base-memory", model: File { archivo: "model.enes.intgemm.alphas.bin.gz", sha256: "fe4025fde24a4d5f80533cfb7acd53d0eb7f194dfc2d8f427f0d4563cfb6ac06", bytes: 22698792 }, lex: File { archivo: "lex.50.50.enes.s2t.bin.gz", sha256: "37a067966f28ff0ba430fddb7412bc5b07afa2cd2fd5a46d9ad74045a1a06380", bytes: 2265250 }, vocab: File { archivo: "vocab.enes.spm.gz", sha256: "ae2760c04bc6eb5362b16e5c2f145c376bb04bac421c33ba3c0766805e6f03b3", bytes: 409312 } },
    Pair { code: "fren", arch: "base-memory", model: File { archivo: "model.fren.intgemm.alphas.bin.gz", sha256: "06b1eeedd3944260d00a393d12ec7192490c5b7c930b97212faf4d5f5c90a2ee", bytes: 23175075 }, lex: File { archivo: "lex.50.50.fren.s2t.bin.gz", sha256: "395aa7767220e1bcfc085f2b2787ff98005d0075e55451f1e0832885e3d9642a", bytes: 2649934 }, vocab: File { archivo: "vocab.fren.spm.gz", sha256: "8d15b219ffd32327b4cabf0d94a05a4fecb8923a4f386badbcbe5e86ede453a7", bytes: 409706 } },
    Pair { code: "enfr", arch: "base-memory", model: File { archivo: "model.enfr.intgemm.alphas.bin.gz", sha256: "22cdaf3dc9a1da6e5818b5576737182467f3cd97e6fd6f94e4273eb7b56d1e3f", bytes: 23045432 }, lex: File { archivo: "lex.50.50.enfr.s2t.bin.gz", sha256: "055987f0b585b61c4914fb4469e2392fda0b25d3f7784275974f920e7b631997", bytes: 2297334 }, vocab: File { archivo: "vocab.enfr.spm.gz", sha256: "5dcadaad8191fb4eb7677bce07098a20221dec95976a4db796f3a17cc82b4541", bytes: 409706 } },
    Pair { code: "deen", arch: "base-memory", model: File { archivo: "model.deen.intgemm.alphas.bin.gz", sha256: "38b245bcfc23f6d61fd98a187436ea1320a38f41896df411b103df3e83f51681", bytes: 22403755 }, lex: File { archivo: "lex.50.50.deen.s2t.bin.gz", sha256: "231e9caf62e0e867775d5f4c1f4cfae21e37c70d9bf2bd628fa468aeeb2ba869", bytes: 2626658 }, vocab: File { archivo: "vocab.deen.spm.gz", sha256: "88dcd7fdbf20dc60837ce837244d0d55b20f7079f2cbd2ba8e63530632028310", bytes: 413879 } },
    Pair { code: "ende", arch: "base-memory", model: File { archivo: "model.ende.intgemm.alphas.bin.gz", sha256: "e3a74458faba3ab2752ed8355c5e3979f13395279c8fc1bd3f54a3c2316e4975", bytes: 22992073 }, lex: File { archivo: "lex.50.50.ende.s2t.bin.gz", sha256: "0370d79cda6fed5dfa8f9b2a0009459bd2766893825bb5b8b5114169d18da6c4", bytes: 2314750 }, vocab: File { archivo: "vocab.ende.spm.gz", sha256: "3b2ddbfac73f994f151a8994447d6b3d41ab0d3435da56f79c233f34d03e45c2", bytes: 413879 } },
    Pair { code: "iten", arch: "base-memory", model: File { archivo: "model.iten.intgemm.alphas.bin.gz", sha256: "0bc7221c2730723ac4477e8aa1d1d5bd0b9c3450cb8d006a6f86fe5da9129c27", bytes: 23301774 }, lex: File { archivo: "lex.50.50.iten.s2t.bin.gz", sha256: "504877085b31edfa3d31a1918a9a42c20fcbf85ff018caf46c54641db5538e62", bytes: 2532929 }, vocab: File { archivo: "vocab.iten.spm.gz", sha256: "df05fae498f519a828eb388cd08ec1b7205a8bcaf2405a5feb9f5e30c49a0977", bytes: 407598 } },
    Pair { code: "enit", arch: "base-memory", model: File { archivo: "model.enit.intgemm.alphas.bin.gz", sha256: "cfff470e9f29e27132723589a8bc985648f92773410e5f6fc43293d9e19f97f1", bytes: 23892889 }, lex: File { archivo: "lex.50.50.enit.s2t.bin.gz", sha256: "cd7ef06c0b872c15286a9796f105eb62693f14665490546ac70ce1c6c8f16d47", bytes: 2209348 }, vocab: File { archivo: "vocab.enit.spm.gz", sha256: "8f99a6f493bf7e1a03fbba19928d7dc7bf9a1b7938238467f3e80a58c0d50485", bytes: 407598 } },
    Pair { code: "pten", arch: "base-memory", model: File { archivo: "model.pten.intgemm.alphas.bin.gz", sha256: "f2d2bb46d452cef561d35504bd198fa6c6ffc47187ee987406a2ac05d9c3935f", bytes: 22700409 }, lex: File { archivo: "lex.50.50.pten.s2t.bin.gz", sha256: "b31185389533a97177cbf68ea756b78bfbaa24d31a865d72c6ed203fa414b2f6", bytes: 2487847 }, vocab: File { archivo: "vocab.pten.spm.gz", sha256: "28c9eb4fb13f8eb661f6bb098560a1bf368d25ff890275028ea9d4f3f97b0416", bytes: 408686 } },
    Pair { code: "enpt", arch: "base-memory", model: File { archivo: "model.enpt.intgemm.alphas.bin.gz", sha256: "afb5ae08a2e40b622cd191584cca1df00721fea43de85cec74191fc180370f08", bytes: 23340019 }, lex: File { archivo: "lex.50.50.enpt.s2t.bin.gz", sha256: "265cff4ca31d3fc95628181de98cf668868b44903d69680284dc456aa4191545", bytes: 2117608 }, vocab: File { archivo: "vocab.enpt.spm.gz", sha256: "c2fbaf26f10563c77fa95cca465ad3666f61dd08bfaef5bb170abd582901f389", bytes: 408686 } },
    Pair { code: "caen", arch: "base-memory", model: File { archivo: "model.caen.intgemm.alphas.bin.gz", sha256: "7b27f998a05917ca3f854d1ac45e70f8b23119d3b132114b57cbaaafe6cc63d0", bytes: 22787743 }, lex: File { archivo: "lex.50.50.caen.s2t.bin.gz", sha256: "3f8c8c81ab110e3dd77bca0c1b39e66e352cdf3da95e5275a148478cf81942f4", bytes: 2257590 }, vocab: File { archivo: "vocab.caen.spm.gz", sha256: "93398a42647c0af477281e9c2156f494641c18191800204b2516360ca1abb111", bytes: 409662 } },
    Pair { code: "enca", arch: "base-memory", model: File { archivo: "model.enca.intgemm.alphas.bin.gz", sha256: "78c40c9f71e3456021d7aadd4cfd4e0b3665bd202e31eb0da09d1b835503b28d", bytes: 23174479 }, lex: File { archivo: "lex.50.50.enca.s2t.bin.gz", sha256: "ee1445b2517bb5fc13312890d0154e847279e0a780d72ee5f3b5b13867ab84ce", bytes: 2085904 }, vocab: File { archivo: "vocab.enca.spm.gz", sha256: "873d5c52e9ff336a8dd24695de1ef4293c82f71e8e8a1c5370791292192c35d9", bytes: 409866 } },
];

/// Idiomas con modelos (todos pasan por el inglés).
pub const LANGS: &[&str] = &["es", "en", "fr", "de", "it", "pt", "ca"];

pub fn pair(code: &str) -> Option<&'static Pair> {
    PAIRS.iter().find(|p| p.code == code)
}

impl Pair {
    fn files(&self) -> [(&'static str, &File); 3] {
        [("model", &self.model), ("lex", &self.lex), ("vocab", &self.vocab)]
    }

    pub fn download_bytes(&self) -> u64 {
        self.files().iter().map(|(_, f)| f.bytes).sum()
    }
}

fn local_name(f: &File) -> &str {
    f.archivo.trim_end_matches(".gz")
}

pub fn pair_dir(root: &Path, code: &str) -> PathBuf {
    root.join("traduccion").join(code)
}

pub fn installed(root: &Path, p: &Pair) -> bool {
    p.files().iter().all(|(_, f)| pair_dir(root, p.code).join(local_name(f)).is_file())
}

#[derive(Serialize)]
pub struct PairStatus {
    pub par: &'static str,
    pub instalado: bool,
    /// Tamaño de la descarga, en bytes.
    pub descarga: u64,
}

pub fn status(root: &Path) -> Vec<PairStatus> {
    PAIRS.iter().map(|p| PairStatus { par: p.code, instalado: installed(root, p), descarga: p.download_bytes() }).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

const BASE: &str = "https://github.com/mozilla/firefox-translations-models/raw";

fn url(base: &str, p: &Pair, f: &File) -> String {
    format!("{base}/{COMMIT}/models/{}/{}/{}", p.arch, p.code, f.archivo)
}

/// Descarga los archivos que falten de un par. `progress(hecho, total)` en bytes.
pub fn download(root: &Path, code: &str, progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    let p = pair(code).ok_or("Par de idiomas desconocido")?;
    download_from(BASE, root, p, progress)
}

fn download_from(base: &str, root: &Path, p: &Pair, progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    let code = p.code;
    let dir = pair_dir(root, code);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let total = p.download_bytes();
    let mut done = 0u64;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into();

    for (_, f) in p.files() {
        let dest = dir.join(local_name(f));
        if dest.is_file() {
            done += f.bytes;
            progress(done, total);
            continue;
        }
        let mut resp = agent
            .get(&url(base, p, f))
            .call()
            .map_err(|e| format!("No se pudo descargar {}: {e}", f.archivo))?;
        let mut reader = resp.body_mut().with_config().limit(f.bytes + 1024).reader();
        let mut gz = Vec::with_capacity(f.bytes as usize);
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("Descarga interrumpida: {e}"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            gz.extend_from_slice(&buf[..n]);
            progress(done + gz.len() as u64, total);
        }
        if gz.len() as u64 != f.bytes || hex(&hasher.finalize()) != f.sha256 {
            return Err(format!("{} no coincide con la huella de Mozilla; no se ha guardado.", f.archivo));
        }
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(&gz[..]).read_to_end(&mut raw).map_err(|e| format!("Archivo dañado: {e}"))?;
        let tmp = dest.with_extension("part");
        std::fs::write(&tmp, raw).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        done += f.bytes;
        progress(done, total);
    }
    Ok(())
}

/// Un archivo del modelo ya instalado: "model", "lex" o "vocab".
pub fn read(root: &Path, code: &str, kind: &str) -> Result<Vec<u8>, String> {
    let p = pair(code).ok_or("Par de idiomas desconocido")?;
    let f = match kind {
        "model" => &p.model,
        "lex" => &p.lex,
        "vocab" => &p.vocab,
        _ => return Err("Archivo desconocido".into()),
    };
    std::fs::read(pair_dir(root, code).join(local_name(f))).map_err(|_| format!("Falta el modelo {code}: descárgalo en los ajustes."))
}

pub fn remove(root: &Path, code: &str) -> Result<(), String> {
    let dir = pair_dir(root, code);
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabla_completa() {
        for l in LANGS.iter().filter(|l| **l != "en") {
            assert!(pair(&format!("{l}en")).is_some(), "falta {l}en");
            assert!(pair(&format!("en{l}")).is_some(), "falta en{l}");
        }
        for p in PAIRS {
            assert_eq!(p.model.sha256.len(), 64);
            assert!(p.download_bytes() > 10_000_000);
        }
    }

    /// Descarga desde un servidor local: comprueba huella, descompresión y que
    /// un archivo alterado se rechaza sin guardarse.
    #[test]
    fn descarga_y_verificacion() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("doclip-trad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let www = dir.join(format!("www/{COMMIT}/models/tiny/xxen"));
        std::fs::create_dir_all(&www).unwrap();
        let gz = |data: &[u8]| {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        };
        let sha = |b: &[u8]| { let mut h = Sha256::new(); h.update(b); hex(&h.finalize()) };
        let parts = [("model.xxen.bin.gz", b"MODELO".as_slice()), ("lex.xxen.bin.gz", b"LEX"), ("vocab.xxen.spm.gz", b"VOCAB")];
        let mut files = Vec::new();
        for (name, data) in parts {
            let z = gz(data);
            std::fs::write(www.join(name), &z).unwrap();
            let leak: &'static str = Box::leak(sha(&z).into_boxed_str());
            files.push(File { archivo: Box::leak(name.to_string().into_boxed_str()), sha256: leak, bytes: z.len() as u64 });
        }
        let vocab = files.pop().unwrap();
        let lex = files.pop().unwrap();
        let model = files.pop().unwrap();
        let p = Pair { code: "xxen", arch: "tiny", model, lex, vocab };

        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let root = dir.join("www");
        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let mut stream = stream;
                let mut req = [0u8; 2048];
                let n = std::io::Read::read(&mut stream, &mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]);
                let path = line.split_whitespace().nth(1).unwrap_or("/").trim_start_matches("/raw/").to_string();
                let body = std::fs::read(root.join(&path)).unwrap_or_default();
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        let base = format!("http://127.0.0.1:{port}/raw");
        let store = dir.join("datos");
        let seen = std::sync::Mutex::new(0u64);
        download_from(&base, &store, &p, &|d, _| *seen.lock().unwrap() = d).unwrap();
        assert_eq!(std::fs::read(pair_dir(&store, "xxen").join("model.xxen.bin")).unwrap(), b"MODELO");
        assert_eq!(*seen.lock().unwrap(), p.download_bytes());
        assert!(installed(&store, &p));

        // Archivo alterado: se rechaza y no queda nada a medias.
        std::fs::write(www.join("lex.xxen.bin.gz"), gz(b"OTRO")).unwrap();
        remove(&store, "xxen").unwrap();
        let err = download_from(&base, &store, &p, &|_, _| {}).unwrap_err();
        assert!(err.contains("no coincide"), "{err}");
        assert!(!pair_dir(&store, "xxen").join("lex.xxen.bin").exists());
    }

    #[test]
    fn hex_sha256() {
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(hex(&h.finalize()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
