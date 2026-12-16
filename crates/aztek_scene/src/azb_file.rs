//! Aztek's own binary scene file, `.azb` (docs/SCENE_FORMAT.md): the same statements as `.aza`, held compactly.
//!
//! The `.aza` text is cut into words, numbers, statement ends and the space between them. Each word is written once
//! and named by its number after that; whole numbers and decimals are held as numbers where they give back the exact
//! text they came from, and the whole is compressed. Reading gives back the `.aza` text byte for byte, which the
//! scene reader then reads as it reads an `.aza` file, so the two forms cannot hold different scenes.
//!
//! The layout, little-endian:
//!
//! | bytes | what |
//! |---|---|
//! | 0..8 | `89 41 5A 42 0D 0A 1A 0A`: a byte that is not text, `AZB`, and the line ends a text transfer would change |
//! | 8..10 | major version (1) |
//! | 10..12 | minor version (0) |
//! | 12..16 | flags: bit 0, the body is deflated |
//! | 16..24 | the length of the text the file holds |
//! | 24..32 | the length of the token stream |
//! | 32..36 | the token stream's CRC-32 |
//! | 36.. | the token stream, deflated when bit 0 says so |
//!
//! The token stream is a run of operations, each one byte followed by what it takes; see [`Op`].

/// The first eight bytes of every `.azb` file.
pub const MAGIC: &[u8; 8] = b"\x89AZB\r\n\x1a\n";
pub const MAJOR: u16 = 1;
pub const MINOR: u16 = 0;
const HEADER: usize = 36;
const DEFLATED: u32 = 1;
/// Deflate gives back at most about 1032 bytes for one; a header asking more of its body is damaged.
const MOST_PER_BYTE: u64 = 1100;

/// What one byte of the token stream says to write.
#[repr(u8)]
#[derive(Clone, Copy)]
enum Op {
    End = 0,
    /// A word not met before: its length as a varint and its bytes. It joins the table.
    NewWord = 1,
    /// A word met before: its number in the table as a varint.
    Word = 2,
    /// A whole number, zigzag varint.
    Int = 3,
    /// A decimal held as a 32-bit float.
    F32 = 4,
    /// A decimal held as a 64-bit float.
    F64 = 5,
    Space = 6,
    Newline = 7,
    Semicolon = 8,
    /// `;` and a new line: the end of most statements.
    StatementEnd = 9,
}

/// True when the bytes start as an `.azb` file does.
pub fn is_azb(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// The file's bytes for this text.
pub fn encode(text: &str) -> Vec<u8> {
    let stream = tokens(text);
    let body = miniz_oxide::deflate::compress_to_vec(&stream, 6);
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&MAJOR.to_le_bytes());
    out.extend_from_slice(&MINOR.to_le_bytes());
    out.extend_from_slice(&DEFLATED.to_le_bytes());
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(&(stream.len() as u64).to_le_bytes());
    out.extend_from_slice(&crate::file_more::crc32(&stream).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// The text the file holds, or why it cannot be read. Nothing here can end the program: every length and number is
/// checked before it is used, and a file asking more memory than is free is refused with both figures.
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if !is_azb(bytes) {
        return Err("not an Aztek binary scene".into());
    }
    if bytes.len() < HEADER {
        return Err("an Aztek binary scene cut off inside its header".into());
    }
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let u64_at = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
    let (major, minor) = (u16_at(8), u16_at(10));
    if major != MAJOR {
        return Err(format!("an Aztek binary scene of version {major}.{minor}, which this Aztek ({MAJOR}.{MINOR}) does not read"));
    }
    let flags = u32_at(12);
    let (text_len, stream_len, crc) = (u64_at(16), u64_at(24), u32_at(32));
    let body = &bytes[HEADER..];
    let deflated = flags & DEFLATED != 0;
    let most = if deflated { (body.len() as u64).saturating_mul(MOST_PER_BYTE) } else { body.len() as u64 };
    if stream_len > most {
        return Err(format!("a damaged Aztek binary scene: it says it holds {stream_len} bytes in {} bytes", body.len()));
    }
    // A statement's tokens are at least one byte each in the stream and at most a word's length in the text; a word
    // of the table can stand for up to its own length many times, so the text is not bounded by the stream. It is
    // bounded by what is free.
    let wanted = text_len.saturating_add(stream_len);
    if let Some(free) = crate::mesh_budget::free_memory() {
        if wanted > free {
            return Err(format!("an Aztek binary scene that needs {} MB to read, with {} MB free", wanted.div_ceil(1 << 20), free / (1 << 20)));
        }
    }
    if text_len > isize::MAX as u64 || stream_len > isize::MAX as u64 {
        return Err("a damaged Aztek binary scene: its lengths are larger than any file".into());
    }
    let stream = if deflated {
        miniz_oxide::inflate::decompress_to_vec_with_limit(body, stream_len as usize).map_err(|e| match e.status {
            miniz_oxide::inflate::TINFLStatus::HasMoreOutput => "a damaged Aztek binary scene: it holds more than it says".to_string(),
            miniz_oxide::inflate::TINFLStatus::FailedCannotMakeProgress => "an Aztek binary scene cut off".to_string(),
            other => format!("a damaged Aztek binary scene ({other:?})"),
        })?
    } else {
        body.to_vec()
    };
    if stream.len() as u64 != stream_len {
        return Err(format!("an Aztek binary scene cut off: {} of its {stream_len} bytes", stream.len()));
    }
    if crate::file_more::crc32(&stream) != crc {
        return Err("a damaged Aztek binary scene: its check sum does not match".into());
    }
    text_of(&stream, text_len as usize)
}

/// The token stream of a text. Lossless whatever the text: every byte goes into a word, a number or a separator.
fn tokens(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 3);
    let mut table: std::collections::HashMap<&str, u64> = std::collections::HashMap::new();
    let b = text.as_bytes();
    let mut at = 0;
    while at < b.len() {
        let c = b[at];
        if c == b';' {
            if b.get(at + 1) == Some(&b'\n') {
                out.push(Op::StatementEnd as u8);
                at += 2;
            } else {
                out.push(Op::Semicolon as u8);
                at += 1;
            }
            continue;
        }
        if c == b' ' {
            out.push(Op::Space as u8);
            at += 1;
            continue;
        }
        if c == b'\n' {
            out.push(Op::Newline as u8);
            at += 1;
            continue;
        }
        let start = at;
        if c.is_ascii_whitespace() {
            while at < b.len() && b[at].is_ascii_whitespace() && b[at] != b' ' && b[at] != b'\n' {
                at += 1;
            }
            // Tabs and carriage returns, mostly the indent of a statement's later lines.
            word(&mut out, &text[start..at], &mut table);
            continue;
        }
        if c == b'"' {
            at += 1;
            while at < b.len() && b[at] != b'"' {
                at += if b[at] == b'\\' { 2 } else { 1 };
            }
            at = (at + 1).min(b.len());
        } else {
            while at < b.len() && !b[at].is_ascii_whitespace() && b[at] != b';' && b[at] != b'"' {
                at += 1;
            }
        }
        // `at` stops on an ASCII byte or the end, so the slice stays on a character's edge.
        let w = &text[start..at];
        if let Some(i) = whole_number(w) {
            out.push(Op::Int as u8);
            varint(&mut out, ((i << 1) ^ (i >> 63)) as u64);
        } else if let Some(f) = w.parse::<f32>().ok().filter(|f| format!("{f}") == w) {
            out.push(Op::F32 as u8);
            out.extend_from_slice(&f.to_le_bytes());
        } else if let Some(f) = w.parse::<f64>().ok().filter(|f| format!("{f}") == w) {
            out.push(Op::F64 as u8);
            out.extend_from_slice(&f.to_le_bytes());
        } else {
            word(&mut out, w, &mut table);
        }
    }
    out.push(Op::End as u8);
    out
}

/// A word: named by its number when the table has it, else written out and, when longer than one byte (shorter
/// is cheaper written again than named), added to the table.
fn word<'a>(out: &mut Vec<u8>, w: &'a str, table: &mut std::collections::HashMap<&'a str, u64>) {
    if let Some(&i) = table.get(w) {
        out.push(Op::Word as u8);
        varint(out, i);
        return;
    }
    out.push(Op::NewWord as u8);
    varint(out, w.len() as u64);
    out.extend_from_slice(w.as_bytes());
    if w.len() > 1 {
        let i = table.len() as u64;
        table.insert(w, i);
    }
}

/// A whole number written the one way Rust writes it back (no `+`, no leading zeros, no `-0`).
fn whole_number(w: &str) -> Option<i64> {
    let digits = w.strip_prefix('-').unwrap_or(w);
    if digits.is_empty() || !digits.bytes().all(|d| d.is_ascii_digit()) || (digits.len() > 1 && digits.starts_with('0')) || w == "-0" {
        return None;
    }
    w.parse::<i64>().ok()
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Reads the token stream back into the text, no longer than the header said.
fn text_of(stream: &[u8], text_len: usize) -> Result<String, String> {
    let cut = || "an Aztek binary scene cut off inside its statements".to_string();
    let mut out: Vec<u8> = Vec::with_capacity(text_len);
    let mut table: Vec<(usize, usize)> = Vec::new();
    let mut at = 0usize;
    let read_varint = |at: &mut usize| -> Result<u64, String> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *stream.get(*at).ok_or_else(cut)?;
            *at += 1;
            v |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("a damaged Aztek binary scene: a number too long".into())
    };
    loop {
        let op = *stream.get(at).ok_or_else(cut)?;
        at += 1;
        match op {
            0 => break,
            1 => {
                let len = read_varint(&mut at)?;
                let len = usize::try_from(len).map_err(|_| cut())?;
                let end = at.checked_add(len).filter(|&e| e <= stream.len()).ok_or_else(cut)?;
                std::str::from_utf8(&stream[at..end]).map_err(|_| "a damaged Aztek binary scene: a word that is not text".to_string())?;
                if len > 1 {
                    table.push((at, end));
                }
                out.extend_from_slice(&stream[at..end]);
                at = end;
            }
            2 => {
                let i = read_varint(&mut at)?;
                let &(s, e) = usize::try_from(i).ok().and_then(|i| table.get(i)).ok_or_else(|| format!("a damaged Aztek binary scene: word {i} of {}", table.len()))?;
                out.extend_from_slice(&stream[s..e]);
            }
            3 => {
                let z = read_varint(&mut at)?;
                let i = ((z >> 1) as i64) ^ -((z & 1) as i64);
                out.extend_from_slice(i.to_string().as_bytes());
            }
            4 => {
                let raw = stream.get(at..at + 4).ok_or_else(cut)?;
                at += 4;
                out.extend_from_slice(format!("{}", f32::from_le_bytes(raw.try_into().unwrap())).as_bytes());
            }
            5 => {
                let raw = stream.get(at..at + 8).ok_or_else(cut)?;
                at += 8;
                out.extend_from_slice(format!("{}", f64::from_le_bytes(raw.try_into().unwrap())).as_bytes());
            }
            6 => out.push(b' '),
            7 => out.push(b'\n'),
            8 => out.push(b';'),
            9 => out.extend_from_slice(b";\n"),
            other => return Err(format!("a damaged Aztek binary scene: operation {other} at byte {}", at - 1)),
        }
        if out.len() > text_len {
            return Err(format!("a damaged Aztek binary scene: it holds more than the {text_len} bytes it says"));
        }
    }
    if out.len() != text_len {
        return Err(format!("a damaged Aztek binary scene: {} bytes of text where it says {text_len}", out.len()));
    }
    String::from_utf8(out).map_err(|_| "a damaged Aztek binary scene: its text is not text".into())
}
