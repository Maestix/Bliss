//! Keep the client's question and EDNS options intact. Only cache simple
//! successful replies. TTL offsets refer to the original unmodified message.
use std::io;
use std::net::Ipv4Addr;

/// Read a big-endian integer only if both bytes are present.
fn short(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
/// Read a bounded DNS name, following only backward compression pointers.
fn label(b: &[u8], pos: &mut usize) -> Option<String> {
    let mut result = String::new();
    let mut i = *pos;
    let mut jumped = false;
    for _ in 0..128 {
        let n = *b.get(i)? as usize;
        if n == 0 {
            if !jumped {
                *pos = i + 1;
            }
            return Some(result);
        }
        if n & 192 == 192 {
            let next = (short(b, i)? & 0x3fff) as usize;
            if next < 12 || next >= i {
                return None;
            }
            if !jumped {
                *pos = i + 2;
                jumped = true;
            }
            i = next;
            continue;
        }
        if n > 63 {
            return None;
        }
        let part = b.get(i + 1..i + 1 + n)?;
        if !part.iter().all(|c| c.is_ascii_graphic() && *c != b'.') {
            return None;
        }
        if !result.is_empty() {
            result.push('.');
        }
        result.push_str(std::str::from_utf8(part).ok()?);
        if result.len() > 253 {
            return None;
        }
        i += n + 1;
    }
    None
}

/// A single Internet-class question and its response size limit.
pub struct Question {
    /// Lowercase dotted name for policy matching.
    pub name: String,
    /// Numeric DNS record type.
    pub kind: u16,
    /// Offset immediately after QCLASS, before any EDNS options.
    pub end: usize,
    /// Advertised UDP payload size bounded to 512 through 1232 bytes.
    pub udp: usize,
}
impl Question {
    /// Accept one question with at most one optional EDNS record.
    pub fn parse(q: &[u8]) -> Option<Self> {
        if q.len() > 65535
            || q.len() < 17
            || q[2] & 0xf8 != 0
            || short(q, 4)? != 1
            || short(q, 6)? != 0
            || short(q, 8)? != 0
        {
            return None;
        }
        let mut at = 12;
        let name = label(q, &mut at)?.to_ascii_lowercase();
        let kind = short(q, at)?;
        if short(q, at + 2)? != 1 {
            return None;
        }
        let end = at + 4;
        let udp = match short(q, 10)? {
            0 if q.len() == end => 512,
            1 if *q.get(end)? == 0
                && short(q, end + 1)? == 41
                && end + 11 + short(q, end + 9)? as usize == q.len() =>
            {
                (short(q, end + 3)? as usize).clamp(512, 1232)
            }
            _ => return None,
        };
        Some(Self {
            name,
            kind,
            end,
            udp,
        })
    }
    /// Copy the question from its original packet into an empty response.
    pub fn error(&self, q: &[u8], code: u8) -> Vec<u8> {
        let Some(head) = q.get(..self.end).filter(|h| h.len() >= 12) else {
            return Vec::new();
        };
        let mut r = head.to_vec();
        r[2] = 0x80 | (q[2] & 1);
        r[3] = 0x80 | code;
        r[6..12].fill(0);
        r
    }
    /// Return a truncated response when UDP would exceed the negotiated size.
    pub fn fit(&self, q: &[u8], reply: Vec<u8>) -> Vec<u8> {
        if reply.len() <= self.udp {
            return reply;
        }
        let mut r = self.error(q, 0);
        r[2] |= 2;
        r
    }
}
/// Build a zero-ID, recursive IPv4 query for a single host.
pub(super) fn query(name: &str) -> io::Result<Vec<u8>> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    let name = name.strip_suffix('.').unwrap_or(name);
    if name.len() > 253 {
        return Err(io::Error::other("DNS name too long"));
    }
    for part in name.split('.') {
        if part.is_empty() || part.len() > 63 {
            return Err(io::Error::other("invalid DNS label"));
        }
        q.push(u8::try_from(part.len()).map_err(|_| io::Error::other("invalid DNS label"))?);
        q.extend(part.as_bytes());
    }
    q.extend([0, 0, 1, 0, 1]);
    Ok(q)
}

/// Validated answer data used for address selection and cache expiry.
pub(super) struct Parsed {
    /// First IPv4 answer for the original owner or its canonical name.
    pub address: Option<Ipv4Addr>,
    /// Offset and initial TTL for every ordinary resource record.
    pub ttls: Vec<(usize, u32)>,
    /// Smallest TTL in seconds, or zero for a non-cacheable response.
    pub life: u32,
}
/// Validate the echoed question and all record boundaries before caching.
pub(super) fn parse(q: &[u8], r: &[u8]) -> Option<Parsed> {
    let question = Question::parse(q)?;
    if r.len() < question.end
        || r[..2] != q[..2]
        || r[2] & 0xfa != 0x80
        || short(r, 4)? != 1
        // Only QNAME is case-insensitive. QTYPE and QCLASS are integers.
        || !r[12..question.end-4].eq_ignore_ascii_case(&q[12..question.end-4])
        || r[question.end-4..question.end] != q[question.end-4..question.end]
    {
        return None;
    }
    let mut pos = question.end;
    let mut ttls = vec![];
    let answers = short(r, 6)? as usize;
    let mut life = if r[3] & 15 == 0 && answers > 0 {
        3600
    } else {
        0
    };
    let mut owner = question.name;
    let mut address = None;
    for idx in 0..answers + short(r, 8)? as usize + short(r, 10)? as usize {
        let name = label(r, &mut pos)?;
        let kind = short(r, pos)?;
        let class = short(r, pos + 2)?;
        let len = short(r, pos + 8)? as usize;
        if kind != 41 {
            let ttl = u32::from_be_bytes(r.get(pos + 4..pos + 8)?.try_into().ok()?);
            life = life.min(ttl);
            ttls.push((pos + 4, ttl));
        } else if len != 0 || r[pos + 4] != 0 {
            life = 0;
        }
        pos += 10;
        let data = r.get(pos..pos + len)?;
        if idx < answers && class == 1 && name.eq_ignore_ascii_case(&owner) && r[3] & 15 == 0 {
            if kind == 5 {
                let mut start = pos;
                owner = label(r, &mut start)?;
                if start != pos + len {
                    return None;
                }
            }
            if kind == 1 && len == 4 && address.is_none() {
                address = Some(Ipv4Addr::new(data[0], data[1], data[2], data[3]));
            }
        }
        pos += len;
    }
    (pos == r.len()).then_some(Parsed {
        address,
        ttls,
        life,
    })
}
