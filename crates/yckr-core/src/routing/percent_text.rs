pub(super) struct PercentText;

impl PercentText {
    pub(super) fn decode(value: &str) -> Option<String> {
        let decoded = Self::decode_bytes(value.as_bytes())?;
        String::from_utf8(decoded).ok()
    }

    fn decode_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
        let mut decoded = Vec::with_capacity(bytes.len());
        let mut index = 0;
        while index < bytes.len() {
            index += Self::decode_at(bytes, index, &mut decoded)?;
        }
        Some(decoded)
    }

    fn decode_at(bytes: &[u8], index: usize, decoded: &mut Vec<u8>) -> Option<usize> {
        if bytes[index] != b'%' {
            decoded.push(bytes[index]);
            return Some(1);
        }
        decoded.push(Self::escaped_byte(bytes, index)?);
        Some(3)
    }

    fn escaped_byte(bytes: &[u8], index: usize) -> Option<u8> {
        let high = bytes.get(index + 1).and_then(|byte| Self::hex(*byte))?;
        let low = bytes.get(index + 2).and_then(|byte| Self::hex(*byte))?;
        Some((high << 4) | low)
    }

    const fn hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
}
