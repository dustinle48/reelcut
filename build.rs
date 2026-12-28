//! Puts the logo into reelcut.exe, where Explorer looks for it. Microsoft's
//! resource compiler isn't needed: the linker takes its output format, which is
//! simple enough to write here.

use std::path::Path;

const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;

fn main() {
    println!("cargo::rerun-if-changed=assets/reelcut.ico");
    let ico = std::fs::read("assets/reelcut.ico").unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]);

    // The format begins with an empty resource.
    let mut resources = Vec::new();
    add(&mut resources, 0, 0, &[]);
    // In a program, the list of pictures says their number and not their place.
    let mut list = ico[..6].to_vec();
    for number in 1..=count {
        let entry = &ico[6 + 16 * (number as usize - 1)..][..16];
        let value = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
        let (length, start) = (value(8), value(12));
        add(&mut resources, ICON, number, &ico[start..start + length]);
        list.extend(&entry[..12]);
        list.extend(number.to_le_bytes());
    }
    add(&mut resources, ICON_GROUP, 1, &list);

    let file = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("logo.res");
    std::fs::write(&file, resources).unwrap();
    println!("cargo::rustc-link-arg-bins={}", file.display());
}

fn add(resources: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    resources.extend((data.len() as u32).to_le_bytes());
    resources.extend(HEADER.to_le_bytes());
    // 0xFFFF: a number follows, not text.
    for part in [0xFFFF, kind, 0xFFFF, name] {
        resources.extend(part.to_le_bytes());
    }
    // Version, flags, language and so on, which icons don't need.
    resources.extend([0; 16]);
    resources.extend(data);
    resources.resize(resources.len().next_multiple_of(4), 0);
}
