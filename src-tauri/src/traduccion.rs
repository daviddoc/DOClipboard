//! Modelos de traducción de Firefox (Mozilla, licencia MPL-2.0) para el motor
//! Bergamot. Se descargan bajo demanda y se comprueba la huella SHA-256 de cada
//! archivo antes de guardarlo en `<datos>/traduccion/<par>/`.
//!
//! Fuentes, por orden:
//! 1. El servidor de Firefox: la lista oficial de modelos (Remote Settings,
//!    colección `translations-models-v2`) y sus archivos .zst en la CDN.
//! 2. La misma CDN con las huellas fijadas en esta tabla, por si la lista no
//!    responde.
//! 3. El repositorio de GitHub de Mozilla (archivado en diciembre de 2025),
//!    con los modelos anteriores.
//!
//! Los tres archivos de un par (modelo, léxico y vocabulario) salen siempre de
//! la misma fuente: si una falla, se borra lo descargado y se prueba la
//! siguiente.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

const RECORDS: &str = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records";
const CDN: &str = "https://firefox-settings-attachments.cdn.mozilla.net";
const CDN_DIR: &str = "main-workspace/translations-models-v2";
const GITHUB: &str = "https://github.com/mozilla/firefox-translations-models/raw";
/// Commit de mozilla/firefox-translations-models del que salen las huellas.
const COMMIT: &str = "e7957fc407441a5e3e35bbcbf9d60d9b35764618";
/// Versión mayor de los modelos que admite el motor Bergamot incluido
/// (comprobado con el es→en 3.0, idéntico al de la CDN).
const MAJOR: u64 = 3;

/// Archivo de la CDN de Firefox (comprimido con zstd).
pub struct Pin {
    pub uuid: &'static str,
    /// Tamaño del .zst.
    pub bytes: u64,
    /// Huella y tamaño del archivo ya descomprimido.
    pub sha256: &'static str,
    pub tam: u64,
}

/// Archivo del repositorio de GitHub (comprimido con gzip).
pub struct Gz {
    pub archivo: &'static str,
    /// Huella del .gz, tal como la publica Git LFS.
    pub sha256: &'static str,
    pub bytes: u64,
}

/// Un sentido de traducción. Los tres archivos van en el orden de `KINDS`.
pub struct Pair {
    pub code: &'static str,
    pub mozilla: [Pin; 3],
    pub github: [Gz; 3],
}

const KINDS: [&str; 3] = ["model", "lex", "vocab"];

pub const PAIRS: &[Pair] = &[
    Pair {
        code: "esen",
        mozilla: [Pin { uuid: "fccccf6a-6d29-407d-82a5-0cf73b23d892", bytes: 22849210, sha256: "4aed7734152ae0045d1a69ae49c86cfda18f53c61f90e95e1d1de1c7c7c3b033", tam: 31561787 },
                  Pin { uuid: "64f16997-3cf3-4cc8-a069-b143760b1173", bytes: 1880457, sha256: "e2610211d3b9577d012638fe7e7e74ed7b4b708ce96b9e792e67c282a6492daa", tam: 4636248 },
                  Pin { uuid: "2239f64b-dfc4-41c1-9e06-d532dce7b246", bytes: 348996, sha256: "5ae254fa9b15aa182e70fd2a6186b1333c63a29a48043a9224c6aa4fcac058ad", tam: 816054 }],
        github: [Gz { archivo: "model.esen.intgemm.alphas.bin.gz", sha256: "54247f1e057180bca1d404dfd5c12836f65bc96cef7af98e59e55acb8bd093b1", bytes: 23288494 },
                 Gz { archivo: "lex.50.50.esen.s2t.bin.gz", sha256: "3d7856bfa3b12804bdc80f12fd828fd9062c462113ab73fbf87c5c3b68420813", bytes: 2543246 },
                 Gz { archivo: "vocab.esen.spm.gz", sha256: "1658b529b8858cf2e1e8cef2c4e2d69654d77b5f714ac52205864b336dfeb3ee", bytes: 409312 }],
    },
    Pair {
        code: "enes",
        mozilla: [Pin { uuid: "1d705201-9be0-40c4-a0b4-18d1e3973777", bytes: 22085725, sha256: "3b1c399511c01c84c36fae5c0524df44096288efdc8236e182b5c97d7ad2244c", tam: 31561787 },
                  Pin { uuid: "51318160-1249-451f-80fb-12e61f8c1def", bytes: 1687731, sha256: "7d51237c0a07027dcd61643cfbbb0f8c48597d19907ef53d2cae9d6bec2cf25c", tam: 4198436 },
                  Pin { uuid: "b2b5907b-8759-4cc8-a721-89c283e6e45b", bytes: 348996, sha256: "5ae254fa9b15aa182e70fd2a6186b1333c63a29a48043a9224c6aa4fcac058ad", tam: 816054 }],
        github: [Gz { archivo: "model.enes.intgemm.alphas.bin.gz", sha256: "fe4025fde24a4d5f80533cfb7acd53d0eb7f194dfc2d8f427f0d4563cfb6ac06", bytes: 22698792 },
                 Gz { archivo: "lex.50.50.enes.s2t.bin.gz", sha256: "37a067966f28ff0ba430fddb7412bc5b07afa2cd2fd5a46d9ad74045a1a06380", bytes: 2265250 },
                 Gz { archivo: "vocab.enes.spm.gz", sha256: "ae2760c04bc6eb5362b16e5c2f145c376bb04bac421c33ba3c0766805e6f03b3", bytes: 409312 }],
    },
    Pair {
        code: "fren",
        mozilla: [Pin { uuid: "3a84a714-bfc7-4e52-81a1-b08d5d9421d2", bytes: 22712124, sha256: "15f997bc0d13808b0b0fbd0786e684a3c8a52adcd8071844b76123fdacbf2b90", tam: 31561787 },
                  Pin { uuid: "7238348a-b118-40f8-9e17-327fb54b2dc8", bytes: 1959170, sha256: "87c6752ea908f5f0347c10ac0cf7d80d9c2f4f20c81c90168f3e8230b56d4440", tam: 4824120 },
                  Pin { uuid: "671f09a0-12a2-436e-94d8-2575a4594c2a", bytes: 348946, sha256: "783abf3abe075afdf8d85d233994bef2c3a064e935ab1bed946820aff6ac002a", tam: 814404 }],
        github: [Gz { archivo: "model.fren.intgemm.alphas.bin.gz", sha256: "06b1eeedd3944260d00a393d12ec7192490c5b7c930b97212faf4d5f5c90a2ee", bytes: 23175075 },
                 Gz { archivo: "lex.50.50.fren.s2t.bin.gz", sha256: "395aa7767220e1bcfc085f2b2787ff98005d0075e55451f1e0832885e3d9642a", bytes: 2649934 },
                 Gz { archivo: "vocab.fren.spm.gz", sha256: "8d15b219ffd32327b4cabf0d94a05a4fecb8923a4f386badbcbe5e86ede453a7", bytes: 409706 }],
    },
    Pair {
        code: "enfr",
        mozilla: [Pin { uuid: "570d07a3-d360-430f-bbb4-37d89715bcfb", bytes: 22542574, sha256: "6322e296d4fecfe395a8d5723da4ec37ecbe6d7613bb1dfcf4b28e2a47498b68", tam: 31561787 },
                  Pin { uuid: "bff0d10a-d07a-4873-a5a7-a6b7af42bf86", bytes: 1703263, sha256: "2585ed98d3af0bc949865aedeb390493d591f56870814376e73e4144c41ed059", tam: 4372936 },
                  Pin { uuid: "faa168f7-1b8d-4d29-9267-cc5e1bac3c73", bytes: 348946, sha256: "783abf3abe075afdf8d85d233994bef2c3a064e935ab1bed946820aff6ac002a", tam: 814404 }],
        github: [Gz { archivo: "model.enfr.intgemm.alphas.bin.gz", sha256: "22cdaf3dc9a1da6e5818b5576737182467f3cd97e6fd6f94e4273eb7b56d1e3f", bytes: 23045432 },
                 Gz { archivo: "lex.50.50.enfr.s2t.bin.gz", sha256: "055987f0b585b61c4914fb4469e2392fda0b25d3f7784275974f920e7b631997", bytes: 2297334 },
                 Gz { archivo: "vocab.enfr.spm.gz", sha256: "5dcadaad8191fb4eb7677bce07098a20221dec95976a4db796f3a17cc82b4541", bytes: 409706 }],
    },
    Pair {
        code: "deen",
        mozilla: [Pin { uuid: "172680a0-ffd1-4c00-8b35-216898c4f462", bytes: 21611407, sha256: "3e6f7c2c2425d10824797270b382bee718ff34af2cab9308841c82ca46dc6f20", tam: 31561787 },
                  Pin { uuid: "87ba9213-f69e-4e31-9251-aa2e297d1f26", bytes: 1953706, sha256: "113b98460468360cca68c042e1cddf49c4e1931cbb975ed04349c9a3bd607010", tam: 4945796 },
                  Pin { uuid: "3187809f-ec68-4da1-8149-f9c4b0f36644", bytes: 352776, sha256: "69f730becafa48e3bb2c244eab66456877c08959a02f2bd5519b5a3088b62f9c", tam: 810073 }],
        github: [Gz { archivo: "model.deen.intgemm.alphas.bin.gz", sha256: "38b245bcfc23f6d61fd98a187436ea1320a38f41896df411b103df3e83f51681", bytes: 22403755 },
                 Gz { archivo: "lex.50.50.deen.s2t.bin.gz", sha256: "231e9caf62e0e867775d5f4c1f4cfae21e37c70d9bf2bd628fa468aeeb2ba869", bytes: 2626658 },
                 Gz { archivo: "vocab.deen.spm.gz", sha256: "88dcd7fdbf20dc60837ce837244d0d55b20f7079f2cbd2ba8e63530632028310", bytes: 413879 }],
    },
    Pair {
        code: "ende",
        mozilla: [Pin { uuid: "210d5dea-12cc-4960-9f6a-aa21740c6735", bytes: 22461496, sha256: "8df29d9494d19f47fd5d97c6a73474c6f657e9f81c1a607c431d02befdf3810f", tam: 31561787 },
                  Pin { uuid: "7b8929f7-c5c2-4869-9193-12821a86354d", bytes: 1696246, sha256: "7ed39f1cffbd68a27ddf05bbfe068de2060f1d7e69f1a20e27ae923551dd7393", tam: 4347672 },
                  Pin { uuid: "a850d21e-c220-45ea-b978-a826a9248e64", bytes: 352776, sha256: "69f730becafa48e3bb2c244eab66456877c08959a02f2bd5519b5a3088b62f9c", tam: 810073 }],
        github: [Gz { archivo: "model.ende.intgemm.alphas.bin.gz", sha256: "e3a74458faba3ab2752ed8355c5e3979f13395279c8fc1bd3f54a3c2316e4975", bytes: 22992073 },
                 Gz { archivo: "lex.50.50.ende.s2t.bin.gz", sha256: "0370d79cda6fed5dfa8f9b2a0009459bd2766893825bb5b8b5114169d18da6c4", bytes: 2314750 },
                 Gz { archivo: "vocab.ende.spm.gz", sha256: "3b2ddbfac73f994f151a8994447d6b3d41ab0d3435da56f79c233f34d03e45c2", bytes: 413879 }],
    },
    Pair {
        code: "iten",
        mozilla: [Pin { uuid: "24527d9a-7ab8-40e3-a240-f894e0244371", bytes: 22858815, sha256: "21b70978ce2f3b4da7a06b5de86a09abe3acd30b9eee1b2ebb3582b9bad790bf", tam: 31561787 },
                  Pin { uuid: "6a146710-1ffc-415e-995e-18588e56f40d", bytes: 1878098, sha256: "0700d6d70b30490e68ff9deca0b45b80310745b491855bde3a13e1692d0cbce1", tam: 4713616 },
                  Pin { uuid: "352a4445-9c4b-43df-a292-c76cb040f428", bytes: 346942, sha256: "3ef0211d4ae6db21440892f180f2019fe2bfc110a330ffa9d2eca9665e4f2bc5", tam: 812724 }],
        github: [Gz { archivo: "model.iten.intgemm.alphas.bin.gz", sha256: "0bc7221c2730723ac4477e8aa1d1d5bd0b9c3450cb8d006a6f86fe5da9129c27", bytes: 23301774 },
                 Gz { archivo: "lex.50.50.iten.s2t.bin.gz", sha256: "504877085b31edfa3d31a1918a9a42c20fcbf85ff018caf46c54641db5538e62", bytes: 2532929 },
                 Gz { archivo: "vocab.iten.spm.gz", sha256: "df05fae498f519a828eb388cd08ec1b7205a8bcaf2405a5feb9f5e30c49a0977", bytes: 407598 }],
    },
    Pair {
        code: "enit",
        mozilla: [Pin { uuid: "3869680e-cedc-4af2-9167-bee368caa4be", bytes: 23600729, sha256: "248f47568788ecc351da7e5e07064d4153b4f71e011364ae2c931ffeec4d1cc2", tam: 31561787 },
                  Pin { uuid: "598d567f-4a7e-4ae8-b9b2-0c4edbc01aa6", bytes: 1646871, sha256: "8b21914804625b2777dae7fdb636eb78f02a3eb8b7bceaa50f29ac740961da93", tam: 4133192 },
                  Pin { uuid: "6779446e-354e-44ec-a0d1-f3435c340b86", bytes: 346942, sha256: "3ef0211d4ae6db21440892f180f2019fe2bfc110a330ffa9d2eca9665e4f2bc5", tam: 812724 }],
        github: [Gz { archivo: "model.enit.intgemm.alphas.bin.gz", sha256: "cfff470e9f29e27132723589a8bc985648f92773410e5f6fc43293d9e19f97f1", bytes: 23892889 },
                 Gz { archivo: "lex.50.50.enit.s2t.bin.gz", sha256: "cd7ef06c0b872c15286a9796f105eb62693f14665490546ac70ce1c6c8f16d47", bytes: 2209348 },
                 Gz { archivo: "vocab.enit.spm.gz", sha256: "8f99a6f493bf7e1a03fbba19928d7dc7bf9a1b7938238467f3e80a58c0d50485", bytes: 407598 }],
    },
    Pair {
        code: "pten",
        mozilla: [Pin { uuid: "193c17c2-1c17-4fd3-b810-7de7d376a4ea", bytes: 22030075, sha256: "7b854f1ec5a485dd33efd7c1bc01dd7d5a57f566957c5e47722af333f0ce9157", tam: 31561787 },
                  Pin { uuid: "35d7b065-8aca-4f7e-82dd-9b2cc287a7f6", bytes: 1850036, sha256: "2685d8b6530be92a4db4cc61f15a097eb114552be15cb6c1699e9d2d99d24470", tam: 4634492 },
                  Pin { uuid: "ae51a6b3-800f-4198-8b27-c805216f1979", bytes: 348792, sha256: "d9f46182823d5bbc84201252b2dfcac28f63e561f0ec827ed858f241864c9def", tam: 816726 }],
        github: [Gz { archivo: "model.pten.intgemm.alphas.bin.gz", sha256: "f2d2bb46d452cef561d35504bd198fa6c6ffc47187ee987406a2ac05d9c3935f", bytes: 22700409 },
                 Gz { archivo: "lex.50.50.pten.s2t.bin.gz", sha256: "b31185389533a97177cbf68ea756b78bfbaa24d31a865d72c6ed203fa414b2f6", bytes: 2487847 },
                 Gz { archivo: "vocab.pten.spm.gz", sha256: "28c9eb4fb13f8eb661f6bb098560a1bf368d25ff890275028ea9d4f3f97b0416", bytes: 408686 }],
    },
    Pair {
        code: "enpt",
        mozilla: [Pin { uuid: "90cb3b8f-d3bd-4584-9b49-f3072a952582", bytes: 22901341, sha256: "07892fd2544ee79dcb643615d8f2debb9793fae16842e87c328e27a3dd26a770", tam: 31561787 },
                  Pin { uuid: "94532a3d-b009-4b56-9ffb-213a052c22fe", bytes: 1588521, sha256: "ccb4c31c9e1899d77a200e71a86958e6ef6c8649627d0bbf3f873b57d9f236bd", tam: 3970340 },
                  Pin { uuid: "1ae15c1a-90b6-4c32-8dfa-50dbb710904c", bytes: 348792, sha256: "d9f46182823d5bbc84201252b2dfcac28f63e561f0ec827ed858f241864c9def", tam: 816726 }],
        github: [Gz { archivo: "model.enpt.intgemm.alphas.bin.gz", sha256: "afb5ae08a2e40b622cd191584cca1df00721fea43de85cec74191fc180370f08", bytes: 23340019 },
                 Gz { archivo: "lex.50.50.enpt.s2t.bin.gz", sha256: "265cff4ca31d3fc95628181de98cf668868b44903d69680284dc456aa4191545", bytes: 2117608 },
                 Gz { archivo: "vocab.enpt.spm.gz", sha256: "c2fbaf26f10563c77fa95cca465ad3666f61dd08bfaef5bb170abd582901f389", bytes: 408686 }],
    },
    Pair {
        code: "caen",
        mozilla: [Pin { uuid: "908bd013-ac93-4a2d-9dbf-639d42d4a6b6", bytes: 22168642, sha256: "b7f9c70823052f60c257eb1c4eff893abea3648aa9d1c23c8774e1e5ef061434", tam: 31561787 },
                  Pin { uuid: "946cc7eb-d2fe-4170-ab8f-ccce07663a7a", bytes: 1667664, sha256: "74880047539925630601d61aa6c29a0672046236ca6cf33eeaf6f6f6690e914e", tam: 4359552 },
                  Pin { uuid: "25d8affa-0c00-43d0-a507-2751e3275e51", bytes: 349163, sha256: "6d22da90905873c2793d0805e34e5c27901b16e7e7a7a427696696f67dfe1f0e", tam: 810273 }],
        github: [Gz { archivo: "model.caen.intgemm.alphas.bin.gz", sha256: "7b27f998a05917ca3f854d1ac45e70f8b23119d3b132114b57cbaaafe6cc63d0", bytes: 22787743 },
                 Gz { archivo: "lex.50.50.caen.s2t.bin.gz", sha256: "3f8c8c81ab110e3dd77bca0c1b39e66e352cdf3da95e5275a148478cf81942f4", bytes: 2257590 },
                 Gz { archivo: "vocab.caen.spm.gz", sha256: "93398a42647c0af477281e9c2156f494641c18191800204b2516360ca1abb111", bytes: 409662 }],
    },
    Pair {
        code: "enca",
        mozilla: [Pin { uuid: "0824541f-1569-41c1-9cef-89e15ae1ae23", bytes: 22714103, sha256: "735881c99ff303e55eb2e92a3b86762523d5dd1a4797b2574b851062051426ee", tam: 31561787 },
                  Pin { uuid: "6c1acc5c-0e63-4d59-85f1-7750e111d587", bytes: 1538773, sha256: "8f2151a7fb75454f5167a8df8758ec02ab02c0302893851bad7caa6b729822fb", tam: 4344092 },
                  Pin { uuid: "528ab11c-7a99-453b-94e5-297354f5e254", bytes: 349175, sha256: "64ebcb5f6cb5a954ced615e48a44a85e77a644e4910544014b299b8ee0fa1b1f", tam: 810653 }],
        github: [Gz { archivo: "model.enca.intgemm.alphas.bin.gz", sha256: "78c40c9f71e3456021d7aadd4cfd4e0b3665bd202e31eb0da09d1b835503b28d", bytes: 23174479 },
                 Gz { archivo: "lex.50.50.enca.s2t.bin.gz", sha256: "ee1445b2517bb5fc13312890d0154e847279e0a780d72ee5f3b5b13867ab84ce", bytes: 2085904 },
                 Gz { archivo: "vocab.enca.spm.gz", sha256: "873d5c52e9ff336a8dd24695de1ef4293c82f71e8e8a1c5370791292192c35d9", bytes: 409866 }],
    },
];

/// Idiomas con modelos (todos pasan por el inglés).
pub const LANGS: &[&str] = &["es", "en", "fr", "de", "it", "pt", "ca"];

pub fn pair(code: &str) -> Option<&'static Pair> {
    PAIRS.iter().find(|p| p.code == code)
}

impl Pair {
    pub fn download_bytes(&self) -> u64 {
        self.mozilla.iter().map(|f| f.bytes).sum()
    }
}

/// Nombre del archivo instalado, el mismo venga de donde venga.
fn local_name(code: &str, kind: &str) -> String {
    match kind {
        "model" => format!("model.{code}.intgemm.alphas.bin"),
        "lex" => format!("lex.50.50.{code}.s2t.bin"),
        _ => format!("vocab.{code}.spm"),
    }
}

pub fn pair_dir(root: &Path, code: &str) -> PathBuf {
    root.join("traduccion").join(code)
}

pub fn installed(root: &Path, p: &Pair) -> bool {
    KINDS.iter().all(|k| pair_dir(root, p.code).join(local_name(p.code, k)).is_file())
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

fn sha256(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex(&h.finalize())
}

/* ---------- Fuentes ---------- */

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pack {
    Zstd,
    Gzip,
}

#[derive(Clone, Debug)]
struct Want {
    kind: &'static str,
    url: String,
    pack: Pack,
    /// Tamaño esperado de la descarga (para el progreso y como límite).
    bytes: u64,
    /// Huella de lo descargado, si la hay.
    sha_packed: Option<String>,
    /// Huella y tamaño de lo descomprimido, si los hay.
    sha_raw: Option<String>,
    raw: Option<u64>,
}

struct Source {
    name: &'static str,
    files: Vec<Want>,
}

/// Direcciones de las fuentes; en las pruebas apuntan a un servidor local.
struct Urls {
    records: String,
    cdn: String,
    github: String,
}

impl Urls {
    fn mozilla() -> Self {
        Urls { records: RECORDS.into(), cdn: CDN.into(), github: GITHUB.into() }
    }
}

/// Un registro de la lista de Firefox con lo que hace falta.
#[derive(Clone, Debug, PartialEq)]
struct Record {
    file_type: String,
    src: String,
    trg: String,
    version: Vec<u64>,
    architecture: String,
    location: String,
    size: u64,
    hash: Option<String>,
    raw_hash: Option<String>,
    raw_size: Option<u64>,
}

/// Lee la respuesta de Remote Settings. Se saltan los registros incompletos,
/// las versiones de prueba (3.0a1) y los que son solo para Android.
fn parse_records(body: &str) -> Result<Vec<Record>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("la lista no es JSON válido ({e})"))?;
    let data = v.get("data").and_then(|d| d.as_array()).ok_or("la lista no tiene registros")?;
    let s = |r: &serde_json::Value, k: &str| r.get(k).and_then(|x| x.as_str()).map(str::to_string);
    let mut out = Vec::new();
    for r in data {
        let Some(att) = r.get("attachment") else { continue };
        let (Some(file_type), Some(src), Some(trg), Some(version), Some(location)) =
            (s(r, "fileType"), s(r, "sourceLanguage"), s(r, "targetLanguage"), s(r, "version"), s(att, "location"))
        else {
            continue;
        };
        let Ok(version) = version.split('.').map(|p| p.parse::<u64>()).collect::<Result<Vec<_>, _>>() else { continue };
        let filtro = s(r, "filter_expression").unwrap_or_default().replace(' ', "");
        if filtro.contains("=='Android'") {
            continue;
        }
        out.push(Record {
            file_type,
            src,
            trg,
            version,
            architecture: s(r, "architecture").unwrap_or_default(),
            location,
            size: att.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
            hash: s(att, "hash"),
            raw_hash: s(r, "decompressedHash"),
            raw_size: r.get("decompressedSize").and_then(|x| x.as_u64()),
        });
    }
    Ok(out)
}

/// Los tres archivos más recientes de un par (misma versión y arquitectura),
/// prefiriendo `base-memory`, la que se ha probado con el motor.
fn pick_live(records: &[Record], code: &str) -> Option<[Record; 3]> {
    let (src, trg) = code.split_at(2);
    fn of<'a>(records: &'a [Record], src: &'a str, trg: &'a str, kind: &'a str) -> impl Iterator<Item = &'a Record> {
        records.iter().filter(move |r| r.src == src && r.trg == trg && r.file_type == kind && r.version.first() == Some(&MAJOR))
    }
    let mut models: Vec<&Record> = of(records, src, trg, "model").collect();
    models.sort_by(|a, b| {
        (a.architecture == "base-memory", &a.version).cmp(&(b.architecture == "base-memory", &b.version)).reverse()
    });
    for m in models {
        let same = |kind: &str| of(records, src, trg, kind).find(|r| r.version == m.version && r.architecture == m.architecture).cloned();
        if let (Some(lex), Some(vocab)) = (same("lex"), same("vocab")) {
            return Some([m.clone(), lex, vocab]);
        }
    }
    None
}

fn live_source(urls: &Urls, recs: &[Record; 3]) -> Source {
    let files = recs
        .iter()
        .zip(KINDS)
        .map(|(r, kind)| Want {
            kind,
            url: format!("{}/{}", urls.cdn, r.location),
            pack: Pack::Zstd,
            bytes: r.size,
            sha_packed: r.hash.clone(),
            sha_raw: r.raw_hash.clone(),
            raw: r.raw_size,
        })
        .collect();
    Source { name: "Mozilla", files }
}

fn pinned_source(urls: &Urls, p: &Pair) -> Source {
    let files = p
        .mozilla
        .iter()
        .zip(KINDS)
        .map(|(f, kind)| Want {
            kind,
            url: format!("{}/{CDN_DIR}/{}.zst", urls.cdn, f.uuid),
            pack: Pack::Zstd,
            bytes: f.bytes,
            sha_packed: None,
            sha_raw: Some(f.sha256.into()),
            raw: Some(f.tam),
        })
        .collect();
    Source { name: "Mozilla (huellas fijadas)", files }
}

fn github_source(urls: &Urls, p: &Pair) -> Source {
    let files = p
        .github
        .iter()
        .zip(KINDS)
        .map(|(f, kind)| Want {
            kind,
            url: format!("{}/{COMMIT}/models/base-memory/{}/{}", urls.github, p.code, f.archivo),
            pack: Pack::Gzip,
            bytes: f.bytes,
            sha_packed: Some(f.sha256.into()),
            sha_raw: None,
            raw: None,
        })
        .collect();
    Source { name: "GitHub", files }
}

/* ---------- Descarga ---------- */

pub(crate) fn agent() -> ureq::Agent {
    // Certificados del sistema: así funciona también en redes que inspeccionan
    // HTTPS con su propia autoridad (redes corporativas, de la Junta…).
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent(concat!("DOClipboard/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn host(url: &str) -> &str {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url)
}

fn describe(e: &ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(c) => format!("el servidor respondió {c}"),
        ureq::Error::Timeout(_) => "no respondió a tiempo".into(),
        other => other.to_string(),
    }
}

pub(crate) fn get(agent: &ureq::Agent, url: &str, limit: u64, mut on_chunk: impl FnMut(usize)) -> Result<Vec<u8>, String> {
    let mut resp = agent.get(url).call().map_err(|e| format!("{}: {}", host(url), describe(&e)))?;
    let mut reader = resp.body_mut().with_config().limit(limit).reader();
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("{}: descarga interrumpida ({e})", host(url)))?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        on_chunk(out.len());
    }
    Ok(out)
}

fn fetch_records(agent: &ureq::Agent, url: &str) -> Result<Vec<Record>, String> {
    let body = get(agent, url, 64 << 20, |_| {})?;
    parse_records(&String::from_utf8_lossy(&body))
}

fn unpack(data: &[u8], pack: Pack, limit: u64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let r = match pack {
        Pack::Zstd => {
            let dec = ruzstd::decoding::StreamingDecoder::new(data).map_err(|e| format!("archivo dañado ({e})"))?;
            dec.take(limit + 1).read_to_end(&mut out)
        }
        Pack::Gzip => flate2::read::GzDecoder::new(data).take(limit + 1).read_to_end(&mut out),
    };
    r.map_err(|e| format!("archivo dañado ({e})"))?;
    if out.len() as u64 > limit {
        return Err("archivo más grande de lo esperado".into());
    }
    Ok(out)
}

/// Descarga los tres archivos de una fuente. Si algo falla, no deja nada.
fn fetch_source(agent: &ureq::Agent, root: &Path, code: &str, src: &Source, progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    let dir = pair_dir(root, code);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let total: u64 = src.files.iter().map(|f| f.bytes).sum();
    let mut done = 0u64;
    let result = (|| {
        for f in &src.files {
            let name = local_name(code, f.kind);
            let limit = if f.bytes > 0 { f.bytes + 1024 } else { 256 << 20 };
            let data = get(agent, &f.url, limit, |n| progress(done + n as u64, total))?;
            if f.bytes > 0 && data.len() as u64 != f.bytes {
                return Err(format!("{name}: tamaño inesperado ({} bytes, se esperaban {})", data.len(), f.bytes));
            }
            if let Some(h) = &f.sha_packed {
                if &sha256(&data) != h {
                    return Err(format!("{name}: no coincide con la huella de Mozilla"));
                }
            }
            let raw = unpack(&data, f.pack, f.raw.unwrap_or(512 << 20)).map_err(|e| format!("{name}: {e}"))?;
            if f.raw.is_some_and(|n| n != raw.len() as u64) || f.sha_raw.as_ref().is_some_and(|h| &sha256(&raw) != h) {
                return Err(format!("{name}: no coincide con la huella de Mozilla"));
            }
            let dest = dir.join(&name);
            let tmp = dest.with_extension("part");
            std::fs::write(&tmp, raw).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
            done += f.bytes;
            progress(done, total);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

/// Descarga un par. `progress(hecho, total)` en bytes. Si todas las fuentes
/// fallan, el error dice qué pasó con cada una.
pub fn download(root: &Path, code: &str, progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    let p = pair(code).ok_or("Par de idiomas desconocido")?;
    download_with(&Urls::mozilla(), root, p, progress)
}

fn download_with(urls: &Urls, root: &Path, p: &Pair, progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    let code = p.code;
    let agent = agent();
    let mut errors = Vec::new();
    let mut sources = Vec::new();
    let pinned = pinned_source(urls, p);
    match fetch_records(&agent, &urls.records) {
        Ok(recs) => match pick_live(&recs, code) {
            Some(r) => {
                let live = live_source(urls, &r);
                // Si la lista da los mismos archivos que la tabla, basta con una.
                let same = live.files.iter().zip(&pinned.files).all(|(a, b)| a.sha_raw == b.sha_raw);
                sources.push(live);
                if !same {
                    sources.push(pinned);
                }
            }
            None => {
                errors.push("Mozilla: la lista no trae este par".to_string());
                sources.push(pinned);
            }
        },
        Err(e) => {
            errors.push(format!("lista de modelos: {e}"));
            sources.push(pinned);
        }
    }
    sources.push(github_source(urls, p));
    for s in &sources {
        match fetch_source(&agent, root, code, s, progress) {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(format!("{}: {e}", s.name)),
        }
    }
    Err(format!("No se pudo descargar el modelo. {}", errors.join(" · ")))
}

/// Un archivo del modelo ya instalado: "model", "lex" o "vocab".
pub fn read(root: &Path, code: &str, kind: &str) -> Result<Vec<u8>, String> {
    pair(code).ok_or("Par de idiomas desconocido")?;
    if !KINDS.contains(&kind) {
        return Err("Archivo desconocido".into());
    }
    std::fs::read(pair_dir(root, code).join(local_name(code, kind))).map_err(|_| format!("Falta el modelo {code}: descárgalo en los ajustes."))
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
    use std::io::Write;

    #[test]
    fn tabla_completa() {
        for l in LANGS.iter().filter(|l| **l != "en") {
            assert!(pair(&format!("{l}en")).is_some(), "falta {l}en");
            assert!(pair(&format!("en{l}")).is_some(), "falta en{l}");
        }
        for p in PAIRS {
            for f in &p.mozilla {
                assert_eq!(f.sha256.len(), 64);
                assert_eq!(f.uuid.len(), 36);
                assert!(f.tam > f.bytes);
            }
            assert_eq!(p.mozilla[0].tam, 31_561_787, "{}", p.code);
            assert!(p.download_bytes() > 20_000_000);
            for f in &p.github {
                assert!(f.archivo.contains(p.code));
            }
        }
        // Ida y vuelta comparten vocabulario.
        assert_eq!(pair("esen").unwrap().mozilla[2].sha256, pair("enes").unwrap().mozilla[2].sha256);
    }

    #[test]
    fn hex_sha256() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    fn rec(kind: &str, version: &str, arch: &str, loc: &str, extra: &str) -> String {
        format!(
            r#"{{"fileType":"{kind}","sourceLanguage":"xx","targetLanguage":"en","version":"{version}","architecture":"{arch}"{extra},"attachment":{{"location":"{loc}","size":5,"hash":"h"}},"decompressedHash":"d","decompressedSize":9}}"#
        )
    }

    #[test]
    fn eleccion_en_la_lista() {
        let body = format!(
            r#"{{"data":[{},{},{},{},{},{},{},{},{},{}]}}"#,
            rec("model", "3.0", "base-memory", "m30", ""),
            rec("lex", "3.0", "base-memory", "l30", ""),
            rec("vocab", "3.0", "base-memory", "v30", ""),
            rec("model", "3.1", "base-memory", "m31", r#","filter_expression":"env.appinfo.OS != 'Android'""#),
            rec("lex", "3.1", "base-memory", "l31", ""),
            rec("vocab", "3.1", "base-memory", "v31", ""),
            // Ignorados: versión de prueba, mayor nueva, solo Android, sin léxico.
            rec("model", "3.2a1", "base-memory", "alfa", ""),
            rec("model", "4.0", "base-memory", "m40", ""),
            rec("model", "3.5", "base-memory", "android", r#","filter_expression":"env.appinfo.OS == 'Android'""#),
            rec("model", "3.9", "base", "sinlex", ""),
        );
        let recs = parse_records(&body).unwrap();
        assert_eq!(recs.len(), 8);
        let [m, l, v] = pick_live(&recs, "xxen").unwrap();
        assert_eq!((m.location.as_str(), l.location.as_str(), v.location.as_str()), ("m31", "l31", "v31"));
        assert!(pick_live(&recs, "enxx").is_none());
        assert!(parse_records("<html>").is_err());
    }

    /// Servidor local: sirve los archivos de `www`, 404 si no existen.
    fn serve(www: PathBuf) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in server.incoming().flatten() {
                let mut req = [0u8; 4096];
                let n = std::io::Read::read(&mut stream, &mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]);
                let path = line.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                match std::fs::read(www.join(&path)) {
                    Ok(body) => {
                        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = stream.write_all(&body);
                    }
                    Err(_) => {
                        let _ = write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    fn zst(data: &[u8]) -> Vec<u8> {
        ruzstd::encoding::compress_to_vec(data, ruzstd::encoding::CompressionLevel::Fastest)
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    /// Prueba de punta a punta de las tres fuentes y de los fallos.
    #[test]
    fn fuentes_en_orden() {
        let dir = std::env::temp_dir().join(format!("doclip-trad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let www = dir.join("www");
        let cdn = www.join(format!("cdn/{CDN_DIR}"));
        let gh = www.join(format!("gh/{COMMIT}/models/base-memory/xxen"));
        std::fs::create_dir_all(&cdn).unwrap();
        std::fs::create_dir_all(&gh).unwrap();

        // Contenido "nuevo" (lista), "fijado" (tabla) y "antiguo" (GitHub).
        let nuevo = [b"MODELO 3.1".as_slice(), b"LEX 3.1", b"VOCAB 3.1"];
        let fijado = [b"MODELO 3.0".as_slice(), b"LEX 3.0", b"VOCAB 3.0"];
        let antiguo = [b"MODELO 2".as_slice(), b"LEX 2", b"VOCAB 2"];
        let mut records = Vec::new();
        let mut pins = Vec::new();
        let mut gzs = Vec::new();
        for (i, kind) in KINDS.iter().enumerate() {
            let z = zst(nuevo[i]);
            let loc = format!("{CDN_DIR}/nuevo-{kind}.zst");
            std::fs::write(www.join("cdn").join(&loc), &z).unwrap();
            records.push(format!(
                r#"{{"fileType":"{kind}","sourceLanguage":"xx","targetLanguage":"en","version":"3.1","architecture":"base-memory","attachment":{{"location":"{loc}","size":{},"hash":"{}"}},"decompressedHash":"{}","decompressedSize":{}}}"#,
                z.len(), sha256(&z), sha256(nuevo[i]), nuevo[i].len()
            ));
            let uuid = leak(format!("{:0>36}", i));
            let z = zst(fijado[i]);
            std::fs::write(cdn.join(format!("{uuid}.zst")), &z).unwrap();
            pins.push(Pin { uuid, bytes: z.len() as u64, sha256: leak(sha256(fijado[i])), tam: fijado[i].len() as u64 });
            let g = gz(antiguo[i]);
            let archivo = leak(format!("{}.gz", local_name("xxen", kind)));
            std::fs::write(gh.join(archivo), &g).unwrap();
            gzs.push(Gz { archivo, sha256: leak(sha256(&g)), bytes: g.len() as u64 });
        }
        std::fs::write(www.join("records"), format!(r#"{{"data":[{}]}}"#, records.join(","))).unwrap();
        let p = Pair {
            code: "xxen",
            mozilla: pins.try_into().ok().unwrap(),
            github: gzs.try_into().ok().unwrap(),
        };
        let base = serve(www.clone());
        let urls = Urls { records: format!("{base}/records"), cdn: format!("{base}/cdn"), github: format!("{base}/gh") };
        let store = dir.join("datos");
        let model = || std::fs::read(pair_dir(&store, "xxen").join(local_name("xxen", "model"))).unwrap();

        // 1. Lo más reciente de la lista, con el progreso hasta el final.
        let seen = std::sync::Mutex::new((0u64, 0u64));
        download_with(&urls, &store, &p, &|d, t| *seen.lock().unwrap() = (d, t)).unwrap();
        assert_eq!(model(), b"MODELO 3.1");
        let (d, t) = *seen.lock().unwrap();
        assert_eq!(d, t);
        assert!(installed(&store, &p));

        // 2. Un archivo de la lista alterado: se usa la tabla fijada.
        std::fs::write(www.join(format!("cdn/{CDN_DIR}/nuevo-lex.zst")), zst(b"OTRO")).unwrap();
        download_with(&urls, &store, &p, &|_, _| {}).unwrap();
        assert_eq!(model(), b"MODELO 3.0");

        // 3. Sin lista y con la CDN caída: GitHub.
        std::fs::remove_file(www.join("records")).unwrap();
        std::fs::remove_file(cdn.join(format!("{}.zst", p.mozilla[1].uuid))).unwrap();
        download_with(&urls, &store, &p, &|_, _| {}).unwrap();
        assert_eq!(model(), b"MODELO 2");

        // 4. Todo falla: el error nombra cada fuente y no queda nada a medias.
        std::fs::write(gh.join(p.github[2].archivo), gz(b"OTRO")).unwrap();
        let err = download_with(&urls, &store, &p, &|_, _| {}).unwrap_err();
        assert!(err.contains("lista de modelos: 127.0.0.1"), "{err}");
        assert!(err.contains("respondió 404"), "{err}");
        assert!(err.contains("GitHub: vocab.xxen.spm: tamaño inesperado"), "{err}");
        assert!(!pair_dir(&store, "xxen").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
