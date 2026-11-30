//! Line-based access to the game's config files, preserving their encoding and CRLF endings.

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Latin1,
}

#[derive(Clone, Debug)]
pub struct TextFile {
    pub lines: Vec<String>,
    encoding: Encoding,
}

impl TextFile {
    pub fn parse(bytes: &[u8]) -> Self {
        let (text, encoding) = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            (String::from_utf16_lossy(&units), Encoding::Utf16Le)
        } else if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            (
                String::from_utf8_lossy(rest).into_owned(),
                Encoding::Utf8Bom,
            )
        } else {
            match std::str::from_utf8(bytes) {
                Ok(s) => (s.to_owned(), Encoding::Utf8),
                // Bytes map one-to-one onto the first 256 code points, so this round-trips.
                Err(_) => (bytes.iter().map(|&b| b as char).collect(), Encoding::Latin1),
            }
        };
        Self {
            lines: text.lines().map(str::to_owned).collect(),
            encoding,
        }
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        Ok(Self::parse(&fs::read(path)?))
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        match self.encoding {
            Encoding::Utf8 => text.into_bytes(),
            Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
            Encoding::Utf16Le => [0xFF, 0xFE]
                .into_iter()
                .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
                .collect(),
            Encoding::Latin1 => text
                .chars()
                .map(|c| u8::try_from(c).unwrap_or(b'?'))
                .collect(),
        }
    }

    /// Writes the file, lifting a read-only flag if necessary. The file is left writable.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        set_read_only(path, false)?;
        fs::write(path, self.to_bytes())
    }

    /// Value of the first `key=` line inside `[section]`.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let mut inside = false;
        for line in &self.lines {
            let trimmed = line.trim();
            if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                inside = name == section;
            } else if inside
                && let Some((k, v)) = trimmed.split_once('=')
                && k.trim() == key
            {
                return Some(v.trim());
            }
        }
        None
    }

    /// Replaces every `key=` line in the whole file, as the original launcher's merge step did.
    /// Keys that are absent are not added.
    pub fn set_all(&mut self, key: &str, value: &str) {
        for line in &mut self.lines {
            if line.split_once('=').is_some_and(|(k, _)| k == key) {
                *line = format!("{key}={value}");
            }
        }
    }
}

/// Mirrors the Windows read-only attribute (which Wine derives from the write permission bits).
/// Missing files are ignored.
pub fn set_read_only(path: &Path, read_only: bool) -> io::Result<()> {
    let Ok(meta) = fs::metadata(path) else {
        return Ok(());
    };
    let mode = meta.permissions().mode();
    let new = if read_only {
        mode & !0o222
    } else {
        mode | 0o200
    };
    if new != mode {
        fs::set_permissions(path, fs::Permissions::from_mode(new))?;
    }
    Ok(())
}
