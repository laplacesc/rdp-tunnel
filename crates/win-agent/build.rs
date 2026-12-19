use std::path::{Path, PathBuf};

const ICON: &str = "../../apps/windows/src-tauri/icons/icon.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    // Static MSVC CRT: the agent runs on hosts where vcruntime140.dll can be missing or
    // access-denied (seen on Windows Server 2016), failing with 0xc0000022 before main().
    // Only the final link needs it, so this stays local to the agent binary.
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("-windows-msvc") {
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:msvcrt.lib");
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:vcruntime.lib");
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:ucrt.lib");
        println!("cargo:rustc-link-arg-bins=libcmt.lib");
        println!("cargo:rustc-link-arg-bins=libvcruntime.lib");
        println!("cargo:rustc-link-arg-bins=libucrt.lib");

        // Explorer icon: link.exe / lld-link take a compiled .res directly, so we write one
        // ourselves instead of depending on rc.exe (unavailable under `cargo xwin` on macOS).
        let res = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icon.res");
        std::fs::write(&res, ico_to_res(&std::fs::read(Path::new(ICON)).unwrap())).unwrap();
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

/// Converts an .ico file into a .res holding one RT_ICON per image plus RT_GROUP_ICON #1.
fn ico_to_res(ico: &[u8]) -> Vec<u8> {
    let u16_at = |o: usize| u16::from_le_bytes([ico[o], ico[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes(ico[o..o + 4].try_into().unwrap());
    assert!(u16_at(0) == 0 && u16_at(2) == 1, "not an .ico file");
    let count = u16_at(4);

    let mut res = Vec::new();
    push_entry(&mut res, 0, 0, 0, &[]); // mandatory empty leading entry marking a 32-bit .res
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let dir = 6 + 16 * i as usize;
        let (size, offset) = (u32_at(dir + 8) as usize, u32_at(dir + 12) as usize);
        let id = i + 1;
        push_entry(&mut res, RT_ICON, id, 0x1010, &ico[offset..offset + size]);
        // GRPICONDIRENTRY = ICONDIRENTRY with the u32 file offset replaced by a u16 resource id.
        group.extend_from_slice(&ico[dir..dir + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    push_entry(&mut res, RT_GROUP_ICON, 1, 0x1030, &group);
    res
}

fn push_entry(res: &mut Vec<u8>, ty: u16, name: u16, flags: u16, data: &[u8]) {
    res.extend_from_slice(&(data.len() as u32).to_le_bytes()); // DataSize
    res.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    for ordinal in [ty, name] {
        res.extend_from_slice(&0xFFFFu16.to_le_bytes());
        res.extend_from_slice(&ordinal.to_le_bytes());
    }
    res.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    res.extend_from_slice(&flags.to_le_bytes()); // MemoryFlags
    res.extend_from_slice(&0u16.to_le_bytes()); // LanguageId: neutral
    res.extend_from_slice(&[0; 8]); // Version + Characteristics
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
