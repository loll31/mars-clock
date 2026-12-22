//! Intègre l'icône dans l'exécutable Windows.
//!
//! Aucun compilateur de ressources (rc.exe, windres) n'est requis : le fichier
//! .res est écrit ici directement, puis passé à l'éditeur de liens (rust-lld
//! comme link.exe acceptent les fichiers .res en entrée).

#[path = "src/icon.rs"]
#[allow(dead_code)]
mod icon;

use std::{env, fs, path::PathBuf};

/// Tailles proposées à l'Explorateur, qui choisit selon l'affichage.
const SIZES: [u32; 7] = [16, 20, 24, 32, 48, 64, 256];

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("mars-clock.res");
    fs::write(&out, resource_file()).expect("écriture de mars-clock.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// Fichier .res : une entrée vide d'en-tête, une ressource RT_ICON par taille,
/// puis le groupe RT_GROUP_ICON n° 1 qui les référence.
fn resource_file() -> Vec<u8> {
    let mut res = Vec::new();
    push_resource(&mut res, 0, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    for (i, &n) in SIZES.iter().enumerate() {
        let id = i as u16 + 1;
        let dib = dib(n);
        push_resource(&mut res, RT_ICON, id, 0x1010, 0x0409, &dib);
        let side = if n >= 256 { 0 } else { n as u8 };
        group.extend_from_slice(&[side, side, 0, 0]);
        group.extend_from_slice(&1u16.to_le_bytes()); // plans
        group.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
        group.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    push_resource(&mut res, RT_GROUP_ICON, 1, 0x1030, 0x0409, &group);
    res
}

/// En-tête de ressource (types et noms ordinaux : 32 octets), données, et
/// remplissage à 4 octets.
fn push_resource(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, lang: u16, data: &[u8]) {
    res.extend_from_slice(&(data.len() as u32).to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    for v in [0xFFFF, kind, 0xFFFF, name] {
        res.extend_from_slice(&v.to_le_bytes());
    }
    res.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&lang.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes()); // Version
    res.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    res.extend_from_slice(data);
    while res.len() % 4 != 0 {
        res.push(0);
    }
}

/// Image d'icône au format DIB : BITMAPINFOHEADER (hauteur doublée pour le
/// masque), pixels BGRA de bas en haut, puis masque ET monochrome.
fn dib(n: u32) -> Vec<u8> {
    let rgba = icon::mars_rgba(n);
    let mask_row = ((n + 31) / 32 * 4) as usize;
    let mut d = Vec::new();
    d.extend_from_slice(&40u32.to_le_bytes());
    d.extend_from_slice(&(n as i32).to_le_bytes());
    d.extend_from_slice(&(2 * n as i32).to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&32u16.to_le_bytes());
    d.extend_from_slice(&[0u8; 24]); // compression, taille, résolutions, couleurs
    for y in (0..n).rev() {
        for x in 0..n {
            let p = ((y * n + x) * 4) as usize;
            d.extend_from_slice(&[rgba[p + 2], rgba[p + 1], rgba[p], rgba[p + 3]]);
        }
    }
    for y in (0..n).rev() {
        let mut row = vec![0u8; mask_row];
        for x in 0..n {
            if rgba[((y * n + x) * 4 + 3) as usize] == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        d.extend_from_slice(&row);
    }
    d
}
