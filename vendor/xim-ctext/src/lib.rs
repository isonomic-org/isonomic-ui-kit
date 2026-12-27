//! COMPOUND_TEXT encoding (UTF-8 mode) and decoding (every segment).

#![no_std]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[cfg(feature = "std")]
use std::io::{self, Write};

const UTF8_START: &[u8] = &[0x1B, 0x25, 0x47];
const UTF8_END: &[u8] = &[0x1B, 0x25, 0x40];

/// Wrapper for reduce allocation
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct CText<'s> {
    utf8: &'s str,
}

impl<'s> fmt::Debug for CText<'s> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.utf8)
    }
}

impl<'s> fmt::Display for CText<'s> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.utf8)
    }
}

impl<'s> CText<'s> {
    pub const fn new(utf8: &'s str) -> Self {
        Self { utf8 }
    }

    pub const fn len(self) -> usize {
        self.utf8.len() + UTF8_START.len() + UTF8_END.len()
    }

    #[cfg(feature = "std")]
    pub fn write(self, mut out: impl Write) -> io::Result<usize> {
        let mut writed = 0;
        writed += out.write(UTF8_START)?;
        writed += out.write(self.utf8.as_bytes())?;
        writed += out.write(UTF8_END)?;
        Ok(writed)
    }
}

/// Encoding utf8 to COMPOUND_TEXT with utf8 escape
pub fn utf8_to_compound_text(text: &str) -> Vec<u8> {
    let mut ret = Vec::with_capacity(text.len() + 6);
    ret.extend_from_slice(UTF8_START);
    ret.extend_from_slice(text.as_bytes());
    ret.extend_from_slice(UTF8_END);
    ret
}

#[derive(Debug, Clone)]
pub enum DecodeError {
    InvalidEncoding,
    UnsupportedEncoding,
    Utf8Error(alloc::string::FromUtf8Error),
}

impl From<alloc::string::FromUtf8Error> for DecodeError {
    fn from(err: alloc::string::FromUtf8Error) -> Self {
        DecodeError::Utf8Error(err)
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEncoding => write!(f, "Invalid compound text"),
            Self::UnsupportedEncoding => write!(f, "This encoding is not supported yet"),
            Self::Utf8Error(e) => write!(f, "Not a valid utf8 {}", e),
        }
    }
}

/// What a designation puts into GL or GR.
#[derive(Clone, Copy)]
enum Charset {
    /// ASCII in GL.
    Ascii,
    /// ISO 8859-1's right half in GR, which maps byte to code point.
    Latin1,
    /// The right half of another 96-character set, read one byte at a time.
    Single(&'static encoding_rs::Encoding),
    /// A 94 x 94 set, read two bytes at a time with their high bits set.
    Double(&'static encoding_rs::Encoding),
    /// A set this decoder does not know: one replacement character a byte.
    Unknown,
    /// A set of two-byte characters this decoder does not know.
    UnknownDouble,
}

fn single(final_byte: u8) -> Charset {
    use encoding_rs::*;
    match final_byte {
        b'A' => Charset::Latin1,
        b'B' => Charset::Single(ISO_8859_2),
        b'C' => Charset::Single(ISO_8859_3),
        b'D' => Charset::Single(ISO_8859_4),
        b'F' => Charset::Single(ISO_8859_7),
        b'G' => Charset::Single(ISO_8859_6),
        b'H' => Charset::Single(ISO_8859_8),
        b'L' => Charset::Single(ISO_8859_5),
        // ISO 8859-9: windows-1254 agrees on every printable right-half byte.
        b'M' => Charset::Single(WINDOWS_1254),
        _ => Charset::Unknown,
    }
}

fn double(final_byte: u8) -> Charset {
    use encoding_rs::*;
    match final_byte {
        // GB 2312, read as EUC-CN, which GBK contains.
        b'A' => Charset::Double(GBK),
        // JIS X 0208, read as EUC-JP.
        b'B' => Charset::Double(EUC_JP),
        // KS C 5601, read as EUC-KR.
        b'C' => Charset::Double(EUC_KR),
        _ => Charset::UnknownDouble,
    }
}

/// Decode COMPOUND_TEXT into UTF-8.
///
/// Every segment is read: ASCII, the ISO 8859 right halves, GB 2312,
/// JIS X 0208 and KS C 5601 in either half, and UTF-8 segments. Bytes in a
/// set this decoder does not know, and broken escape sequences, become
/// U+FFFD. Decoding never fails; the `Result` stays for compatibility.
pub fn compound_text_to_utf8(bytes: &[u8]) -> Result<String, DecodeError> {
    let mut out = String::with_capacity(bytes.len());
    let mut gl = Charset::Ascii;
    let mut gr = Charset::Latin1;
    let mut i = 0;

    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            0x1B => {
                let rest = &bytes[i + 1..];
                match rest {
                    // UTF-8 up to ESC % @ or the end.
                    [b'%', b'G', tail @ ..] => {
                        let end = tail
                            .windows(3)
                            .position(|w| w == UTF8_END)
                            .unwrap_or(tail.len());
                        out.push_str(&String::from_utf8_lossy(&tail[..end]));
                        i += 3 + (end + 3).min(tail.len());
                        continue;
                    }
                    // A return from UTF-8 with no start: nothing to do.
                    [b'%', b'@', ..] => i += 3,
                    // An extended segment: ESC % / F M L, then M L bytes of
                    // its own encoding, which this decoder does not read.
                    [b'%', b'/', _, m, l, ..] => {
                        let len = (usize::from(m & 0x7F) << 7) | usize::from(l & 0x7F);
                        let end = (i + 6 + len).min(bytes.len());
                        out.push(char::REPLACEMENT_CHARACTER);
                        i = end;
                    }
                    [b'(', f, ..] => {
                        gl = match f {
                            // ASCII, and JIS X 0201 Roman, which is close
                            // enough to it.
                            b'B' | b'J' => Charset::Ascii,
                            _ => Charset::Unknown,
                        };
                        i += 3;
                    }
                    [b')', _, ..] => {
                        gr = Charset::Unknown;
                        i += 3;
                    }
                    [b'-', f, ..] => {
                        gr = single(*f);
                        i += 3;
                    }
                    [b'$', b'(', f, ..] => {
                        gl = double(*f);
                        i += 4;
                    }
                    [b'$', b')', f, ..] => {
                        gr = double(*f);
                        i += 4;
                    }
                    // The old short form of ESC $ ( F.
                    [b'$', f @ (b'A' | b'B' | b'C'), ..] => {
                        gl = double(*f);
                        i += 3;
                    }
                    _ => {
                        out.push(char::REPLACEMENT_CHARACTER);
                        i += 1;
                    }
                }
            }
            // A direction sequence: CSI 1 ], CSI 2 ] or CSI ]. The text is
            // kept in the order it came.
            0x9B => {
                let end = bytes[i + 1..]
                    .iter()
                    .position(|&b| b == b']')
                    .map_or(bytes.len(), |p| i + 2 + p);
                i = end;
            }
            b'\t' | b'\n' => {
                out.push(char::from(byte));
                i += 1;
            }
            0x21..=0x7E | 0x20 => {
                i += decode_one(gl, bytes, i, &mut out, byte == 0x20);
            }
            0xA0..=0xFF => {
                i += decode_one(gr, bytes, i, &mut out, false);
            }
            // Other control characters carry no text.
            _ => i += 1,
        }
    }

    Ok(out)
}

/// Decode the character at `bytes[i]` in `charset`, and say how many bytes
/// it took.
fn decode_one(charset: Charset, bytes: &[u8], i: usize, out: &mut String, space: bool) -> usize {
    let byte = bytes[i];
    if space {
        out.push(' ');
        return 1;
    }
    match charset {
        Charset::Ascii => {
            out.push(char::from(byte & 0x7F));
            1
        }
        Charset::Latin1 => {
            out.push(char::from(byte | 0x80));
            1
        }
        Charset::Single(encoding) => {
            let high = [byte | 0x80];
            let (text, _) = encoding.decode_without_bom_handling(&high);
            out.push_str(&text);
            1
        }
        Charset::Double(encoding) => match bytes.get(i + 1) {
            Some(&second) if (second & 0x7F) > 0x20 && (second & 0x7F) < 0x7F => {
                let pair = [byte | 0x80, second | 0x80];
                let (text, _) = encoding.decode_without_bom_handling(&pair);
                out.push_str(&text);
                2
            }
            _ => {
                out.push(char::REPLACEMENT_CHARACTER);
                1
            }
        },
        Charset::Unknown => {
            out.push(char::REPLACEMENT_CHARACTER);
            1
        }
        Charset::UnknownDouble => {
            out.push(char::REPLACEMENT_CHARACTER);
            2.min(bytes.len() - i)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::compound_text_to_utf8 as decode;

    #[test]
    fn korean() {
        const UTF8: &str = "가나다";
        const COMP: &[u8] = &[
            27, 37, 71, 234, 176, 128, 235, 130, 152, 235, 139, 164, 27, 37, 64,
        ];
        assert_eq!(crate::utf8_to_compound_text(UTF8), COMP);
        assert_eq!(decode(COMP).unwrap(), UTF8);
    }

    #[test]
    fn iso_2011_jp() {
        const UTF8: &str = "東京";
        const COMP: &[u8] = &[27, 36, 40, 66, 69, 108, 53, 126];
        assert_eq!(decode(COMP).unwrap(), UTF8);
    }

    #[test]
    fn plain_text() {
        assert_eq!(decode(b"").unwrap(), "");
        assert_eq!(decode(b"ni hao").unwrap(), "ni hao");
    }

    #[test]
    fn gb2312_in_either_half() {
        // 你好: GB 2312 rows 0x C4E3 and 0x BAC3.
        assert_eq!(decode(&[0x1B, b'$', b'(', b'A', 0x44, 0x63, 0x3A, 0x43]).unwrap(), "你好");
        assert_eq!(decode(&[0x1B, b'$', b')', b'A', 0xC4, 0xE3, 0xBA, 0xC3]).unwrap(), "你好");
    }

    #[test]
    fn ks_c_5601() {
        // 가: KS C 5601 0x B0A1.
        assert_eq!(decode(&[0x1B, b'$', b')', b'C', 0xB0, 0xA1]).unwrap(), "가");
        assert_eq!(decode(&[0x1B, b'$', b'(', b'C', 0x30, 0x21]).unwrap(), "가");
    }

    #[test]
    fn mixed_segments() {
        let mut comp = b"ni".to_vec();
        comp.extend_from_slice(&[0x1B, b'$', b')', b'A', 0xC4, 0xE3]);
        comp.extend_from_slice(&[0x1B, b'(', b'B']);
        comp.extend_from_slice(b" x ");
        comp.extend_from_slice(&[0x1B, b'%', b'G']);
        comp.extend_from_slice("é東".as_bytes());
        comp.extend_from_slice(&[0x1B, b'%', b'@']);
        comp.extend_from_slice(&[0xE9]);
        // GR is still GB 2312: a lone byte is not a character.
        assert_eq!(decode(&comp).unwrap(), "ni你 x é東\u{FFFD}");
    }

    #[test]
    fn latin_right_halves() {
        assert_eq!(decode(&[b'a', 0xE9]).unwrap(), "aé");
        assert_eq!(decode(&[0x1B, b'-', b'L', 0xC4]).unwrap(), "Ф");
    }

    #[test]
    fn broken_input_never_fails() {
        for comp in [
            &[0x1B][..],
            &[0x1B, b'$'],
            &[0x1B, b'$', b'(', b'A', 0x44],
            &[0x1B, b'%', b'G', 0xFF, 0xFE],
            &[0x1B, b'%', b'/', b'1', 0x80, 0x85, b'a'],
            &[0x1B, b'(', b'Z', b'q'],
            &[0x9B, b'1'],
            &[0x1B, b'%', b'G', b'a', 0x1B],
        ] {
            assert!(decode(comp).is_ok());
        }
        assert_eq!(decode(&[0x1B, b'%', b'G', b'a', 0x1B, b'%', b'@', b'b']).unwrap(), "ab");
    }
}
