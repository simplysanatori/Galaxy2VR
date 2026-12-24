//! `dlltool` as rustc calls it, to name the functions a program takes from a DLL of Windows.
//! Rust's download for Windows has GNU's, but not the assembler that one runs. This writes the
//! same import library by itself: GNU's linker makes programs that crash from the short form
//! rustc writes for its other Windows targets, so it has to be an object file per function.

use ar_archive_writer::{ArchiveKind, DEFAULT_OBJECT_READER, NewArchiveMember, write_archive_to_stream};

struct Export {
    name: String,
    /// Asked for by its number, not its name.
    ordinal: Option<u16>,
}

/// The exports of a `.def` file: `name`, or `name @ordinal NONAME`.
fn exports(def: &str) -> Vec<Export> {
    def.lines()
        .skip_while(|line| line.trim() != "EXPORTS")
        .skip(1)
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?.to_string();
            let words: Vec<&str> = words.collect();
            let ordinal = words.iter().find_map(|word| word.strip_prefix('@')?.parse().ok()).filter(|_| words.contains(&"NONAME"));
            Some(Export { name, ordinal })
        })
        .collect()
}

/// Relocations of x86-64 COFF: an address from the program's start, and one from the next instruction.
const ADDR32NB: u16 = 3;
const REL32: u16 = 4;
const CODE: u32 = 0x6030_0020; // code, 4 byte alignment, execute, read
const DATA2: u32 = 0xc020_0040; // data, 2 bytes, read, write
const DATA4: u32 = 0xc030_0040;
const DATA8: u32 = 0xc040_0040;

struct Section {
    name: &'static str,
    flags: u32,
    data: Vec<u8>,
    /// (where, which symbol, what kind)
    relocations: Vec<(u32, usize, u16)>,
}

fn section(name: &'static str, flags: u32, data: Vec<u8>, relocations: &[(u32, usize, u16)]) -> Section {
    Section { name, flags, data, relocations: relocations.to_vec() }
}

/// An object file. A symbol is (name, section from 1 or 0 for another file's, seen by other files);
/// each is at its section's start.
fn object(sections: &[Section], symbols: &[(String, i16, bool)]) -> Vec<u8> {
    let mut at = 20 + 40 * sections.len();
    let mut headers = Vec::new();
    let mut body = Vec::new();
    for s in sections {
        let (data, relocations) = (at, at + s.data.len());
        at = relocations + 10 * s.relocations.len();
        let mut name = [0u8; 8];
        name[..s.name.len()].copy_from_slice(s.name.as_bytes());
        headers.extend(name);
        headers.extend([0; 8]);
        headers.extend((s.data.len() as u32).to_le_bytes());
        headers.extend((if s.data.is_empty() { 0 } else { data as u32 }).to_le_bytes());
        headers.extend((if s.relocations.is_empty() { 0 } else { relocations as u32 }).to_le_bytes());
        headers.extend([0; 4]);
        headers.extend((s.relocations.len() as u16).to_le_bytes());
        headers.extend([0; 2]);
        headers.extend(s.flags.to_le_bytes());
        body.extend(&s.data);
        for &(offset, symbol, kind) in &s.relocations {
            body.extend(offset.to_le_bytes());
            body.extend((symbol as u32).to_le_bytes());
            body.extend(kind.to_le_bytes());
        }
    }
    let mut out = Vec::new();
    out.extend(0x8664u16.to_le_bytes());
    out.extend((sections.len() as u16).to_le_bytes());
    out.extend([0; 4]);
    out.extend((at as u32).to_le_bytes());
    out.extend((symbols.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(headers);
    out.extend(body);
    // Every name goes in the string table, whatever its length.
    let mut names = Vec::new();
    for (name, section, seen) in symbols {
        out.extend([0; 4]);
        out.extend((names.len() as u32 + 4).to_le_bytes());
        out.extend([0; 4]);
        out.extend(section.to_le_bytes());
        out.extend([0, 0, if *seen { 2 } else { 3 }, 0]);
        names.extend(name.as_bytes());
        names.push(0);
    }
    out.extend((names.len() as u32 + 4).to_le_bytes());
    out.extend(names);
    out
}

/// The members, by name. The linker puts the pieces of the tables in the order of those names, so
/// the first and the last one have to sort around the functions, and `id` be this library's alone.
fn members(id: &str, dll: &str, exports: &[Export]) -> Vec<(String, Vec<u8>)> {
    let (head, dll_name) = (format!("_head_{id}"), format!("__{id}_iname"));
    let mut list = Vec::new();
    // The DLL's place in the table of DLLs: its two lists of functions, and its name.
    list.push((
        format!("{id}_h.o"),
        object(
            &[
                section(".idata$2", DATA4, vec![0; 20], &[(0, 1, ADDR32NB), (12, 3, ADDR32NB), (16, 2, ADDR32NB)]),
                section(".idata$4", DATA8, vec![], &[]),
                section(".idata$5", DATA8, vec![], &[]),
            ],
            &[(head.clone(), 1, true), ("names".into(), 2, false), ("addresses".into(), 3, false), (dll_name.clone(), 0, true)],
        ),
    ));
    for (n, export) in exports.iter().enumerate() {
        let mut name = vec![0, 0];
        name.extend(export.name.as_bytes());
        name.extend(if name.len() % 2 == 0 { &[0, 0][..] } else { &[0][..] });
        let (entry, by_name) = match export.ordinal {
            Some(ordinal) => ((1 << 63 | ordinal as u64).to_le_bytes().to_vec(), vec![]),
            None => (vec![0; 8], vec![(0, 2, ADDR32NB)]),
        };
        list.push((
            format!("{id}_s{n:05}.o"),
            object(
                &[
                    // jmp [__imp_name]
                    section(".text", CODE, vec![0xff, 0x25, 0, 0, 0, 0, 0x90, 0x90], &[(2, 1, REL32)]),
                    section(".idata$7", DATA4, vec![0; 4], &[(0, 3, ADDR32NB)]),
                    section(".idata$5", DATA8, entry.clone(), &by_name),
                    section(".idata$4", DATA8, entry, &by_name),
                    section(".idata$6", DATA2, name, &[]),
                ],
                &[(export.name.clone(), 1, true), (format!("__imp_{}", export.name), 3, true), ("name".into(), 5, false), (head.clone(), 0, true)],
            ),
        ));
    }
    let mut name = dll.as_bytes().to_vec();
    name.resize(name.len() / 4 * 4 + 4, 0);
    list.push((
        format!("{id}_t.o"),
        object(
            &[section(".idata$4", DATA8, vec![0; 8], &[]), section(".idata$5", DATA8, vec![0; 8], &[]), section(".idata$7", DATA4, name, &[])],
            &[(dll_name, 3, true)],
        ),
    ));
    list
}

fn library(dll: &str, def: &str) -> std::io::Result<Vec<u8>> {
    // FNV-1a, over everything the library is made of.
    let hash = def.bytes().chain(dll.bytes()).fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3));
    let members: Vec<_> = members(&format!("i{hash:016x}"), dll, &exports(def))
        .into_iter()
        .map(|(name, data)| NewArchiveMember::new(data, &DEFAULT_OBJECT_READER, name))
        .collect();
    let mut out = std::io::Cursor::new(Vec::new());
    write_archive_to_stream(&mut out, &members, ArchiveKind::Gnu, false, None)?;
    Ok(out.into_inner())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).ok_or(format!("dlltool: no {flag}"));
    let (def, dll, out) = (after("-d")?, after("-D")?, after("-l")?);
    let text = std::fs::read_to_string(def).map_err(|e| format!("dlltool: {def}: {e}"))?;
    let library = library(dll, &text).map_err(|e| format!("dlltool: {dll}: {e}"))?;
    std::fs::write(out, library).map_err(|e| format!("dlltool: {out}: {e}"))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[test]
fn a_def_file_as_rustc_writes_it() {
    let list = exports("LIBRARY kernel32.dll\nEXPORTS\n    CreateFileW\n    oddname @12 NONAME\n");
    assert_eq!((list[0].name.as_str(), list[0].ordinal), ("CreateFileW", None));
    assert_eq!((list[1].name.as_str(), list[1].ordinal), ("oddname", Some(12)));
}
