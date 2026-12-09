//! Transfert sûr des fichiers : jamais d'écrasement, vérification, nettoyage des copies partielles.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const BUF: usize = 1 << 20;

/// Hash blake3 d'un fichier (lecture en flux).
pub fn hash_file(path: &Path) -> io::Result<blake3::Hash> {
    let mut h = blake3::Hasher::new();
    let mut r = BufReader::with_capacity(BUF, File::open(path)?);
    let mut buf = vec![0u8; BUF];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize())
}

#[derive(Debug)]
pub enum TransferError {
    /// La destination existe déjà (course) : choisir un autre nom.
    Exists,
    Cancelled,
    Io(String),
}

impl From<io::Error> for TransferError {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::AlreadyExists {
            TransferError::Exists
        } else {
            TransferError::Io(e.to_string())
        }
    }
}

/// Copie `src` vers `dst` (création exclusive) en calculant le hash au passage.
/// Supprime la copie partielle en cas d'échec ou d'annulation.
pub fn copy_file(
    src: &Path,
    dst: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<blake3::Hash, TransferError> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| TransferError::Io(e.to_string()))?;
    }
    let src_file = File::open(src)?;
    let src_meta = src_file.metadata()?;
    let out = OpenOptions::new().write(true).create_new(true).open(dst)?;
    let result = (|| -> Result<blake3::Hash, TransferError> {
        let mut r = BufReader::with_capacity(BUF, src_file);
        let mut w = BufWriter::with_capacity(BUF, &out);
        let mut h = blake3::Hasher::new();
        let mut buf = vec![0u8; BUF];
        let mut written = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(TransferError::Cancelled);
            }
            let n = r.read(&mut buf).map_err(|e| TransferError::Io(format!("lecture : {e}")))?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            w.write_all(&buf[..n]).map_err(|e| TransferError::Io(format!("écriture : {e}")))?;
            written += n as u64;
            on_bytes(n as u64);
        }
        w.flush().map_err(|e| TransferError::Io(format!("écriture : {e}")))?;
        drop(w);
        if written != src_meta.len() {
            return Err(TransferError::Io(format!(
                "taille copiée incohérente ({written} / {} octets)",
                src_meta.len()
            )));
        }
        out.sync_all().map_err(|e| TransferError::Io(format!("synchronisation : {e}")))?;
        // Conserve la date de modification d'origine (confort ; jamais utilisée pour classer).
        if let Ok(m) = src_meta.modified() {
            let _ = out.set_modified(m);
        }
        Ok(h.finalize())
    })();
    if result.is_err() {
        let _ = fs::remove_file(dst);
    }
    result
}

/// Déplace : lien dur + suppression (même volume, atomique et sans écrasement),
/// sinon copie vérifiée puis suppression de la source.
pub fn move_file(
    src: &Path,
    dst: &Path,
    expected: Option<&blake3::Hash>,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<(Option<blake3::Hash>, Option<String>), TransferError> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| TransferError::Io(e.to_string()))?;
    }
    match fs::hard_link(src, dst) {
        Ok(()) => {
            if let Err(e) = fs::remove_file(src) {
                // Impossible de retirer la source : on annule le lien pour ne rien dupliquer.
                let _ = fs::remove_file(dst);
                return Err(TransferError::Io(format!("suppression de la source impossible : {e}")));
            }
            on_bytes(fs::metadata(dst).map(|m| m.len()).unwrap_or(0));
            return Ok((expected.copied(), None));
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(TransferError::Exists),
        Err(_) => {}
    }
    let h = copy_file(src, dst, cancel, on_bytes)?;
    if let Some(exp) = expected {
        if exp != &h {
            let _ = fs::remove_file(dst);
            return Err(TransferError::Io("hash différent après copie : source conservée".into()));
        }
    }
    // La copie est vérifiée : si la source ne peut être supprimée (support en lecture seule),
    // on conserve les deux exemplaires et on le signale.
    let warn = fs::remove_file(src).err().map(|e| format!("copié, mais source non supprimée : {e}"));
    Ok((Some(h), warn))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_never_overwrites_and_hashes() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("sub/b.bin");
        fs::write(&a, b"bonjour").unwrap();
        let c = AtomicBool::new(false);
        let h = copy_file(&a, &b, &c, &mut |_| {}).unwrap();
        assert_eq!(h, blake3::hash(b"bonjour"));
        assert_eq!(fs::read(&b).unwrap(), b"bonjour");
        fs::write(&a, b"autre").unwrap();
        assert!(matches!(copy_file(&a, &b, &c, &mut |_| {}), Err(TransferError::Exists)));
        assert_eq!(fs::read(&b).unwrap(), b"bonjour", "pas d'écrasement");
    }

    #[test]
    fn move_removes_source_only_after_success() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("x/b.bin");
        fs::write(&a, b"data").unwrap();
        let c = AtomicBool::new(false);
        move_file(&a, &b, None, &c, &mut |_| {}).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read(&b).unwrap(), b"data");
    }

    #[test]
    fn cancelled_copy_leaves_no_partial_file() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("b.bin");
        fs::write(&a, vec![1u8; 10]).unwrap();
        let c = AtomicBool::new(true);
        assert!(matches!(copy_file(&a, &b, &c, &mut |_| {}), Err(TransferError::Cancelled)));
        assert!(!b.exists());
    }
}
