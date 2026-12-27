# ctext

COMPOUND_TEXT encoder (UTF-8 mode) and decoder for the XIM protocol.

This is xim-ctext 0.3.0 with a decoder that reads every segment of a
COMPOUND_TEXT string: ASCII, the ISO 8859 right halves, GB 2312, JIS X 0208,
KS C 5601 and UTF-8, in any order. Bytes it cannot place become U+FFFD, so
decoding never fails.

License: MIT
