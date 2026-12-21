use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{ensure, Context, Result};

struct Field {
    start: usize,
    len: usize,
    numeric: bool,
}

pub struct Table {
    bytes: Vec<u8>,
    start: usize,
    width: usize,
    fields: BTreeMap<String, Field>,
    people: BTreeMap<u32, usize>,
}

impl Table {
    pub fn read(path: &Path) -> Result<Self> {
        Self::parse(fs::read(path)?).with_context(|| format!("XPORT v5 {}", path.display()))
    }

    fn parse(bytes: Vec<u8>) -> Result<Self> {
        ensure!(
            bytes.starts_with(b"HEADER RECORD*******LIBRARY HEADER RECORD"),
            "invalid library header"
        );
        ensure!(
            bytes.get(560..640).is_some_and(
                |header| header.starts_with(b"HEADER RECORD*******NAMESTR HEADER RECORD")
            ),
            "missing NAMESTR header"
        );
        let count = std::str::from_utf8(&bytes[614..618])?.parse::<usize>()?;
        let field_width = std::str::from_utf8(&bytes[310..318])?
            .trim()
            .parse::<usize>()?;
        ensure!(
            (136..=140).contains(&field_width) && count > 0,
            "invalid NAMESTR dimensions"
        );
        let end = 640 + count * field_width;
        let descriptors = bytes.get(640..end).context("truncated NAMESTR")?;
        let obs = end.div_ceil(80) * 80;
        ensure!(
            bytes.get(obs..obs + 80).is_some_and(
                |header| header.starts_with(b"HEADER RECORD*******OBS     HEADER RECORD")
            ),
            "missing OBS header"
        );
        let start = obs + 80;
        let mut fields = BTreeMap::new();
        let mut width = 0;
        for field in descriptors.chunks_exact(field_width) {
            let ty = u16::from_be_bytes([field[0], field[1]]);
            let len = usize::from(u16::from_be_bytes([field[4], field[5]]));
            let start = u32::from_be_bytes(field[84..88].try_into()?) as usize;
            ensure!(
                len > 0 && (ty == 2 || (ty == 1 && (2..=8).contains(&len))),
                "invalid field type or length"
            );
            let name = std::str::from_utf8(&field[8..16])?
                .trim()
                .to_ascii_uppercase();
            width = width.max(start.checked_add(len).context("field length overflow")?);
            ensure!(
                fields
                    .insert(
                        name,
                        Field {
                            start,
                            len,
                            numeric: ty == 1
                        }
                    )
                    .is_none(),
                "duplicate variable"
            );
        }
        ensure!(
            fields.get("SEQN").is_some_and(|field| field.numeric),
            "missing numeric SEQN"
        );
        let mut table = Self {
            bytes,
            start,
            width,
            fields,
            people: BTreeMap::new(),
        };
        for row in 0..table.rows() {
            let Some(id) = table.number(row, "SEQN") else {
                ensure!(
                    table.bytes[table.start + row * width..]
                        .iter()
                        .all(|&b| b == b' '),
                    "invalid SEQN at record {}",
                    row + 1
                );
                break;
            };
            ensure!(
                id > 0. && id <= f64::from(u32::MAX) && id.fract() == 0.,
                "invalid SEQN at record {}",
                row + 1
            );
            table.people.entry(id as u32).or_insert(row);
        }
        let remainder = (table.bytes.len() - start) % width;
        ensure!(
            table.bytes[table.bytes.len() - remainder..]
                .iter()
                .all(|&b| b == b' '),
            "truncated observation"
        );
        Ok(table)
    }

    pub fn people(&self) -> impl Iterator<Item = (u32, usize)> + '_ {
        self.people.iter().map(|(&id, &row)| (id, row))
    }

    pub fn person(&self, id: u32) -> Option<usize> {
        self.people.get(&id).copied()
    }

    pub fn has(&self, name: &str) -> bool {
        self.fields.contains_key(name)
    }

    pub fn rows(&self) -> usize {
        (self.bytes.len() - self.start) / self.width
    }

    pub fn number(&self, row: usize, name: &str) -> Option<f64> {
        let field = self.fields.get(name)?;
        field
            .numeric
            .then(|| ibm(self.bytes(row, field)?))
            .flatten()
    }

    pub fn string(&self, row: usize, name: &str) -> Option<&str> {
        let field = self.fields.get(name)?;
        if field.numeric {
            return None;
        }
        let value = std::str::from_utf8(self.bytes(row, field)?).ok()?.trim();
        (!value.is_empty()).then_some(value)
    }

    fn bytes(&self, row: usize, field: &Field) -> Option<&[u8]> {
        let offset = self.start + row * self.width + field.start;
        self.bytes.get(offset..offset + field.len)
    }
}

fn ibm(bytes: &[u8]) -> Option<f64> {
    let (&head, tail) = bytes.split_first()?;
    if tail.iter().all(|&b| b == 0) {
        return match head {
            b'.' | b'A'..=b'Z' | b'_' => None,
            _ => Some(0.),
        };
    }
    if bytes.iter().all(|&b| b == b' ') {
        return None;
    }
    let mut fraction = 0.;
    for &byte in tail.iter().rev() {
        fraction = (fraction + f64::from(byte)) / 256.;
    }
    let exponent = i32::from(head & 127) - 64;
    let sign = if head & 128 == 0 { 1. } else { -1. };
    let value = sign * fraction * 16f64.powi(exponent);
    Some(if value.abs() < 1e-70 { 0. } else { value })
}

/// One hand-made column of an XPORT fixture: numbers with `None` missing, or
/// text with `None` blank.
#[cfg(test)]
pub enum Column<'a> {
    Numbers(&'a [Option<f64>]),
    Texts(&'a [Option<&'a str>]),
}

#[cfg(test)]
impl Column<'_> {
    fn len(&self) -> usize {
        match self {
            Self::Numbers(values) => values.len(),
            Self::Texts(values) => values.len(),
        }
    }

    /// The width of the field in bytes and its XPORT type (1 number, 2 text).
    fn shape(&self) -> (u16, usize) {
        match self {
            Self::Numbers(_) => (1, 8),
            Self::Texts(values) => {
                let longest = values
                    .iter()
                    .flatten()
                    .map(|text| text.len())
                    .max()
                    .unwrap_or(0);
                (2, longest.max(1))
            }
        }
    }

    /// The bytes of one row of this field.
    fn bytes(&self, row: usize, len: usize) -> Vec<u8> {
        match self {
            Self::Numbers(values) => match values.get(row).copied().flatten() {
                Some(value) => ibm_encode(value).to_vec(),
                None => {
                    let mut missing = vec![0u8; len];
                    missing[0] = b'.';
                    missing
                }
            },
            Self::Texts(values) => {
                let mut text = vec![b' '; len];
                if let Some(value) = values.get(row).copied().flatten() {
                    let value = value.as_bytes();
                    let take = value.len().min(len);
                    text[..take].copy_from_slice(&value[..take]);
                }
                text
            }
        }
    }
}

/// The XPORT bytes of one number, missing or zero handled by the caller.
#[cfg(test)]
fn ibm_encode(value: f64) -> [u8; 8] {
    let mut out = [0u8; 8];
    if value == 0. {
        return out;
    }
    let mut left = value;
    let mut sign = 0u8;
    if left < 0. {
        sign = 0x80;
        left = -left;
    }
    let mut exponent = 0i32;
    while left >= 1. {
        left /= 16.;
        exponent += 1;
    }
    while left < 1. / 16. {
        left *= 16.;
        exponent -= 1;
    }
    out[0] = sign | (exponent + 64) as u8;
    for slot in out[1..].iter_mut() {
        left *= 256.;
        let digit = left.floor();
        *slot = digit as u8;
        left -= digit;
    }
    out
}

#[cfg(test)]
impl Table {
    /// A table built from hand-made columns, written as XPORT and read back.
    pub fn fixture(columns: &[(&str, Column<'_>)]) -> Self {
        const WIDTH: usize = 140;
        let count = columns.len();
        let mut bytes = vec![b' '; 640];
        put(&mut bytes, 0, b"HEADER RECORD*******LIBRARY HEADER RECORD");
        put(&mut bytes, 310, format!("{WIDTH:>8}").as_bytes());
        put(
            &mut bytes,
            560,
            b"HEADER RECORD*******NAMESTR HEADER RECORD",
        );
        put(&mut bytes, 614, format!("{count:04}").as_bytes());
        let mut start = 0usize;
        for (index, (name, column)) in columns.iter().enumerate() {
            let (ty, len) = column.shape();
            let at = 640 + index * WIDTH;
            bytes.resize(at + WIDTH, b' ');
            put(&mut bytes, at, &ty.to_be_bytes());
            put(&mut bytes, at + 4, &(len as u16).to_be_bytes());
            put(&mut bytes, at + 8, name.as_bytes());
            put(&mut bytes, at + 84, &(start as u32).to_be_bytes());
            start += len;
        }
        let record = start;
        let observations = 640 + count * WIDTH;
        let head = observations.div_ceil(80) * 80;
        bytes.resize(head + 80, b' ');
        put(
            &mut bytes,
            head,
            b"HEADER RECORD*******OBS     HEADER RECORD",
        );
        let rows = columns.first().map_or(0, |(_, column)| column.len());
        for row in 0..rows {
            let row_start = bytes.len();
            bytes.resize(row_start + record, b' ');
            let mut at = 0;
            for (_, column) in columns {
                let (_, len) = column.shape();
                let data = column.bytes(row, len);
                put(&mut bytes, row_start + at, &data);
                at += len;
            }
        }
        Self::parse(bytes).expect("fixture is valid XPORT")
    }
}

/// Write bytes into a window of a buffer, growing nothing.
#[cfg(test)]
fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    let take = value.len().min(bytes.len() - at);
    bytes[at..at + take].copy_from_slice(&value[..take]);
}

#[cfg(test)]
mod tests {
    use super::ibm;

    #[test]
    fn ibm_values_and_missing_codes() {
        assert_eq!(ibm(&[0x41, 0x10, 0, 0]), Some(1.));
        assert_eq!(ibm(&[0xc2, 0x64, 0, 0]), Some(-100.));
        assert_eq!(ibm(&[0x00, 0x10, 0, 0]), Some(0.));
        assert_eq!(ibm(&[b'.', 0, 0, 0]), None);
        assert_eq!(ibm(&[b'Z', 0, 0, 0]), None);
    }
}
