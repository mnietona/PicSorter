//! Générateurs de médias synthétiques (tests unitaires et validation bout-en-bout).
//! Aucun lien avec le tri réel : uniquement des octets construits à la main.

/// Secondes entre 1904-01-01 (époque QuickTime/MP4) et 1970-01-01.
const MP4_EPOCH_OFFSET: u64 = 2_082_844_800;

pub fn unix_to_mp4(unix: u64) -> u64 {
    unix + MP4_EPOCH_OFFSET
}

/// Octets pseudo-aléatoires déterministes (pour des contenus distincts).
fn filler(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x & 0xFF) as u8
        })
        .collect()
}

/// JPEG minimal avec bloc EXIF (DateTimeOriginal + DateTimeDigitized) optionnel,
/// complété jusqu'à `min_size` octets par des segments commentaire.
pub fn jpeg_with_exif(datetime: Option<&str>, min_size: usize, seed: u64) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    if let Some(dt) = datetime {
        let mut val = dt.as_bytes().to_vec();
        val.resize(19, b' ');
        val.push(0); // 20 octets ASCII
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II*\0");
        tiff.extend_from_slice(&8u32.to_le_bytes());
        // IFD0 : 1 entrée (pointeur ExifIFD)
        tiff.extend_from_slice(&1u16.to_le_bytes());
        let exif_ifd_off: u32 = 8 + 2 + 12 + 4;
        tiff.extend_from_slice(&0x8769u16.to_le_bytes());
        tiff.extend_from_slice(&4u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&exif_ifd_off.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());
        // ExifIFD : 2 entrées
        let data_off: u32 = exif_ifd_off + 2 + 2 * 12 + 4;
        tiff.extend_from_slice(&2u16.to_le_bytes());
        for (i, tag) in [0x9003u16, 0x9004u16].iter().enumerate() {
            tiff.extend_from_slice(&tag.to_le_bytes());
            tiff.extend_from_slice(&2u16.to_le_bytes());
            tiff.extend_from_slice(&20u32.to_le_bytes());
            tiff.extend_from_slice(&(data_off + 20 * i as u32).to_le_bytes());
        }
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff.extend_from_slice(&val);
        tiff.extend_from_slice(&val);
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&app1);
    }
    let mut chunk_seed = seed;
    while out.len() + 2 < min_size {
        let n = (min_size - out.len() - 2).saturating_sub(4).clamp(1, 60_000);
        out.extend_from_slice(&[0xFF, 0xFE]);
        out.extend_from_slice(&((n + 2) as u16).to_be_bytes());
        out.extend_from_slice(&filler(n, chunk_seed));
        chunk_seed += 1;
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn mp4_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut b = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(kind);
    b.extend_from_slice(payload);
    b
}

/// MP4 minimal : `ftyp` + `moov/mvhd` (date de création en secondes depuis 1904) + remplissage.
pub fn mp4(creation_1904: Option<u64>, min_size: usize, seed: u64) -> Vec<u8> {
    let mut out = mp4_box(b"ftyp", b"isom\0\0\x02\0isomiso2mp41");
    let ct = creation_1904.unwrap_or(0) as u32;
    let mut mvhd = vec![0u8; 4]; // version 0 + flags
    mvhd.extend_from_slice(&ct.to_be_bytes());
    mvhd.extend_from_slice(&ct.to_be_bytes());
    mvhd.extend_from_slice(&1000u32.to_be_bytes()); // timescale
    mvhd.extend_from_slice(&5000u32.to_be_bytes()); // durée 5 s
    mvhd.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // rate
    mvhd.extend_from_slice(&0x0100u16.to_be_bytes()); // volume
    mvhd.extend_from_slice(&[0u8; 10]);
    for v in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        mvhd.extend_from_slice(&v.to_be_bytes());
    }
    mvhd.extend_from_slice(&[0u8; 24]);
    mvhd.extend_from_slice(&2u32.to_be_bytes());
    out.extend_from_slice(&mp4_box(b"moov", &mp4_box(b"mvhd", &mvhd)));
    if out.len() + 8 < min_size {
        out.extend_from_slice(&mp4_box(b"free", &filler(min_size - out.len() - 8, seed)));
    }
    out
}

/// PNG minimal sans métadonnée de date.
pub fn png(min_size: usize, seed: u64) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let chunk = |kind: &[u8; 4], data: &[u8]| {
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        c.extend_from_slice(&[0, 0, 0, 0]); // CRC non vérifié
        c
    };
    let ihdr = [0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0];
    out.extend_from_slice(&chunk(b"IHDR", &ihdr));
    if out.len() + 24 < min_size {
        out.extend_from_slice(&chunk(b"zTXt", &filler(min_size - out.len() - 24, seed)));
    }
    out.extend_from_slice(&chunk(b"IEND", &[]));
    out
}
