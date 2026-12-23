use std::io::Read;

use super::conf::Conf;
use super::zip::{base_name, Archive};
use super::ImportError;

const MAX_BLOCK: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Blocks,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Driver {
    pub token: &'static str,
    pub shape: Shape,
    pub wide: bool,
}

pub const DRIVERS: [Driver; 4] = [
    Driver { token: "ztext", shape: Shape::Blocks, wide: false },
    Driver { token: "ztext4", shape: Shape::Blocks, wide: true },
    Driver { token: "rawtext", shape: Shape::Flat, wide: false },
    Driver { token: "rawtext4", shape: Shape::Flat, wide: true },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    Zlib,
    Lzss,
}

pub const PACKINGS: [(&str, Packing); 3] = [("zip", Packing::Zlib), ("lzss", Packing::Lzss), ("", Packing::Lzss)];

pub fn driver_of(conf: &Conf) -> Result<Driver, ImportError> {
    let token = conf.token("ModDrv");
    DRIVERS.iter().copied().find(|d| d.token == token).ok_or(ImportError::NotBible)
}

pub fn packing_of(conf: &Conf) -> Result<Packing, ImportError> {
    let token = conf.token("CompressType");
    PACKINGS
        .iter()
        .find(|(t, _)| *t == token)
        .map(|(_, p)| *p)
        .ok_or_else(|| ImportError::Compression(conf.get("CompressType").unwrap_or("").trim().to_string()))
}

fn le32(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}

fn le16(b: &[u8], at: usize) -> usize {
    b.get(at..at + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]]) as usize)
}

pub struct Testament {
    driver: Driver,
    packing: Packing,
    index: Vec<u8>,
    blocks: Vec<u8>,
    body: Vec<u8>,
    open_block: Option<(usize, Vec<u8>)>,
}

impl Testament {
    pub fn open(
        zip: &Archive<'_>,
        side: &str,
        driver: Driver,
        packing: Packing,
    ) -> Result<Option<Testament>, ImportError> {
        let named = |want: &dyn Fn(&str) -> bool| -> Result<Option<Vec<u8>>, ImportError> {
            match zip.find(|n| want(&base_name(n).to_ascii_lowercase())) {
                Some(e) => zip.read_entry(e).map(Some),
                None => Ok(None),
            }
        };
        let ext = |n: &str, tail: &str| {
            n.strip_prefix(side)
                .and_then(|r| r.strip_prefix('.'))
                .is_some_and(|r| r.len() == 3 && r.ends_with(tail) && matches!(r.as_bytes()[0], b'b' | b'c' | b'v'))
        };
        let (index, blocks, body) = match driver.shape {
            Shape::Blocks => (named(&|n| ext(n, "zv"))?, named(&|n| ext(n, "zs"))?, named(&|n| ext(n, "zz"))?),
            Shape::Flat => (named(&|n| n == format!("{side}.vss"))?, Some(Vec::new()), named(&|n| n == side)?),
        };
        match (index, blocks, body) {
            (Some(index), Some(blocks), Some(body)) => {
                Ok(Some(Testament { driver, packing, index, blocks, body, open_block: None }))
            }
            (None, _, None) => Ok(None),
            _ => Err(ImportError::Damaged(side.to_string())),
        }
    }

    fn entry_len(&self) -> usize {
        match (self.driver.shape, self.driver.wide) {
            (Shape::Blocks, false) => 10,
            (Shape::Blocks, true) => 12,
            (Shape::Flat, false) => 6,
            (Shape::Flat, true) => 8,
        }
    }

    pub fn slots(&self) -> usize {
        self.index.len() / self.entry_len()
    }

    pub fn is_blank(&self) -> bool {
        (0..self.slots()).all(|i| self.span(i).2 == 0)
    }

    fn span(&self, slot: usize) -> (usize, usize, usize) {
        let at = slot * self.entry_len();
        if at + self.entry_len() > self.index.len() {
            return (0, 0, 0);
        }
        let b = &self.index;
        match (self.driver.shape, self.driver.wide) {
            (Shape::Blocks, false) => (le32(b, at), le32(b, at + 4), le16(b, at + 8)),
            (Shape::Blocks, true) => (le32(b, at), le32(b, at + 4), le32(b, at + 8)),
            (Shape::Flat, false) => (0, le32(b, at), le16(b, at + 4)),
            (Shape::Flat, true) => (0, le32(b, at), le32(b, at + 4)),
        }
    }

    pub fn verse(&mut self, slot: usize) -> Result<Vec<u8>, ImportError> {
        let (block, start, len) = self.span(slot);
        if len == 0 {
            return Ok(Vec::new());
        }
        let damaged = || ImportError::Damaged(format!("slot {slot}"));
        if self.driver.shape == Shape::Flat {
            return self.body.get(start..start + len).map(<[u8]>::to_vec).ok_or_else(damaged);
        }
        if self.open_block.as_ref().map(|(n, _)| *n) != Some(block) {
            let at = block * 12;
            if at + 12 > self.blocks.len() {
                return Err(damaged());
            }
            let (off, packed, size) = (le32(&self.blocks, at), le32(&self.blocks, at + 4), le32(&self.blocks, at + 8));
            let raw = self.body.get(off..off + packed).ok_or_else(damaged)?;
            let plain = match self.packing {
                Packing::Zlib => {
                    let mut out = Vec::with_capacity(size);
                    flate2::read::ZlibDecoder::new(raw).take(MAX_BLOCK).read_to_end(&mut out).map_err(|_| damaged())?;
                    out
                }
                Packing::Lzss => unlzss(raw),
            };
            self.open_block = Some((block, plain));
        }
        let plain = &self.open_block.as_ref().ok_or_else(damaged)?.1;
        plain.get(start..start + len).map(<[u8]>::to_vec).ok_or_else(damaged)
    }
}

const RING: usize = 4096;
const LOOKAHEAD: usize = 18;
const THRESHOLD: usize = 3;

pub fn unlzss(src: &[u8]) -> Vec<u8> {
    let mut ring = [b' '; RING];
    let mut r = RING - LOOKAHEAD;
    let mut out = Vec::with_capacity(src.len() * 3);
    let mut i = 0;
    while i < src.len() {
        let flags = src[i];
        i += 1;
        for bit in 0..8 {
            if i >= src.len() {
                break;
            }
            if flags & (1 << bit) != 0 {
                let c = src[i];
                i += 1;
                out.push(c);
                ring[r] = c;
                r = (r + 1) & (RING - 1);
            } else {
                if i + 1 >= src.len() {
                    i = src.len();
                    break;
                }
                let (lo, hi) = (src[i] as usize, src[i + 1] as usize);
                i += 2;
                let pos = lo | ((hi & 0xF0) << 4);
                let len = (hi & 0x0F) + THRESHOLD;
                for k in 0..len {
                    let c = ring[(pos + k) & (RING - 1)];
                    out.push(c);
                    ring[r] = c;
                    r = (r + 1) & (RING - 1);
                }
            }
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod fixture {
    use std::io::Write;

    pub fn blocks(verses: &[Vec<u8>], wide: bool, per_block: usize) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let (mut zv, mut zs, mut zz) = (Vec::new(), Vec::new(), Vec::new());
        for (block, chunk) in verses.chunks(per_block.max(1)).enumerate() {
            let mut plain: Vec<u8> = Vec::new();
            for v in chunk {
                zv.extend_from_slice(&(block as u32).to_le_bytes());
                zv.extend_from_slice(&(plain.len() as u32).to_le_bytes());
                if wide {
                    zv.extend_from_slice(&(v.len() as u32).to_le_bytes());
                } else {
                    zv.extend_from_slice(&(v.len() as u16).to_le_bytes());
                }
                plain.extend_from_slice(v);
            }
            let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(&plain).unwrap();
            let packed = enc.finish().unwrap();
            zs.extend_from_slice(&(zz.len() as u32).to_le_bytes());
            zs.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            zs.extend_from_slice(&(plain.len() as u32).to_le_bytes());
            zz.extend_from_slice(&packed);
        }
        (zv, zs, zz)
    }

    pub fn flat(verses: &[Vec<u8>], wide: bool) -> (Vec<u8>, Vec<u8>) {
        let (mut vss, mut body) = (Vec::new(), Vec::new());
        for v in verses {
            vss.extend_from_slice(&(body.len() as u32).to_le_bytes());
            if wide {
                vss.extend_from_slice(&(v.len() as u32).to_le_bytes());
            } else {
                vss.extend_from_slice(&(v.len() as u16).to_le_bytes());
            }
            body.extend_from_slice(v);
        }
        (vss, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sword::zip;

    fn sample() -> Vec<Vec<u8>> {
        (0..40).map(|i| if i % 7 == 0 { Vec::new() } else { format!("verse number {i}").into_bytes() }).collect()
    }

    #[test]
    fn every_block_layout_gives_back_each_verse() {
        for wide in [false, true] {
            let verses = sample();
            let (zv, zs, zz) = fixture::blocks(&verses, wide, 9);
            let archive = zip::build(&[("m/t/nt.bzv", &zv), ("m/t/nt.bzs", &zs), ("m/t/nt.bzz", &zz)], true);
            let a = zip::Archive::open(&archive).unwrap();
            let driver = DRIVERS.iter().copied().find(|d| d.shape == Shape::Blocks && d.wide == wide).unwrap();
            let mut t = Testament::open(&a, "nt", driver, Packing::Zlib).unwrap().expect("the testament is there");
            assert_eq!(t.slots(), verses.len());
            for (i, v) in verses.iter().enumerate() {
                assert_eq!(&t.verse(i).unwrap(), v, "slot {i}, wide {wide}");
            }
            assert!(Testament::open(&a, "ot", driver, Packing::Zlib).unwrap().is_none());
        }
    }

    #[test]
    fn every_flat_layout_gives_back_each_verse() {
        for wide in [false, true] {
            let verses = sample();
            let (vss, body) = fixture::flat(&verses, wide);
            let archive = zip::build(&[("m/t/ot.vss", &vss), ("m/t/ot", &body)], false);
            let a = zip::Archive::open(&archive).unwrap();
            let driver = DRIVERS.iter().copied().find(|d| d.shape == Shape::Flat && d.wide == wide).unwrap();
            let mut t = Testament::open(&a, "ot", driver, Packing::Zlib).unwrap().expect("the testament is there");
            for (i, v) in verses.iter().enumerate() {
                assert_eq!(&t.verse(i).unwrap(), v, "slot {i}, wide {wide}");
            }
        }
    }

    #[test]
    fn a_slot_past_the_index_is_empty_and_a_span_past_the_text_is_damaged() {
        let (vss, body) = fixture::flat(&[b"abcdef".to_vec()], false);
        let archive = zip::build(&[("ot.vss", &vss), ("ot", &body[..3])], false);
        let a = zip::Archive::open(&archive).unwrap();
        let mut t = Testament::open(&a, "ot", DRIVERS[2], Packing::Zlib).unwrap().unwrap();
        assert!(t.verse(99).unwrap().is_empty());
        assert!(matches!(t.verse(0), Err(ImportError::Damaged(_))));
    }

    #[test]
    fn lzss_copies_literals_and_back_references() {
        let packed = [0b0000_1111u8, b'a', b'b', b'c', b'd', 0xEE, 0xF1];
        assert_eq!(unlzss(&packed), b"abcdabcd");
        assert_eq!(unlzss(&[0b0000_0001, b'x']), b"x");
        assert!(unlzss(&[]).is_empty());
    }

    #[test]
    fn the_driver_and_packing_come_from_the_conf() {
        let c = Conf::parse(b"[X]\nModDrv=zText4\nCompressType=ZIP\n");
        assert_eq!(driver_of(&c).unwrap().token, "ztext4");
        assert_eq!(packing_of(&c).unwrap(), Packing::Zlib);
        assert!(matches!(driver_of(&Conf::parse(b"[X]\nModDrv=RawCom\n")), Err(ImportError::NotBible)));
        assert!(matches!(
            packing_of(&Conf::parse(b"[X]\nCompressType=BZIP2\n")),
            Err(ImportError::Compression(ref c)) if c == "BZIP2"
        ));
        assert_eq!(packing_of(&Conf::parse(b"[X]\nModDrv=zText\n")).unwrap(), Packing::Lzss);
    }
}
