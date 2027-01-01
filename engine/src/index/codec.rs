//! Small numbers in few bytes, and the lists of pages a word is on.

pub fn put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

pub fn take(data: &mut &[u8]) -> u64 {
    let (mut n, mut shift) = (0, 0);
    while let Some((&b, rest)) = data.split_first() {
        *data = rest;
        n |= ((b & 0x7f) as u64) << shift;
        if b < 0x80 || shift > 56 {
            break;
        }
        shift += 7;
    }
    n
}

/// How often a word is in each part of a page.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Counts {
    pub body: u16,
    /// 0 to 3 in each of these: after that it does not matter any more.
    pub title: u8,
    pub heading: u8,
    /// In the address of the page.
    pub address: u8,
    /// In what other pages call it when they point to it.
    pub called: u8,
}

impl Counts {
    fn pack(self) -> u8 {
        self.title.min(3) | self.heading.min(3) << 2 | self.address.min(3) << 4 | self.called.min(3) << 6
    }
    fn unpack(b: u8, body: u16) -> Self {
        Self { body, title: b & 3, heading: b >> 2 & 3, address: b >> 4 & 3, called: b >> 6 }
    }
}

/// The title stands on the places from 0, the text from here. So a phrase never runs from one into the other.
pub const BODY: u32 = 100;
const BLOCK: usize = 128;
pub const NO_DOC: u32 = u32::MAX;

#[derive(Default)]
struct Block {
    last: u32,
    docs: usize,
    places: usize,
}

/// Writes one list. Pages in blocks of 128, each block with its last page in front, so that most of a long list can be jumped over.
#[derive(Default)]
pub struct ListWriter {
    docs: Vec<u8>,
    places: Vec<u8>,
    blocks: Vec<Block>,
    in_block: usize,
    started: (usize, usize),
    last: u32,
    pub count: u32,
}

impl ListWriter {
    /// Pages have to come in order, and places too.
    pub fn push(&mut self, doc: u32, counts: Counts, places: &[u32]) {
        put(&mut self.docs, (doc - self.last) as u64);
        self.docs.push(counts.pack());
        put(&mut self.docs, counts.body as u64);
        let before = self.places.len();
        let mut last = 0;
        for &p in places {
            put(&mut self.places, (p - last) as u64);
            last = p;
        }
        put(&mut self.docs, (self.places.len() - before) as u64);
        self.last = doc;
        self.count += 1;
        self.in_block += 1;
        if self.in_block == BLOCK {
            self.close()
        }
    }

    fn close(&mut self) {
        self.blocks.push(Block { last: self.last, docs: self.docs.len() - self.started.0, places: self.places.len() - self.started.1 });
        self.started = (self.docs.len(), self.places.len());
        self.in_block = 0;
    }

    pub fn weight(&self) -> usize {
        self.docs.capacity() + self.places.capacity() + 120
    }

    pub fn finish(mut self, out: &mut Vec<u8>) {
        if self.in_block > 0 {
            self.close()
        }
        put(out, self.blocks.len() as u64);
        let mut last = 0;
        for b in &self.blocks {
            put(out, (b.last - last) as u64);
            put(out, b.docs as u64);
            put(out, b.places as u64);
            last = b.last;
        }
        out.extend_from_slice(&self.docs);
        out.extend_from_slice(&self.places);
    }
}

/// Reads one list, forwards only.
pub struct ListReader<'a> {
    docs: &'a [u8],
    places: &'a [u8],
    /// For each block its last page, and where it begins.
    blocks: Vec<(u32, usize, usize)>,
    block: usize,
    /// The block that is open: page, counts, and where its places are.
    open: Vec<(u32, Counts, u32, u32)>,
    i: usize,
}

impl<'a> ListReader<'a> {
    pub fn new(mut data: &'a [u8]) -> Self {
        let n = take(&mut data) as usize;
        let mut blocks = Vec::with_capacity(n.min(data.len()));
        let (mut last, mut d, mut p) = (0u32, 0, 0);
        for _ in 0..n {
            last += take(&mut data) as u32;
            blocks.push((last, d, p));
            d += take(&mut data) as usize;
            p += take(&mut data) as usize;
        }
        let (docs, places) = data.split_at(d.min(data.len()));
        let mut list = Self { docs, places, blocks, block: 0, open: Vec::with_capacity(BLOCK), i: 0 };
        list.load();
        list
    }

    fn load(&mut self) {
        self.open.clear();
        self.i = 0;
        let Some(&(last, d, mut p)) = self.blocks.get(self.block) else { return };
        let mut doc = if self.block == 0 { 0 } else { self.blocks[self.block - 1].0 };
        let mut data = &self.docs[d..];
        loop {
            doc += take(&mut data) as u32;
            let Some((&packed, rest)) = data.split_first() else { break };
            data = rest;
            let counts = Counts::unpack(packed, take(&mut data) as u16);
            let long = take(&mut data) as usize;
            self.open.push((doc, counts, p as u32, (p + long) as u32));
            p += long;
            if doc >= last {
                break;
            }
        }
    }

    pub fn doc(&self) -> u32 {
        self.open.get(self.i).map_or(NO_DOC, |o| o.0)
    }

    pub fn counts(&self) -> Counts {
        self.open[self.i].1
    }

    pub fn places(&self, out: &mut Vec<u32>) {
        let (_, _, from, to) = self.open[self.i];
        let mut data = &self.places[from as usize..to as usize];
        let mut at = 0;
        while !data.is_empty() {
            at += take(&mut data) as u32;
            out.push(at);
        }
    }

    pub fn next(&mut self) -> u32 {
        self.i += 1;
        if self.i >= self.open.len() && self.block < self.blocks.len() {
            self.block += 1;
            self.load();
        }
        self.doc()
    }

    /// To the first page that is this one or comes after it.
    pub fn seek(&mut self, doc: u32) -> u32 {
        if self.doc() >= doc {
            return self.doc();
        }
        if self.blocks.get(self.block).is_none_or(|b| b.0 < doc) {
            self.block += self.blocks[self.block.min(self.blocks.len())..].partition_point(|b| b.0 < doc);
            self.load();
        }
        self.i += self.open[self.i..].partition_point(|o| o.0 < doc);
        self.doc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_come_back() {
        let all = [0, 1, 127, 128, 300, 65_535, 1 << 33, u64::MAX >> 8];
        let mut out = vec![];
        all.iter().for_each(|n| put(&mut out, *n));
        let mut data = &out[..];
        assert!(all.iter().all(|n| take(&mut data) == *n) && data.is_empty());
    }

    #[test]
    fn lists_come_back_and_can_be_jumped_over() {
        let docs: Vec<u32> = (0..1000).map(|i| i * 3 + i % 2).collect();
        let mut w = ListWriter::default();
        for &d in &docs {
            w.push(d, Counts { body: d as u16, title: 1, heading: 2, address: 0, called: 3 }, &[d % 7, 100 + d]);
        }
        let mut out = vec![];
        w.finish(&mut out);
        let mut r = ListReader::new(&out);
        let mut seen = vec![];
        while r.doc() != NO_DOC {
            seen.push(r.doc());
            r.next();
        }
        assert_eq!(seen, docs);
        let mut r = ListReader::new(&out);
        for want in [0, 1, 5, 384, 385, 1500, 2997, 2998, 5000] {
            let right = docs.iter().copied().find(|d| *d >= want).unwrap_or(NO_DOC);
            assert_eq!(r.seek(want), right);
            if right != NO_DOC {
                let mut p = vec![];
                r.places(&mut p);
                assert_eq!(p, [right % 7, 100 + right]);
                assert_eq!(r.counts(), Counts { body: right as u16, title: 1, heading: 2, address: 0, called: 3 });
            }
        }
    }
}
