//! Building NUL-terminated UTF-16 text without an allocator.

/// A fixed-size UTF-16 buffer, always NUL-terminated. Text that does not fit is cut.
pub struct Buf<const N: usize> {
    b: [u16; N],
    n: usize,
}

impl<const N: usize> Buf<N> {
    pub const fn new() -> Self {
        Self { b: [0; N], n: 0 }
    }

    pub fn clear(&mut self) -> &mut Self {
        self.n = 0;
        self.b[0] = 0;
        self
    }

    pub fn ch(&mut self, c: u16) -> &mut Self {
        if self.n + 1 < N {
            self.b[self.n] = c;
            self.n += 1;
            self.b[self.n] = 0;
        }
        self
    }

    pub fn s(&mut self, s: &str) -> &mut Self {
        for c in s.encode_utf16() {
            self.ch(c);
        }
        self
    }

    /// Appends a NUL-terminated UTF-16 string.
    pub unsafe fn w(&mut self, mut p: *const u16) -> &mut Self {
        while !p.is_null() && *p != 0 {
            self.ch(*p);
            p = p.add(1);
        }
        self
    }

    pub fn num(&mut self, v: u64) -> &mut Self {
        let mut digits = [0u16; 20];
        let (mut i, mut v) = (0, v);
        loop {
            digits[i] = b'0' as u16 + (v % 10) as u16;
            i += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while i > 0 {
            i -= 1;
            self.ch(digits[i]);
        }
        self
    }

    /// For XML: `&`, `<`, `>` and `"` are escaped.
    pub unsafe fn xml(&mut self, mut p: *const u16) -> &mut Self {
        while !p.is_null() && *p != 0 {
            match *p {
                0x26 => self.s("&amp;"),
                0x3C => self.s("&lt;"),
                0x3E => self.s("&gt;"),
                0x22 => self.s("&quot;"),
                c => self.ch(c),
            };
            p = p.add(1);
        }
        self
    }

    pub fn ptr(&self) -> *const u16 {
        self.b.as_ptr()
    }

    pub fn as_mut_ptr(&mut self) -> *mut u16 {
        self.b.as_mut_ptr()
    }

    pub fn units(&self) -> &[u16] {
        &self.b[..self.n]
    }
}
