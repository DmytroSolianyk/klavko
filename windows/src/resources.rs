//! Builds a Windows `.res` file (the compiled form of an `.rc` script) holding
//! the app icon and the version info, so `build.rs` can hand it to the MSVC
//! linker without `rc.exe` or an extra crate. Pure Rust: `build.rs` includes
//! this file with `#[path]`, and the library compiles it so `cargo test` checks it.

/// `RT_ICON`: one image of an icon.
pub const RT_ICON: u16 = 3;
/// `RT_GROUP_ICON`: the directory that ties the images into one icon.
pub const RT_GROUP_ICON: u16 = 14;
/// `RT_VERSION`: the version info shown in the file's Properties → Details.
pub const RT_VERSION: u16 = 16;
/// Resource id of the app icon (`LoadIconW(module, 1)`).
pub const ICON_ID: u16 = 1;

const LANG_EN_US: u16 = 0x0409;
const CODEPAGE_UNICODE: u16 = 1200;

/// What the version info says about the program.
pub struct Version<'a> {
    /// `X.Y.Z`, optionally with a `-suffix` (ignored in the numeric fields).
    pub version: &'a str,
    pub description: &'a str,
    pub product: &'a str,
    pub file_name: &'a str,
}

/// One resource: a numeric type and name, and its bytes.
#[derive(Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: u16,
    pub id: u16,
    pub data: Vec<u8>,
}

/// The whole `.res` file: the icon from `ico` (the bytes of an `.ico` file) and
/// the version info.
pub fn res(ico: &[u8], version: &Version) -> Result<Vec<u8>, String> {
    let mut resources = icon(ico)?;
    resources.push(Resource {
        kind: RT_VERSION,
        id: 1,
        data: version_info(version)?,
    });
    let mut out = Vec::new();
    // A .res file starts with an empty entry that marks it as a 32-bit one.
    entry(&mut out, 0, 0, 0, &[]);
    for r in &resources {
        let flags = if r.kind == RT_ICON { 0x1010 } else { 0x1030 };
        entry(&mut out, r.kind, r.id, flags, &r.data);
    }
    Ok(out)
}

/// Splits an `.ico` file into `RT_ICON` images (ids 1, 2, …) and the
/// `RT_GROUP_ICON` directory `ICON_ID` that lists them.
pub fn icon(ico: &[u8]) -> Result<Vec<Resource>, String> {
    let u16_at = |at: usize| -> Result<u16, String> {
        ico.get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .ok_or_else(|| "icon file is truncated".to_string())
    };
    let u32_at = |at: usize| -> Result<u32, String> {
        ico.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| "icon file is truncated".to_string())
    };
    if u16_at(0)? != 0 || u16_at(2)? != 1 {
        return Err("not an .ico file".to_string());
    }
    let count = u16_at(4)?;
    if count == 0 {
        return Err("icon file has no images".to_string());
    }
    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0]);
    group.extend_from_slice(&count.to_le_bytes());
    let mut out = Vec::new();
    for i in 0..count {
        let at = 6 + 16 * usize::from(i);
        let head = ico.get(at..at + 12).ok_or("icon file is truncated")?;
        let size = u32_at(at + 8)? as usize;
        let offset = u32_at(at + 12)? as usize;
        let image = ico
            .get(offset..offset + size)
            .ok_or("icon image is outside the file")?;
        let id = i + 1;
        // GRPICONDIRENTRY = the first 12 bytes of ICONDIRENTRY + a u16 id.
        group.extend_from_slice(head);
        group.extend_from_slice(&id.to_le_bytes());
        out.push(Resource {
            kind: RT_ICON,
            id,
            data: image.to_vec(),
        });
    }
    out.push(Resource {
        kind: RT_GROUP_ICON,
        id: ICON_ID,
        data: group,
    });
    Ok(out)
}

/// `VS_VERSIONINFO` with the fixed numeric part and an en-US string table.
pub fn version_info(v: &Version) -> Result<Vec<u8>, String> {
    let (ms, ls) = numbers(v.version)?;
    let mut fixed = Vec::new();
    for word in [
        0xFEEF_04BD, // signature
        0x0001_0000, // structure version
        ms,          // file version
        ls,
        ms, // product version
        ls,
        0x3F,        // flags mask
        0,           // flags
        0x0004_0004, // VOS_NT_WINDOWS32
        1,           // VFT_APP
        0,           // subtype
        0,           // date
        0,
    ] {
        fixed.extend_from_slice(&u32::to_le_bytes(word));
    }
    let strings = [
        ("FileDescription", v.description),
        ("FileVersion", v.version),
        ("InternalName", v.product),
        ("OriginalFilename", v.file_name),
        ("ProductName", v.product),
        ("ProductVersion", v.version),
    ]
    .iter()
    .map(|(key, value)| {
        let text = utf16(value);
        node(key, 1, &text, text.len() / 2, &[])
    })
    .collect::<Vec<_>>();
    let table_key = format!("{LANG_EN_US:04x}{CODEPAGE_UNICODE:04x}");
    let table = node(&table_key, 1, &[], 0, &strings);
    let string_info = node("StringFileInfo", 1, &[], 0, &[table]);
    let mut translation = LANG_EN_US.to_le_bytes().to_vec();
    translation.extend_from_slice(&CODEPAGE_UNICODE.to_le_bytes());
    let var = node("Translation", 0, &translation, translation.len(), &[]);
    let var_info = node("VarFileInfo", 1, &[], 0, &[var]);
    Ok(node(
        "VS_VERSION_INFO",
        0,
        &fixed,
        fixed.len(),
        &[string_info, var_info],
    ))
}

/// `X.Y.Z[-suffix]` → (`X << 16 | Y`, `Z << 16`).
fn numbers(version: &str) -> Result<(u32, u32), String> {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let parts = core
        .split('.')
        .map(|p| p.parse::<u16>().map(u32::from))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| format!("bad version {version:?}"))?;
    match parts[..] {
        [major, minor, patch] => Ok((major << 16 | minor, patch << 16)),
        _ => Err(format!("bad version {version:?}")),
    }
}

/// One block of version info: `wLength`, `wValueLength`, `wType`, the key,
/// the value and the children, each aligned to 4 bytes. `value_len` counts
/// bytes for binary values and UTF-16 units for text, as Windows expects.
fn node(key: &str, kind: u16, value: &[u8], value_len: usize, children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0; 6];
    out.extend_from_slice(&utf16(key));
    pad(&mut out);
    out.extend_from_slice(value);
    for child in children {
        pad(&mut out);
        out.extend_from_slice(child);
    }
    let len = out.len() as u16;
    out[0..2].copy_from_slice(&len.to_le_bytes());
    out[2..4].copy_from_slice(&(value_len as u16).to_le_bytes());
    out[4..6].copy_from_slice(&kind.to_le_bytes());
    out
}

/// One `.res` entry: header with numeric type and name, then the data.
fn entry(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes()); // header size
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // data version
    out.extend_from_slice(&flags.to_le_bytes());
    let lang = if kind == 0 { 0 } else { LANG_EN_US };
    out.extend_from_slice(&lang.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // version
    out.extend_from_slice(&0u32.to_le_bytes()); // characteristics
    out.extend_from_slice(data);
    pad(out);
}

/// UTF-16LE with the terminating zero.
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn pad(out: &mut Vec<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KLAVKO: Version = Version {
        version: "1.2.3-rc.1",
        description: "Klavko",
        product: "Klavko",
        file_name: "klavko.exe",
    };

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    /// An .ico with two fake images of 3 and 5 bytes.
    fn tiny_ico() -> Vec<u8> {
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        let first = 6 + 32;
        for (side, size, offset) in [(16u8, 3u32, first), (0, 5, first + 3)] {
            ico.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
            ico.extend_from_slice(&size.to_le_bytes());
            ico.extend_from_slice(&(offset as u32).to_le_bytes());
        }
        ico.extend_from_slice(b"abcPNG!!");
        ico
    }

    /// Reads a .res file back into (type, id, data) triples.
    fn parse(res: &[u8]) -> Vec<Resource> {
        let mut at = 0;
        let mut out = Vec::new();
        while at < res.len() {
            let size = u32_at(res, at) as usize;
            let header = u32_at(res, at + 4) as usize;
            assert_eq!(header, 32);
            assert_eq!(u16_at(res, at + 8), 0xFFFF);
            assert_eq!(u16_at(res, at + 12), 0xFFFF);
            out.push(Resource {
                kind: u16_at(res, at + 10),
                id: u16_at(res, at + 14),
                data: res[at + header..at + header + size].to_vec(),
            });
            at += header + size.div_ceil(4) * 4;
        }
        out
    }

    #[test]
    fn splits_the_icon_into_images_and_a_group() {
        let r = icon(&tiny_ico()).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(
            (r[0].kind, r[0].id, &r[0].data[..]),
            (RT_ICON, 1, &b"abc"[..])
        );
        assert_eq!(
            (r[1].kind, r[1].id, &r[1].data[..]),
            (RT_ICON, 2, &b"PNG!!"[..])
        );
        let group = &r[2];
        assert_eq!((group.kind, group.id), (RT_GROUP_ICON, ICON_ID));
        assert_eq!(group.data.len(), 6 + 2 * 14);
        assert_eq!(u16_at(&group.data, 4), 2);
        assert_eq!(group.data[6], 16);
        assert_eq!(u32_at(&group.data, 6 + 8), 3);
        assert_eq!(u16_at(&group.data, 6 + 12), 1);
        assert_eq!(group.data[20], 0, "256 px is written as 0");
        assert_eq!(u16_at(&group.data, 20 + 12), 2);
    }

    #[test]
    fn rejects_broken_icons() {
        assert!(icon(b"").is_err());
        assert!(icon(&[0, 0, 2, 0, 1, 0]).is_err(), "a cursor, not an icon");
        assert!(icon(&[0, 0, 1, 0, 0, 0]).is_err(), "no images");
        let mut ico = tiny_ico();
        ico.truncate(40);
        assert!(icon(&ico).is_err(), "image cut off");
    }

    #[test]
    fn res_file_has_the_empty_entry_icon_and_version() {
        let res = res(&tiny_ico(), &KLAVKO).unwrap();
        assert_eq!(&res[..8], &[0, 0, 0, 0, 32, 0, 0, 0]);
        let entries = parse(&res);
        let kinds: Vec<_> = entries.iter().map(|r| (r.kind, r.id)).collect();
        assert_eq!(
            kinds,
            [
                (0, 0),
                (RT_ICON, 1),
                (RT_ICON, 2),
                (RT_GROUP_ICON, 1),
                (RT_VERSION, 1)
            ]
        );
        assert_eq!(entries[1].data, b"abc");
        assert_eq!(entries[2].data, b"PNG!!", "odd sizes are padded, not cut");
    }

    #[test]
    fn version_numbers() {
        assert_eq!(numbers("0.1.0"), Ok((0x0000_0001, 0)));
        assert_eq!(numbers("1.2.3-rc.1"), Ok((0x0001_0002, 0x0003_0000)));
        assert!(numbers("1.2").is_err());
        assert!(numbers("1.x.3").is_err());
        assert!(numbers("70000.0.0").is_err());
    }

    #[test]
    fn version_info_layout() {
        let v = version_info(&KLAVKO).unwrap();
        assert_eq!(u16_at(&v, 0) as usize, v.len());
        assert_eq!(u16_at(&v, 2), 52, "VS_FIXEDFILEINFO size");
        assert_eq!(u16_at(&v, 4), 0);
        // Header (6) + "VS_VERSION_INFO\0" (32) + padding (2) = 40.
        assert_eq!(u32_at(&v, 40), 0xFEEF_04BD);
        assert_eq!(u32_at(&v, 48), 0x0001_0002);
        assert_eq!(u32_at(&v, 52), 0x0003_0000);
        let text = String::from_utf16_lossy(
            &v.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect::<Vec<_>>(),
        );
        for s in [
            "StringFileInfo",
            "040904b0",
            "FileDescription",
            "klavko.exe",
            "1.2.3-rc.1",
        ] {
            assert!(text.contains(s), "missing {s}");
        }
        assert!(text.contains("VarFileInfo") && text.contains("Translation"));
        assert!(v.ends_with(&[0x09, 0x04, 0xB0, 0x04]), "en-US, Unicode");
    }

    #[test]
    fn the_real_icon_converts() {
        let ico = include_bytes!("../klavko.ico");
        let r = icon(ico).unwrap();
        let group = r.last().unwrap();
        assert!(r.len() >= 5, "several sizes");
        assert!(
            (0..r.len() - 1).any(|i| group.data[6 + 14 * i] == 0),
            "has a 256 px image"
        );
        assert!(r[..r.len() - 1]
            .iter()
            .any(|i| i.data.starts_with(b"\x89PNG")));
    }
}
