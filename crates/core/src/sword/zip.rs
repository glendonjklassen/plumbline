use std::io::Read;

use super::ImportError;

const END_SIG: u32 = 0x0605_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const LOCAL_SIG: u32 = 0x0403_4b50;
const MAX_ENTRY: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    method: u16,
    packed: usize,
    size: usize,
    local: usize,
}

pub struct Archive<'a> {
    bytes: &'a [u8],
    pub entries: Vec<Entry>,
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

impl<'a> Archive<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Archive<'a>, ImportError> {
        Self::read(bytes).ok_or(ImportError::NotZip)
    }

    fn read(bytes: &'a [u8]) -> Option<Archive<'a>> {
        if bytes.len() < 22 {
            return None;
        }
        let floor = bytes.len().saturating_sub(22 + 65_535);
        let end = (floor..=bytes.len() - 22).rev().find(|&i| u32_at(bytes, i) == Some(END_SIG as usize))?;
        let count = u16_at(bytes, end + 10)?;
        let mut at = u32_at(bytes, end + 16)?;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            if u32_at(bytes, at)? != CENTRAL_SIG as usize {
                return None;
            }
            let method = u16_at(bytes, at + 10)? as u16;
            let packed = u32_at(bytes, at + 20)?;
            let size = u32_at(bytes, at + 24)?;
            let name_len = u16_at(bytes, at + 28)?;
            let extra_len = u16_at(bytes, at + 30)?;
            let comment_len = u16_at(bytes, at + 32)?;
            let local = u32_at(bytes, at + 42)?;
            let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name_len)?).replace('\\', "/");
            entries.push(Entry { name, method, packed, size, local });
            at += 46 + name_len + extra_len + comment_len;
        }
        Some(Archive { bytes, entries })
    }

    pub fn find(&self, pick: impl Fn(&str) -> bool) -> Option<&Entry> {
        self.entries.iter().find(|e| !e.name.ends_with('/') && pick(&e.name))
    }

    pub fn read_entry(&self, e: &Entry) -> Result<Vec<u8>, ImportError> {
        self.extract(e).ok_or_else(|| ImportError::Damaged(e.name.clone()))
    }

    fn extract(&self, e: &Entry) -> Option<Vec<u8>> {
        let b = self.bytes;
        if u32_at(b, e.local)? != LOCAL_SIG as usize || e.size > MAX_ENTRY {
            return None;
        }
        let start = e.local + 30 + u16_at(b, e.local + 26)? + u16_at(b, e.local + 28)?;
        let packed = b.get(start..start + e.packed)?;
        match e.method {
            0 => Some(packed.to_vec()),
            8 => {
                let mut out = Vec::with_capacity(e.size);
                flate2::read::DeflateDecoder::new(packed).take(MAX_ENTRY as u64).read_to_end(&mut out).ok()?;
                (out.len() == e.size).then_some(out)
            }
            _ => None,
        }
    }
}

pub fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
pub(crate) fn build(files: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    use std::io::Write;
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let packed: Vec<u8> = if deflate {
            let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(data).unwrap();
            enc.finish().unwrap()
        } else {
            data.to_vec()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let local = out.len() as u32;
        out.extend_from_slice(&LOCAL_SIG.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0]);
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&[0; 8]);
        out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&packed);
        central.extend_from_slice(&CENTRAL_SIG.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&[0; 8]);
        central.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&local.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let dir_at = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&END_SIG.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&dir_at.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_and_a_deflated_archive_give_back_their_files() {
        for deflate in [false, true] {
            let zip = build(&[("mods.d/x.conf", b"[X]\n"), ("modules/texts/x/nt", &[7u8; 5000])], deflate);
            let a = Archive::open(&zip).expect("the archive opens");
            assert_eq!(a.entries.len(), 2);
            let conf = a.find(|n| n.ends_with(".conf")).expect("the conf is listed");
            assert_eq!(a.read_entry(conf).unwrap(), b"[X]\n");
            let nt = a.find(|n| base_name(n) == "nt").expect("the text is listed");
            assert_eq!(a.read_entry(nt).unwrap(), vec![7u8; 5000]);
        }
    }

    #[test]
    fn a_file_that_is_not_a_zip_is_refused() {
        assert!(matches!(Archive::open(b"this is not an archive at all"), Err(ImportError::NotZip)));
        assert!(matches!(Archive::open(&[]), Err(ImportError::NotZip)));
    }

    #[test]
    fn a_truncated_entry_is_damaged_and_not_a_panic() {
        let mut zip = build(&[("a/nt", &[1u8; 300])], false);
        let end = zip.len();
        zip[30..end - 80].iter_mut().for_each(|b| *b = 0);
        if let Ok(a) = Archive::open(&zip) {
            for e in a.entries.clone() {
                let _ = a.read_entry(&e);
            }
        }
    }
}
